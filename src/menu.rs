use crate::keys::Keys;
use crate::mods::Mods;
use crate::panel::Screen;
use crate::window::{Input, copy};
use sim::{CAP, Skill, Start};
use ui::{Hit, Values};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Shut,
    Main,
    Lobby,
    Join,
    Benchmark,
    Settings,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Choice {
    Start,
    Restart,
    Host,
    Join(String),
    Measure,
    Crowd(usize),
    Volume(i32),
    Mute,
    Quality(u32),
    Leave,
    Quit,
}

pub struct Menu {
    pub page: Page,
    pub playing: bool,
    pub linked: bool,
    pub waiting: bool,
    pub message: String,
    pub address: String,
    pub report: String,
    rival: usize,
    plastic: usize,
    most: usize,
    fresh: bool,
}

const TITLE: [(&str, &str); 5] = [("Play", "menu:play"), ("Join a friend", "menu:join"), ("Benchmark", "menu:benchmark"), ("Settings", "menu:settings"), ("Quit", "menu:quit")];
const PAUSE: [(&str, &str); 5] = [("Carry on", "menu:back"), ("Start again", "menu:restart"), ("Settings", "menu:settings"), ("Leave the battle", "menu:leave"), ("Quit", "menu:quit")];
const RIVALS: [&str; 4] = ["Easy", "Normal", "Hard", "Friend"];
const FRIEND: usize = 3;
const PLASTIC: [i32; 4] = [200, 400, 1000, 5000];
const MOST: [usize; 3] = [100, 200, CAP];
pub const CROWDS: [usize; 4] = [500, 1000, 2500, 5000];

impl Menu {
    pub fn new(open: bool) -> Menu {
        Menu {
            page: if open { Page::Main } else { Page::Shut },
            playing: !open,
            linked: false,
            waiting: false,
            message: String::new(),
            address: String::new(),
            report: String::new(),
            rival: 1,
            plastic: 1,
            most: 2,
            fresh: false,
        }
    }

    pub fn open(&self) -> bool {
        self.page != Page::Shut
    }

    pub fn invite(&mut self) {
        (self.page, self.rival) = (Page::Lobby, FRIEND);
    }

    pub fn hosting(&self) -> bool {
        self.page == Page::Lobby && self.rival == FRIEND
    }

    pub fn start(&self) -> Start {
        let rival = [Skill::Easy, Skill::Normal, Skill::Hard, Skill::Person][self.rival];
        Start { ai: [Skill::Person, rival], plastic: PLASTIC[self.plastic], most: MOST[self.most] }
    }

    fn turn(&mut self, page: Page) {
        self.page = page;
        self.fresh = page == Page::Join;
        self.message.clear();
        if page == Page::Lobby && self.rival == FRIEND {
            self.rival = 1;
        }
    }

    fn back(&mut self) {
        match self.page {
            Page::Main | Page::Shut if self.playing => self.page = Page::Shut,
            Page::Main | Page::Shut => {}
            _ => self.turn(Page::Main),
        }
    }

    pub fn update(&mut self, input: &mut Input, screen: &mut Screen, size: (u32, u32), mods: &mut Mods) -> Option<Choice> {
        if !self.open() {
            return None;
        }
        if self.fresh && screen.ui.place("join").is_some() {
            self.fresh = !screen.ui.begin();
        }
        let mut choice = None;
        let mut join = input.enter && self.page == Page::Join;
        if input.cancel {
            self.back();
        } else if let Some((at, _)) = input.press
            && let Hit::Action(name) = screen.ui.hit([at[0] * size.0 as f32, at[1] * size.1 as f32])
        {
            let (name, number) = name.split_once(' ').unwrap_or((name, ""));
            let pick = |most: usize| number.parse::<usize>().unwrap_or(0).min(most - 1);
            let calling = !self.playing;
            match name {
                "menu:play" if calling => self.turn(Page::Lobby),
                "menu:join" if calling => self.turn(Page::Join),
                "menu:benchmark" if calling => self.turn(Page::Benchmark),
                "menu:restart" if self.playing && !self.linked => choice = Some(Choice::Restart),
                "menu:leave" if self.playing => choice = Some(Choice::Leave),
                "lobby:start" if self.page == Page::Lobby && self.rival != FRIEND => choice = Some(Choice::Start),
                "lobby:rival" => {
                    let before = std::mem::replace(&mut self.rival, pick(RIVALS.len()));
                    self.message.clear();
                    if self.rival == FRIEND && before != FRIEND {
                        choice = Some(Choice::Host);
                    }
                }
                "lobby:plastic" => self.plastic = pick(PLASTIC.len()),
                "lobby:most" => self.most = pick(MOST.len()),
                "lobby:copy" => copy(&self.address),
                "join:go" => join = true,
                "benchmark:run" => choice = Some(Choice::Measure),
                "benchmark:crowd" => choice = Some(Choice::Crowd(CROWDS[pick(CROWDS.len())])),
                "benchmark:copy" => copy(&self.report),
                "sound:step" => choice = Some(Choice::Volume(number.parse::<i32>().unwrap_or(0).signum())),
                "graphics:set" => choice = Some(Choice::Quality(pick(3) as u32)),
                "sound:mute" => choice = Some(Choice::Mute),
                "menu:quit" => choice = Some(Choice::Quit),
                "menu:back" => self.back(),
                "menu:settings" => {
                    self.turn(Page::Settings);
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
        if join && self.page == Page::Join && !self.waiting {
            let to = screen.ui.values.field("address").trim().to_string();
            if to.is_empty() {
                self.message = "Type your friend's address first".into();
            } else {
                self.message = "Joining...".into();
                choice = Some(Choice::Join(to));
            }
        }
        *input = Input {
            quit: input.quit,
            mouse: input.mouse,
            release: input.release,
            stats: input.stats,
            vsync: input.vsync,
            fullscreen: input.fullscreen,
            screenshot: input.screenshot,
            hide: input.hide,
            benchmark: input.benchmark,
            ..Default::default()
        };
        choice
    }

    pub fn show(&self, values: &mut Values, mods: &Mods, keys: &Keys, hidden: bool) {
        let page = if hidden { Page::Shut } else { self.page };
        values.flag("playing", self.playing);
        values.flag("menu", page == Page::Main);
        values.flag("lobby", page == Page::Lobby);
        values.flag("join", page == Page::Join);
        values.flag("benchmark", page == Page::Benchmark);
        values.set("menu.kind", format_args!("{}", if self.playing { "pause" } else { "front" }));
        let rows = if self.playing { &PAUSE } else { &TITLE };
        let rows = || rows.iter().filter(|r| !self.linked || r.1 != "menu:restart");
        values.rows("menu", rows().count());
        for (i, (name, action)) in rows().enumerate() {
            values.put("menu", i, "name", format_args!("{name}"));
            values.put("menu", i, "action", format_args!("{action}"));
            values.put("menu", i, "state", format_args!("{}", if i == 0 { "first" } else { "" }));
        }
        let mut list = |list: &str, chosen: usize, names: &mut dyn Iterator<Item = String>| {
            let names: Vec<String> = names.collect();
            values.rows(list, names.len());
            for (i, name) in names.iter().enumerate() {
                values.put(list, i, "n", format_args!("{i}"));
                values.put(list, i, "name", format_args!("{name}"));
                values.put(list, i, "state", format_args!("{}", if i == chosen { "on" } else { "" }));
            }
        };
        list("rivals", self.rival, &mut RIVALS.iter().map(|r| r.to_string()));
        list("plastics", self.plastic, &mut PLASTIC.iter().map(|p| p.to_string()));
        list("limits", self.most, &mut MOST.iter().map(|m| m.to_string()));
        list("crowds", usize::MAX, &mut CROWDS.iter().map(|c| c.to_string()));
        list("results", usize::MAX, &mut self.report.lines().filter(|l| !l.is_empty()).map(str::to_string));
        values.flag("measured", !self.report.is_empty());
        values.flag("friend", self.rival == FRIEND);
        values.set("friend.address", format_args!("{}", self.address));
        values.set("menu.message", format_args!("{}", self.message));
        values.set("rival.says", format_args!("{}", match self.rival {
            0 => "Slow to think, with small attacks. Good for learning",
            1 => "Builds steadily, and attacks after three minutes",
            2 => "Quicker and better at building. It plays by the same rules as you",
            _ => "They choose Join a friend and type this address:",
        }));
        mods.show(values, keys, page == Page::Settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(menu: &Menu, screen: &mut Screen) {
        let mods = Mods::load(None, screen);
        menu.show(&mut screen.ui.values, &mods, &Keys::usual(), false);
        screen.ui.values.flag("keys", false);
        for _ in 0..2 {
            screen.ui.update([1600.0, 900.0], 1.0, None, false);
        }
    }

    fn click(menu: &mut Menu, screen: &mut Screen, action: &str) -> Option<Choice> {
        show(menu, screen);
        for y in (0..900).step_by(6) {
            for x in (0..1600).step_by(8) {
                if screen.ui.hit([x as f32, y as f32]) == Hit::Action(action) {
                    let mut mods = Mods::load(None, screen);
                    show(menu, screen);
                    let mut input = Input { press: Some(([x as f32 / 1600.0, y as f32 / 900.0], 1)), ..Default::default() };
                    return menu.update(&mut input, screen, (1600, 900), &mut mods);
                }
            }
        }
        panic!("{action} is not on the screen");
    }

    #[test]
    fn a_match_is_set_up_in_the_lobby() {
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(true);
        assert_eq!(click(&mut menu, &mut screen, "menu:play"), None);
        for action in ["lobby:rival 2", "lobby:plastic 3", "lobby:most 0"] {
            assert_eq!(click(&mut menu, &mut screen, action), None);
        }
        assert_eq!(click(&mut menu, &mut screen, "lobby:start"), Some(Choice::Start));
        assert_eq!(menu.start(), Start { ai: [Skill::Person, Skill::Hard], plastic: 5000, most: 100 });
        assert_eq!(click(&mut menu, &mut screen, "lobby:rival 3"), Some(Choice::Host));
        assert!(menu.hosting());
        assert_eq!(click(&mut menu, &mut screen, "menu:back"), None);
        assert!(menu.page == Page::Main && !menu.hosting());
    }

    #[test]
    fn every_page_leads_back() {
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(true);
        for (action, page) in [("menu:join", Page::Join), ("menu:benchmark", Page::Benchmark), ("menu:play", Page::Lobby)] {
            click(&mut menu, &mut screen, action);
            assert_eq!(menu.page, page);
            click(&mut menu, &mut screen, "menu:back");
            assert_eq!(menu.page, Page::Main);
        }
        click(&mut menu, &mut screen, "menu:benchmark");
        assert_eq!(click(&mut menu, &mut screen, "benchmark:crowd 3"), Some(Choice::Crowd(5000)));
        assert_eq!(click(&mut menu, &mut screen, "benchmark:run"), Some(Choice::Measure));
    }

    #[test]
    fn a_match_with_a_friend_can_not_be_started_again() {
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(false);
        (menu.page, menu.linked) = (Page::Main, true);
        show(&menu, &mut screen);
        assert_eq!(screen.ui.values.list("menu").unwrap().1, PAUSE.len() - 1);
        menu.linked = false;
        assert_eq!(click(&mut menu, &mut screen, "menu:restart"), Some(Choice::Restart));
    }
}
