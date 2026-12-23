use crate::keys::Keys;
use crate::mods::Mods;
use crate::panel::Screen;
use crate::window::Input;
use ui::{Hit, Values};

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Shut,
    Main,
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Choice {
    Skirmish,
    Volume(i32),
    Mute,
    Leave,
    Quit,
}

pub struct Menu {
    pub page: Page,
    pub playing: bool,
}

const TITLE: [(&str, &str); 5] = [
    ("Skirmish", "menu:skirmish"), ("Host a friend", "battle:host"), ("Join a friend", "battle:join"),
    ("Settings", "menu:settings"), ("Quit", "menu:quit"),
];
const PAUSE: [(&str, &str); 5] = [
    ("Carry on", "menu:back"), ("New skirmish", "menu:skirmish"), ("Settings", "menu:settings"),
    ("Leave the battle", "menu:leave"), ("Quit", "menu:quit"),
];

impl Menu {
    pub fn new(open: bool) -> Menu {
        Menu { page: if open { Page::Main } else { Page::Shut }, playing: !open }
    }

    pub fn open(&self) -> bool {
        self.page != Page::Shut
    }

    fn back(&mut self) {
        self.page = match self.page {
            Page::Settings => Page::Main,
            _ if self.playing => Page::Shut,
            page => page,
        };
    }

    pub fn update(&mut self, input: &mut Input, screen: &mut Screen, size: (u32, u32), mods: &mut Mods) -> Option<Choice> {
        if !self.open() {
            return None;
        }
        let mut choice = None;
        if input.cancel {
            self.back();
        } else if let Some((at, _)) = input.press
            && let Hit::Action(name) = screen.ui.hit([at[0] * size.0 as f32, at[1] * size.1 as f32])
        {
            let (name, number) = name.split_once(' ').unwrap_or((name, ""));
            match name {
                "menu:skirmish" => choice = Some(Choice::Skirmish),
                "menu:leave" if self.playing => choice = Some(Choice::Leave),
                "sound:step" => choice = Some(Choice::Volume(number.parse::<i32>().unwrap_or(0).signum())),
                "sound:mute" => choice = Some(Choice::Mute),
                "menu:quit" => choice = Some(Choice::Quit),
                "menu:back" => self.back(),
                "menu:settings" => {
                    self.page = Page::Settings;
                    mods.find(screen);
                }
                "mods:pick" => {
                    let number = number.parse().unwrap_or(usize::MAX);
                    mods.pick(number, screen);
                }
                "mods:new" => mods.create(screen),
                "mods:folder" => mods.show_folder(),
                _ => {}
            }
        }
        let calling = !self.playing;
        *input = Input {
            quit: input.quit,
            mouse: input.mouse,
            release: input.release,
            stats: input.stats,
            vsync: input.vsync,
            fullscreen: input.fullscreen,
            screenshot: input.screenshot,
            hide: input.hide,
            host: input.host && calling,
            join: input.join && calling,
            ..Default::default()
        };
        choice
    }

    pub fn show(&self, values: &mut Values, mods: &Mods, keys: &Keys, hidden: bool) {
        let page = if hidden { Page::Shut } else { self.page };
        values.flag("playing", self.playing);
        values.flag("menu", page == Page::Main);
        values.set("menu.kind", format_args!("{}", if self.playing { "pause" } else { "front" }));
        let rows = if self.playing { &PAUSE } else { &TITLE };
        values.rows("menu", rows.len());
        for (i, (name, action)) in rows.iter().enumerate() {
            values.put("menu", i, "name", format_args!("{name}"));
            values.put("menu", i, "action", format_args!("{action}"));
            values.put("menu", i, "state", format_args!("{}", if i == 0 { "first" } else { "" }));
        }
        mods.show(values, keys, page == Page::Settings);
    }
}
