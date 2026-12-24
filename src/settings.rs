use crate::keys::{self, COUNT, Deed, ENTRIES, Keys, SLOTS, TABS};
use crate::panel::Screen;
use crate::window::Input;
use ui::{Hit, Values};

#[derive(Default)]
pub struct Settings {
    pub open: bool,
    tab: usize,
    wait: Option<(usize, usize)>,
    sure: bool,
    trouble: String,
}

enum Click {
    Close,
    Reset,
    Tab(usize),
    Key(usize, usize),
    Deed(Deed),
    Other,
}

fn click(name: &str) -> Click {
    let mut parts = name.split(' ');
    let words = [(); 3].map(|_| parts.next().unwrap_or(""));
    let number = |n: usize| words[n].parse::<usize>().unwrap_or(usize::MAX);
    match words[0] {
        "keys:close" => Click::Close,
        "keys:reset" => Click::Reset,
        "keys:tab" if number(1) < TABS.len() => Click::Tab(number(1)),
        "keys:set" if number(1) < COUNT && number(2) < SLOTS => Click::Key(number(1), number(2)),
        _ => keys::named(name).map_or(Click::Other, Click::Deed),
    }
}

impl Settings {
    fn shut(&mut self) {
        (self.open, self.wait, self.sure) = (false, None, false);
    }

    fn save(&mut self, keys: &Keys) {
        self.trouble = keys.save().err().unwrap_or_default();
    }

    pub fn update(&mut self, input: &mut Input, screen: &mut Screen, size: (u32, u32), keys: &mut Keys, free: bool) {
        if !free {
            self.shut();
            return;
        }
        let pressed = input.press.and_then(|(at, _)| match screen.ui.hit([at[0] * size.0 as f32, at[1] * size.1 as f32]) {
            Hit::Action(name) => Some(click(name)),
            _ => None,
        });
        if !self.open {
            if let Some(Click::Deed(deed)) = pressed {
                input.perform(deed, input.hunt);
                input.press = None;
            }
            if !input.keys {
                return;
            }
            (self.open, input.keys) = (true, false);
        } else if let Some((entry, slot)) = self.wait {
            if input.cancel || input.press.is_some() {
                self.wait = None;
            } else if input.erase > 0 || input.key.is_some() {
                keys.set(entry, slot, if input.erase > 0 { None } else { input.key });
                self.wait = None;
                self.save(keys);
            }
        } else if input.cancel || input.keys {
            self.shut();
        }
        if self.open && input.press.is_some() {
            let sure = std::mem::take(&mut self.sure);
            match pressed {
                Some(Click::Close) => self.shut(),
                Some(Click::Tab(n)) => {
                    self.tab = n;
                    screen.ui.show_row("binds", 0);
                }
                Some(Click::Key(entry, slot)) => self.wait = Some((entry, slot)),
                Some(Click::Reset) if sure => {
                    keys.reset();
                    self.save(keys);
                }
                Some(Click::Reset) => self.sure = true,
                _ => {}
            }
        }
        *input = Input { quit: input.quit, mouse: input.mouse, release: input.release, plain: input.plain && self.wait.is_none(), ..Default::default() };
    }

    pub fn show(&self, values: &mut Values, keys: &Keys) {
        values.flag("keys", self.open);
        if !self.open {
            values.rows("tabs", 0);
            values.rows("binds", 0);
            return;
        }
        values.rows("tabs", TABS.len());
        for (i, name) in TABS.iter().enumerate() {
            values.put("tabs", i, "n", format_args!("{i}"));
            values.put("tabs", i, "name", format_args!("{name}"));
            values.put("tabs", i, "state", format_args!("{}{}", if i == self.tab { "on" } else { "" }, if keys.troubled(i) { " clash" } else { "" }));
        }
        let rows = || ENTRIES.iter().enumerate().filter(|(_, e)| e.tab == self.tab);
        values.rows("binds", rows().count());
        for (row, (n, e)) in rows().enumerate() {
            values.put("binds", row, "n", format_args!("{n}"));
            values.put("binds", row, "name", format_args!("{}", e.label));
            for (slot, (key, state)) in [("one", "one.state"), ("two", "two.state")].into_iter().enumerate() {
                let (shown, waits) = (keys.shown(n, slot), self.wait == Some((n, slot)));
                values.put("binds", row, key, format_args!("{}", if waits { "..." } else if shown.is_empty() { "-" } else { shown }));
                values.put("binds", row, state, format_args!("{}", if waits { "wait" } else if keys.clash(n, slot) { "clash" } else if shown.is_empty() { "none" } else { "" }));
            }
        }
        values.set("keys.reset", format_args!("{}", if self.sure { "Sure? Click again" } else { "Reset changes" }));
        values.set("keys.kind", format_args!("{}", if self.wait.is_none() && !(self.trouble.is_empty() && keys.warning.is_empty()) { "bad" } else { "" }));
        match self.wait {
            Some((entry, _)) => values.set("keys.message", format_args!("Press a key for \"{}\". Backspace for none, Esc to leave it", ENTRIES[entry].label)),
            None if !self.trouble.is_empty() => values.set("keys.message", format_args!("{}", self.trouble)),
            None if !keys.warning.is_empty() => values.set("keys.message", format_args!("{}", keys.warning)),
            None if self.tab == 1 => values.set("keys.message", format_args!("Click a key to change it. Hold Ctrl with a group's key to save the group")),
            None => values.set("keys.message", format_args!("Click a key to change it")),
        }
    }
}
