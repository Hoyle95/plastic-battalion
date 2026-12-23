use crate::colors::{Colors, NAMES, TITLES};
use crate::keys::Keys;
use crate::link::Said;
use crate::mods::Mods;
use crate::net::{Call, Found, Online};
use crate::panel::Screen;
use crate::table::{Ask, FRIEND, LONGEST_CHAT, MODES, MOST, PLASTIC, Table};
use crate::window::{Input, copy};
use sim::{ARMIES, Start};
use ui::{Hit, Values};

pub const UNFIT: &str = "That name can't be used. Choose a different one";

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
    Join(Call),
    Online(bool),
    Ask(Ask),
    Say,
    Measure,
    Crowd(usize),
    Volume(i32),
    Mute,
    Music,
    Backdrop,
    Effects,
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
    pub table: Table,
    pub side: usize,
    pub found: Vec<Found>,
    pub silent: bool,
    pub draft: String,
    pub lobby: String,
    pub password: String,
    pub unlisted: bool,
    pub online: Option<Online>,
    pub server: String,
    fresh: bool,
}

const TITLE: [(&str, &str); 5] = [("Play", "menu:play"), ("Join a friend", "menu:join"), ("Benchmark", "menu:benchmark"), ("Settings", "menu:settings"), ("Quit", "menu:quit")];
const PAUSE: [(&str, &str); 6] = [("Carry on", "menu:back"), ("Start again", "menu:restart"), ("", "menu:pause"), ("Settings", "menu:settings"), ("Leave the battle", "menu:leave"), ("Quit", "menu:quit")];
const SEATS: [&str; 5] = ["empty", "easy", "normal", "hard", "friend"];
const SAYS: [&str; 5] = ["Empty", "Easy computer", "Normal computer", "Hard computer", "Waiting for a friend"];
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
            table: Table::new(),
            side: 0,
            found: Vec::new(),
            silent: false,
            draft: String::new(),
            lobby: String::new(),
            password: String::new(),
            unlisted: false,
            online: None,
            server: String::new(),
            fresh: false,
        }
    }

    pub fn open(&self) -> bool {
        self.page != Page::Shut
    }

    pub fn invite(&mut self) {
        self.page = Page::Lobby;
        self.table.seat(1, FRIEND);
    }

    pub fn hosting(&self) -> bool {
        self.page == Page::Lobby && self.side == 0 && self.table.inviting()
    }

    pub fn visiting(&self) -> bool {
        self.page == Page::Lobby && self.side > 0
    }

    pub fn visit(&mut self, table: Table, side: u8) {
        self.turn(Page::Lobby);
        (self.table, self.side) = (table, side as usize);
    }

    pub fn return_home(&mut self) {
        if self.side > 0 {
            let name = std::mem::take(&mut self.table.seats[self.side].name);
            (self.table, self.side) = (Table::new(), 0);
            self.table.seats[0].name = name;
        }
        self.draft.clear();
    }

    fn ready(&self) -> bool {
        self.table.opposed() && self.table.agreed()
    }

    pub fn start(&self) -> Start {
        self.table.start()
    }

    pub fn colors(&self) -> Colors {
        self.table.colors()
    }

    fn turn(&mut self, page: Page) {
        self.page = page;
        self.fresh = page == Page::Join;
        self.message.clear();
        if page == Page::Main {
            self.return_home();
            (1..ARMIES).filter(|n| self.table.seats[*n].who == FRIEND).collect::<Vec<_>>().into_iter().for_each(|n| self.table.seat(n, crate::table::NORMAL));
        }
    }

    fn back(&mut self) {
        match self.page {
            Page::Main | Page::Shut if self.playing => self.page = Page::Shut,
            Page::Main | Page::Shut => {}
            _ => self.turn(Page::Main),
        }
    }

    fn go_online(&mut self) -> Option<Choice> {
        if self.online.is_some_and(|o| !matches!(o, Online::Refused(_))) {
            return Some(Choice::Online(false));
        }
        self.message = match self.lobby.as_str() {
            "" => "Type a name for your lobby first",
            name if !meet::decent(name) => UNFIT,
            _ => "",
        }.into();
        self.message.is_empty().then_some(Choice::Online(true))
    }

    fn call(&mut self, to: &str, locked: bool, screen: &Screen) -> Option<Choice> {
        let password = screen.ui.values.field("password").trim().to_string();
        if locked && password.is_empty() {
            self.message = "That lobby has a password. Type it below, then choose the lobby again".into();
            return None;
        }
        self.message = "Joining...".into();
        Some(Choice::Join(Call { to: to.to_string(), password, server: self.server.clone() }))
    }

    fn host_pick(&mut self, name: &str, mut pick: impl FnMut(usize) -> usize) -> Option<Choice> {
        let before = self.table.inviting();
        match name {
            "lobby:start" if self.ready() => return Some(Choice::Start),
            "lobby:seat" => self.table.seat(pick(ARMIES), pick(SEATS.len()) as u8),
            "lobby:remove" => self.table.open(pick(ARMIES)),
            "lobby:team" => {
                let seat = pick(ARMIES);
                self.table.join_team(seat, pick(ARMIES) as u8);
            }
            "lobby:color" => self.table.paint(pick(ARMIES)),
            "lobby:mode" => self.table.arrange(pick(MODES.len())),
            "lobby:plastic" => (self.table.plastic, _) = (pick(PLASTIC.len()), self.table.unready()),
            "lobby:online" if self.table.inviting() => return self.go_online(),
            "lobby:unlisted" if self.online.is_none_or(|o| matches!(o, Online::Refused(_))) => self.unlisted = !self.unlisted,
            "lobby:most" => (self.table.most, _) = (pick(MOST.len()), self.table.unready()),
            _ => return None,
        }
        self.message.clear();
        (self.table.inviting() && !before).then_some(Choice::Host)
    }

    fn guest_pick(&self, name: &str, mut pick: impl FnMut(usize) -> usize) -> Option<Choice> {
        let own = pick(ARMIES) == self.side;
        Some(Choice::Ask(match name {
            "lobby:ready" => Ask::Ready(!self.table.seats[self.side].ready),
            "lobby:team" if own => Ask::Team(pick(ARMIES) as u8),
            "lobby:color" if own => Ask::Color,
            _ => return None,
        }))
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
                "lobby:say" if self.page == Page::Lobby => choice = Some(Choice::Say),
                "lobby:copy" => copy(&self.address),
                _ if name.starts_with("lobby:") && self.page == Page::Lobby => {
                    choice = if self.side == 0 { self.host_pick(name, pick) } else { self.guest_pick(name, pick) };
                }
                "join:go" => join = true,
                "join:found" if self.page == Page::Join => {
                    if let Some(to) = self.found.get(pick(usize::MAX)).filter(|f| f.same && f.people < f.places).filter(|_| !self.waiting).cloned() {
                        choice = self.call(&to.address, to.locked, screen);
                    }
                }
                "benchmark:run" => choice = Some(Choice::Measure),
                "benchmark:crowd" => choice = Some(Choice::Crowd(CROWDS[pick(CROWDS.len())])),
                "benchmark:copy" => copy(&self.report),
                "sound:step" => choice = Some(Choice::Volume(number.parse::<i32>().unwrap_or(0).signum())),
                "graphics:set" => choice = Some(Choice::Quality(pick(3) as u32)),
                "sound:mute" => choice = Some(Choice::Mute),
                "sound:music" => choice = Some(Choice::Music),
                "sound:backdrop" => choice = Some(Choice::Backdrop),
                "sound:effects" => choice = Some(Choice::Effects),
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
        if join && choice.is_none() && self.page == Page::Join && !self.waiting {
            let to = screen.ui.values.field("address").trim().to_string();
            if to.is_empty() {
                self.message = "Type the lobby's name first, or choose one above".into();
            } else {
                choice = self.call(&to, false, screen);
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

    fn linked_up(&self) -> bool {
        self.side > 0 || self.table.inviting()
    }

    pub fn write(&mut self, text: &str) {
        self.draft = text.chars().take(LONGEST_CHAT).collect();
    }

    pub fn talk(values: &mut Values, chat: &std::collections::VecDeque<Said>) {
        values.rows("chat", chat.len());
        for (n, said) in chat.iter().enumerate() {
            values.put("chat", n, "color", format_args!("{}", said.color.map_or("nobody", |c| NAMES[c as usize])));
            values.put("chat", n, "name", format_args!("{}", said.name));
            values.put("chat", n, "text", format_args!("{}", said.text));
        }
    }

    pub fn show(&self, values: &mut Values, mods: &Mods, keys: &Keys, hidden: bool) {
        let page = if hidden { Page::Shut } else { self.page };
        values.flag("playing", self.playing);
        values.flag("backdrop", page != Page::Shut && !self.playing);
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
        let (table, host) = (&self.table, self.side == 0);
        let yes = |v: bool| if v { "yes" } else { "" };
        values.rows("seats", ARMIES);
        for (n, seat) in table.seats.iter().enumerate() {
            let color = seat.color as usize;
            let mut put = |name: &str, value: std::fmt::Arguments| values.put("seats", n, name, value);
            let (you, person) = (n == self.side, table.person(n));
            put("n", format_args!("{n}"));
            put("color", format_args!("{}", NAMES[color]));
            put("name", format_args!("{}", TITLES[color]));
            put("you", format_args!("{}", yes(you)));
            put("choose", format_args!("{}", yes(host && !you && !person)));
            put("friend.here", format_args!("{}", yes(!you && person)));
            put("told", format_args!("{}", yes(!host && !you && !person)));
            put("remove", format_args!("{}", yes(host && !you && person)));
            put("says", format_args!("{}", SAYS[seat.who as usize]));
            put("title", format_args!("{}", table.title(n)));
            put("nick", format_args!("{}", seat.name));
            put("mark", format_args!("{}", match (n, person) {
                (0, _) if self.linked_up() => "Host",
                (0, _) | (_, false) => "",
                _ if seat.ready => "Ready",
                _ => "Not ready",
            }));
            put("lamp", format_args!("{}", if person && (n == 0 || seat.ready) { "on" } else { "" }));
            put("used", format_args!("{}", yes(seat.who > 0 && if host { you || !person } else { you })));
            for (who, name) in SEATS.iter().enumerate() {
                put(name, format_args!("{}", if seat.who as usize == who { "on" } else { "" }));
            }
            for (team, name) in ["team1", "team2", "team3", "team4"].into_iter().enumerate() {
                put(name, format_args!("{}", if seat.team as usize == team && seat.who > 0 { "on" } else { "" }));
            }
        }
        let mode = table.mode();
        values.rows("found", self.found.len());
        for (n, f) in self.found.iter().enumerate() {
            let name = if f.name.is_empty() { "A friend" } else { &f.name };
            values.put("found", n, "n", format_args!("{n}"));
            values.put("found", n, "name", format_args!("{name}"));
            values.put("found", n, "detail", format_args!("{}", match (f.same, f.people < f.places) {
                (false, _) => "Another version of the game".to_string(),
                (_, false) => "Full".to_string(),
                _ => format!("{} of {} here", f.people, f.places),
            }));
            values.put("found", n, "where", format_args!("{}", match (f.far, f.locked) {
                (false, _) => "On your network",
                (true, false) => "Online",
                (true, true) => "Online, needs a password",
            }));
            values.put("found", n, "open", format_args!("{}", yes(f.same && f.people < f.places && !self.waiting)));
        }
        values.flag("found", !self.found.is_empty());
        values.flag("silent.online", self.silent);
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
        list("plastics", table.plastic, &mut PLASTIC.iter().map(|p| p.to_string()));
        list("limits", table.most, &mut MOST.iter().map(|m| m.to_string()));
        list("crowds", usize::MAX, &mut CROWDS.iter().map(|c| c.to_string()));
        list("results", usize::MAX, &mut self.report.lines().filter(|l| !l.is_empty()).map(str::to_string));
        values.flag("measured", !self.report.is_empty());
        let own = table.seats[self.side].ready;
        values.flag("host", host);
        values.flag("guest", !host);
        values.flag("inviting", host && table.inviting());
        values.flag("sharing", self.linked_up());
        values.flag("ready", self.ready());
        values.set("ready.state", format_args!("{}", if own { "on" } else { "" }));
        values.set("ready.button", format_args!("{}", if own { "Ready" } else { "Ready?" }));
        values.flag("set", own);
        values.set("start.button", format_args!("{}", if !host || table.agreed() { "Start" } else { "Waiting for everyone to be ready" }));
        values.flag("wide", self.start().armies().any(|a| a > 1));
        values.set("chat.draft", format_args!("{}", self.draft));
        values.set("friend.address", format_args!("{}", self.address));
        let refused = matches!(self.online, Some(Online::Refused(_)));
        let shown = self.online.is_some() && !refused;
        values.set("lobby.name", format_args!("{}", self.lobby));
        values.set("lobby.password", format_args!("{}", self.password));
        values.flag("lobby.edit", !shown);
        values.set("lobby.listed", format_args!("{}", if self.unlisted { "" } else { "on" }));
        values.set("lobby.listing", format_args!("{}", if self.unlisted { "Hidden" } else { "Listed" }));
        values.set("lobby.state", format_args!("{}", if shown { "on" } else { "" }));
        values.set("lobby.button", format_args!("{}", if shown { "Online" } else { "Go online" }));
        values.set("lobby.warn", format_args!("{}", if refused || self.online == Some(Online::Silent) { "bad" } else { "" }));
        values.set("lobby.says", format_args!("{}", match self.online {
            None => "To play over the internet, name your lobby and go online. People who join can see your internet address",
            Some(Online::Asking) => "Going online...",
            Some(Online::Up) if self.unlisted => "Online and hidden. Friends choose Join a friend, then type the lobby's name",
            Some(Online::Up) => "Online. Friends choose Join a friend, then pick your lobby or type its name",
            Some(Online::Silent) => "The online service isn't answering. Still trying. Your own network still works",
            Some(Online::Refused(why)) => why,
        }));
        values.set("menu.message", format_args!("{}", self.message));
        values.set("seats.say", format_args!("{}", match (host, table.opposed()) {
            (false, _) if own => "You are ready. The host starts the battle when everyone is",
            (false, _) => "Choose your colour and team, then press Ready",
            _ if table.people() == 1 && table.inviting() && !(1..ARMIES).any(|n| table.plays(n)) => "Waiting for a friend. An empty place stays empty if you start without them",
            (_, true) if table.inviting() => "Changing the teams, armies or rules means everyone has to be ready again",
            (_, true) => "Click a colour to change it. Computers play by the same rules as you",
            _ => "Everyone is on your team. Put someone on another team to start",
        }));
        mods.show(values, keys, page == Page::Settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Skill;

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
        assert!(menu.hosting() && !menu.ready());
        assert_eq!(click(&mut menu, &mut screen, "menu:back"), None);
        assert!(menu.page == Page::Main && !menu.hosting() && !menu.table.inviting());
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
        assert_eq!((menu.start().team, menu.colors()), ([0, 1, 0, 1], [1, 0, 2, 3]));
        for action in ["lobby:team 1 0", "lobby:seat 3 0"] {
            click(&mut menu, &mut screen, action);
        }
        assert_eq!(menu.start().team, [0, 0, 0, 1]);
        assert!(!menu.ready());
        assert_eq!(click(&mut menu, &mut screen, "lobby:seat 3 4"), Some(Choice::Host));
        assert_eq!(menu.start().armies().collect::<Vec<_>>(), [0, 1, 2]);
        menu.table.welcome(3, "Sam");
        assert!(!menu.ready());
        menu.table.ask(3, Ask::Ready(true));
        assert_eq!(click(&mut menu, &mut screen, "lobby:start"), Some(Choice::Start));
        assert_eq!(menu.start().ai[3], Skill::Person);
        assert_eq!(click(&mut menu, &mut screen, "lobby:remove 3"), None);
        assert!(menu.hosting() && !menu.table.person(3));
    }

    #[test]
    fn a_guest_only_changes_their_own_row() {
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(true);
        let mut table = Table::new();
        (1..3).for_each(|n| {
            table.seat(n, FRIEND);
            table.welcome(n, "Sam");
        });
        menu.visit(table, 2);
        for (action, ask) in [("lobby:ready", Ask::Ready(true)), ("lobby:color 2", Ask::Color), ("lobby:team 2 3", Ask::Team(3))] {
            assert_eq!(click(&mut menu, &mut screen, action), Some(Choice::Ask(ask)));
        }
        show(&menu, &mut screen);
        for y in (0..900).step_by(6) {
            for x in (0..1600).step_by(8) {
                if let Hit::Action(name) = screen.ui.hit([x as f32, y as f32]) {
                    let own = ["lobby:ready", "lobby:color 2", "lobby:say", "menu:back", "lobby:name", "sound:backdrop"];
                    assert!(own.contains(&name) || name.starts_with("lobby:team 2"), "{name}");
                }
            }
        }
        click(&mut menu, &mut screen, "menu:back");
        assert!(menu.page == Page::Main && menu.side == 0 && menu.table.title(0) == "Sam" && menu.table.people() == 1);
    }

    #[test]
    fn every_page_leads_back() {
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(true);
        for (action, page) in [("menu:join", Page::Join), ("menu:benchmark", Page::Benchmark), ("menu:play", Page::Lobby), ("menu:settings", Page::Settings)] {
            assert_eq!(click(&mut menu, &mut screen, "sound:backdrop"), Some(Choice::Backdrop));
            click(&mut menu, &mut screen, action);
            assert_eq!(menu.page, page);
            assert_eq!(click(&mut menu, &mut screen, "sound:backdrop"), Some(Choice::Backdrop));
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
