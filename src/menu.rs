use crate::colors::{Colors, NAMES, TITLES, USUAL};
use crate::keys::Keys;
use crate::mods::Mods;
use crate::panel::Screen;
use crate::window::{Input, copy};
use sim::{ARMIES, CAP, Skill, Start};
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
    Pause,
    Host,
    Join(String),
    Measure,
    Crowd(usize),
    Volume(i32),
    Mute,
    Music,
    Quality(u32),
    Leave,
    Quit,
}

pub struct Menu {
    pub page: Page,
    pub playing: bool,
    pub linked: bool,
    pub pause: &'static str,
    pub waiting: bool,
    pub message: String,
    pub address: String,
    pub report: String,
    pub colors: Colors,
    seats: [usize; ARMIES],
    teams: [u8; ARMIES],
    plastic: usize,
    most: usize,
    fresh: bool,
}

const TITLE: [(&str, &str); 5] = [("Play", "menu:play"), ("Join a friend", "menu:join"), ("Benchmark", "menu:benchmark"), ("Settings", "menu:settings"), ("Quit", "menu:quit")];
const PAUSE: [(&str, &str); 6] = [("Carry on", "menu:back"), ("Start again", "menu:restart"), ("", "menu:pause"), ("Settings", "menu:settings"), ("Leave the battle", "menu:leave"), ("Quit", "menu:quit")];
const SEATS: [&str; 5] = ["empty", "easy", "normal", "hard", "friend"];
const NORMAL: usize = 2;
const FRIEND: usize = 4;
const MODES: [(&str, [u8; ARMIES], usize); 3] = [("1 against 1", [0, 1, 0, 1], 2), ("2 against 2", [0, 1, 0, 1], 4), ("All for themselves", [0, 1, 2, 3], 4)];
const PLASTIC: [i32; 4] = [200, 400, 1000, 5000];
const MOST: [usize; 3] = [100, 200, CAP];
pub const CROWDS: [usize; 4] = [500, 1000, 2500, 5000];

impl Menu {
    pub fn new(open: bool) -> Menu {
        Menu {
            page: if open { Page::Main } else { Page::Shut },
            playing: !open,
            linked: false,
            pause: "",
            waiting: false,
            message: String::new(),
            address: String::new(),
            report: String::new(),
            colors: USUAL,
            seats: [NORMAL, NORMAL, 0, 0],
            teams: MODES[0].1,
            plastic: 1,
            most: 2,
            fresh: false,
        }
    }

    pub fn open(&self) -> bool {
        self.page != Page::Shut
    }

    pub fn invite(&mut self) {
        self.page = Page::Lobby;
        self.share();
    }

    pub fn hosting(&self) -> bool {
        self.page == Page::Lobby && self.friend()
    }

    fn friend(&self) -> bool {
        self.seats[1] == FRIEND
    }

    fn share(&mut self) {
        (self.seats, self.teams, self.colors) = ([NORMAL, FRIEND, 0, 0], MODES[0].1, USUAL);
    }

    fn seat(&mut self, n: usize, who: usize) {
        if n == 0 || who == FRIEND && n != 1 {
            return;
        }
        if who == FRIEND {
            return self.share();
        }
        self.seats[n] = who;
        if n > 1 && who > 0 && self.friend() {
            self.seats[1] = NORMAL;
        }
    }

    fn paint(&mut self, n: usize) {
        let next = (self.colors[n] + 1) % ARMIES as u8;
        if let Some(other) = self.colors.iter().position(|c| *c == next) {
            self.colors.swap(n, other);
        }
    }

    fn ready(&self) -> bool {
        (1..ARMIES).any(|n| self.seats[n] > 0 && self.teams[n] != self.teams[0])
    }

    pub fn start(&self) -> Start {
        let mut ai = self.seats.map(|s| [Skill::Empty, Skill::Easy, Skill::Normal, Skill::Hard, Skill::Person][s]);
        ai[0] = Skill::Person;
        Start { ai, team: self.teams, plastic: PLASTIC[self.plastic], most: MOST[self.most] }
    }

    fn turn(&mut self, page: Page) {
        self.page = page;
        self.fresh = page == Page::Join;
        self.message.clear();
        if page == Page::Lobby && self.friend() {
            self.seats[1] = NORMAL;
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
            let mut numbers = number.split(' ').map(|n| n.parse::<usize>().unwrap_or(0));
            let mut pick = |most: usize| numbers.next().unwrap_or(0).min(most - 1);
            let calling = !self.playing;
            match name {
                "menu:play" if calling => self.turn(Page::Lobby),
                "menu:join" if calling => self.turn(Page::Join),
                "menu:benchmark" if calling => self.turn(Page::Benchmark),
                "menu:restart" if self.playing && !self.linked => choice = Some(Choice::Restart),
                "menu:pause" if self.playing && self.linked => choice = Some(Choice::Pause),
                "menu:leave" if self.playing => choice = Some(Choice::Leave),
                "lobby:start" if self.page == Page::Lobby && !self.friend() && self.ready() => choice = Some(Choice::Start),
                "lobby:seat" => {
                    let before = self.friend();
                    self.seat(pick(ARMIES), pick(SEATS.len()));
                    self.message.clear();
                    if self.friend() && !before {
                        choice = Some(Choice::Host);
                    }
                }
                "lobby:team" if !self.friend() => {
                    let seat = pick(ARMIES);
                    self.teams[seat] = pick(ARMIES) as u8;
                }
                "lobby:color" if !self.friend() => self.paint(pick(ARMIES)),
                "lobby:mode" => {
                    let (_, teams, armies) = MODES[pick(MODES.len())];
                    self.teams = teams;
                    for n in 1..ARMIES {
                        self.seats[n] = match self.seats[n] {
                            _ if n >= armies => 0,
                            0 | FRIEND => NORMAL,
                            level => level,
                        };
                    }
                    self.message.clear();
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
                "sound:music" => choice = Some(Choice::Music),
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
        let rows = if self.playing { &PAUSE[..] } else { &TITLE };
        let rows = || rows.iter().filter(|r| r.1 != if self.linked { "menu:restart" } else { "menu:pause" });
        values.rows("menu", rows().count());
        for (i, (name, action)) in rows().enumerate() {
            values.put("menu", i, "name", format_args!("{}", if name.is_empty() { self.pause } else { name }));
            values.put("menu", i, "action", format_args!("{action}"));
            values.put("menu", i, "state", format_args!("{}", if i == 0 { "first" } else { "" }));
        }
        values.rows("seats", ARMIES);
        for n in 0..ARMIES {
            let color = self.colors[n] as usize;
            values.put("seats", n, "n", format_args!("{n}"));
            values.put("seats", n, "color", format_args!("{}", NAMES[color]));
            values.put("seats", n, "name", format_args!("{}", TITLES[color]));
            values.put("seats", n, "you", format_args!("{}", if n == 0 { "yes" } else { "" }));
            values.put("seats", n, "guest", format_args!("{}", if n == 1 { "yes" } else { "" }));
            values.put("seats", n, "used", format_args!("{}", if self.seats[n] > 0 && !self.friend() { "yes" } else { "" }));
            for (who, name) in SEATS.iter().enumerate() {
                values.put("seats", n, name, format_args!("{}", if self.seats[n] == who { "on" } else { "" }));
            }
            for (team, name) in ["team1", "team2", "team3", "team4"].into_iter().enumerate() {
                values.put("seats", n, name, format_args!("{}", if self.teams[n] as usize == team && self.seats[n] > 0 { "on" } else { "" }));
            }
        }
        let armies = self.seats.iter().filter(|s| **s > 0).count();
        let mode = MODES.iter().position(|(_, teams, count)| *count == armies && (0..ARMIES).all(|n| self.seats[n] == 0 || self.teams[n] == teams[n]));
        let mut list = |list: &str, chosen: usize, names: &mut dyn Iterator<Item = String>| {
            let names: Vec<String> = names.collect();
            values.rows(list, names.len());
            for (i, name) in names.iter().enumerate() {
                values.put(list, i, "n", format_args!("{i}"));
                values.put(list, i, "name", format_args!("{name}"));
                values.put(list, i, "state", format_args!("{}", if i == chosen { "on" } else { "" }));
            }
        };
        list("modes", mode.unwrap_or(usize::MAX), &mut MODES.iter().map(|m| m.0.to_string()));
        list("plastics", self.plastic, &mut PLASTIC.iter().map(|p| p.to_string()));
        list("limits", self.most, &mut MOST.iter().map(|m| m.to_string()));
        list("crowds", usize::MAX, &mut CROWDS.iter().map(|c| c.to_string()));
        list("results", usize::MAX, &mut self.report.lines().filter(|l| !l.is_empty()).map(str::to_string));
        values.flag("measured", !self.report.is_empty());
        values.flag("friend", self.friend());
        values.flag("ready", self.ready());
        values.flag("wide", self.start().armies().any(|a| a > 1));
        values.set("friend.address", format_args!("{}", self.address));
        values.set("menu.message", format_args!("{}", self.message));
        values.set("seats.say", format_args!("{}", match self.ready() {
            _ if self.friend() => "They choose Join a friend and type this address:",
            true => "Click a colour to change it. Computers play by the same rules as you",
            false => "Everyone is on your team. Put someone on another team to start",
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
        for action in ["lobby:seat 1 3", "lobby:plastic 3", "lobby:most 0"] {
            assert_eq!(click(&mut menu, &mut screen, action), None);
        }
        assert_eq!(click(&mut menu, &mut screen, "lobby:start"), Some(Choice::Start));
        assert_eq!(menu.start(), Start { ai: [Skill::Person, Skill::Hard, Skill::Empty, Skill::Empty], team: [0, 1, 0, 1], plastic: 5000, most: 100 });
        assert_eq!(click(&mut menu, &mut screen, "lobby:seat 1 4"), Some(Choice::Host));
        assert!(menu.hosting());
        assert_eq!(click(&mut menu, &mut screen, "menu:back"), None);
        assert!(menu.page == Page::Main && !menu.hosting());
    }

    #[test]
    fn four_armies_can_take_sides() {
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(true);
        click(&mut menu, &mut screen, "menu:play");
        for action in ["lobby:mode 1", "lobby:seat 2 1", "lobby:color 0"] {
            assert_eq!(click(&mut menu, &mut screen, action), None);
        }
        assert_eq!(menu.start().ai, [Skill::Person, Skill::Normal, Skill::Easy, Skill::Normal]);
        assert_eq!((menu.start().team, menu.colors), ([0, 1, 0, 1], [1, 0, 2, 3]));
        for action in ["lobby:team 1 0", "lobby:seat 3 0"] {
            click(&mut menu, &mut screen, action);
        }
        assert_eq!(menu.start().team, [0, 0, 0, 1]);
        assert!(!menu.ready());
        assert_eq!(click(&mut menu, &mut screen, "lobby:seat 1 4"), Some(Choice::Host));
        assert_eq!(menu.start().armies().collect::<Vec<_>>(), [0, 1]);
        assert_eq!(click(&mut menu, &mut screen, "lobby:mode 2"), None);
        assert!(!menu.hosting() && menu.ready() && menu.start().armies().count() == 4);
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
        assert_eq!(click(&mut menu, &mut screen, "menu:pause"), Some(Choice::Pause));
        menu.linked = false;
        assert_eq!(click(&mut menu, &mut screen, "menu:restart"), Some(Choice::Restart));
    }
}
