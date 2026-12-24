use crate::colors::{COLORS, Colors, NAMES, TITLES};
use crate::keys::Keys;
use crate::link::Said;
use crate::mods::Mods;
use crate::net::{self, Call, Found, Online};
use crate::panel::Screen;
use crate::table::{Ask, FRIEND, HOST, LOBBY, LONGEST_CHAT, NORMAL, PLACES, Table, tidy};
use crate::window::{Input, copy};
use sim::{ARMIES, Start};
use ui::{Hit, Values};

pub const UNFIT: &str = "That name can't be used. Choose a different one";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Shut,
    Main,
    Create,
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
    Remove(usize),
    Ask(Ask),
    Say,
    Measure,
    Crowd(usize),
    Volume(i32),
    Mute,
    Music,
    Backdrop,
    Update,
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
    wanted: Option<String>,
    pub report: String,
    pub table: Table,
    pub side: usize,
    pub found: Vec<Found>,
    pub silent: bool,
    pub outdated: bool,
    pub draft: String,
    pub lobby: String,
    pub password: String,
    pub reach: usize,
    pub nick: String,
    pub shared: bool,
    pub guest: bool,
    pub crew: Vec<(usize, String)>,
    moving: Option<u8>,
    placing: Option<usize>,
    picking: Option<usize>,
    removing: Option<(usize, String)>,
    pub online: Option<Online>,
    pub server: String,
    focus: Option<&'static str>,
}

const TITLE: [(&str, &str); 6] = [("Play alone", "menu:play"), ("Host a game", "menu:host"), ("Join a game", "menu:join"), ("Benchmark", "menu:benchmark"), ("Settings", "menu:settings"), ("Quit", "menu:quit")];
const PAUSE: [(&str, &str); 6] = [("Carry on", "menu:back"), ("Start again", "menu:restart"), ("", "menu:pause"), ("Settings", "menu:settings"), ("Leave the battle", "menu:leave"), ("Quit", "menu:quit")];
const SEATS: [&str; 5] = ["empty", "easy", "normal", "hard", "friend"];
const SAYS: [&str; 5] = ["Empty", "Easy computer", "Normal computer", "Hard computer", "Open"];
const PALETTE: [&str; 3] = ["colors.top", "colors.middle", "colors.bottom"];
const PLAYER: usize = 23;
const RACK: usize = 22;
const EYE: usize = 19;
const REACH: [&str; 2] = ["Online", "LAN"];
pub const CROWDS: [usize; 4] = [500, 1000, 2500, 5000];

fn called(table: &Table, n: usize) -> String {
    if table.person(n) { table.title(n) } else { ["", "Easy", "Normal", "Hard", "Open"][table.seats[n].who as usize].into() }
}

impl Menu {
    pub fn new(open: bool) -> Menu {
        Menu {
            page: if open { Page::Main } else { Page::Shut },
            playing: !open,
            linked: false,
            pause: "",
            waiting: false,
            message: String::new(),
            wanted: None,
            report: String::new(),
            table: Table::new(""),
            side: 0,
            found: Vec::new(),
            silent: false,
            outdated: false,
            draft: String::new(),
            lobby: String::new(),
            password: String::new(),
            reach: 0,
            nick: String::new(),
            shared: false,
            guest: false,
            crew: Vec::new(),
            moving: None,
            placing: None,
            picking: None,
            removing: None,
            online: None,
            server: String::new(),
            focus: None,
        }
    }

    pub fn open(&self) -> bool {
        self.page != Page::Shut
    }

    pub fn invite(&mut self) {
        self.turn(Page::Lobby);
        self.shared = true;
        self.table.seat(1, FRIEND);
    }

    pub fn hosting(&self) -> bool {
        self.page == Page::Lobby && !self.guest && self.shared
    }

    pub fn visiting(&self) -> bool {
        self.page == Page::Lobby && self.guest
    }

    pub fn visit(&mut self, table: Table, side: u8, guest: bool) {
        self.turn(Page::Lobby);
        (self.table, self.side, self.guest) = (table, side as usize, guest);
    }

    pub fn rename(&mut self, name: &str) {
        self.nick = tidy(name);
        if !self.guest {
            self.table.rename(self.table.host(), name);
        }
    }

    pub fn return_home(&mut self) {
        if self.guest || self.shared {
            self.table = Table::new(&self.nick);
        }
        (self.side, self.guest, self.shared) = (self.table.host(), false, false);
        self.draft.clear();
    }

    pub fn watching(&self) -> bool {
        self.side >= ARMIES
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
        self.focus = (page == Page::Join && self.nick.is_empty()).then_some("nick");
        self.wanted = None;
        (self.moving, self.placing, self.picking) = (None, None, None);
        self.removing = None;
        self.message.clear();
        if page == Page::Main {
            self.return_home();
        }
    }

    fn back(&mut self) {
        let own = |n: usize| !self.guest || n == self.side;
        if self.picking.take().is_some_and(own) {
            return;
        }
        match self.page {
            Page::Main | Page::Shut if self.playing => self.page = Page::Shut,
            Page::Main | Page::Shut => {}
            _ => self.turn(Page::Main),
        }
    }

    fn heading(&self) -> String {
        match (self.guest, self.shared, self.reach) {
            (true, ..) => format!("{}'s lobby", self.table.title(self.table.host())),
            (_, false, _) => "Play alone".into(),
            (_, _, 0) => "Online Lobby".into(),
            _ => "LAN Lobby".into(),
        }
    }

    fn light(&self) -> &'static str {
        match self.online {
            None if self.reach == 0 => "trying",
            None | Some(Online::Up) => "on",
            Some(Online::Asking | Online::Silent) => "trying",
            Some(Online::Refused(_)) => "failed",
        }
    }

    fn sure(&mut self, place: usize, name: String) -> bool {
        let who = Some((place, name));
        let sure = self.removing == who;
        self.removing = if sure { None } else { who };
        sure
    }

    fn named(&mut self) -> bool {
        self.message = match self.lobby.as_str() {
            "" => "Type a name for your lobby first",
            name if !meet::decent(name) => UNFIT,
            _ => "",
        }.into();
        self.message.is_empty()
    }

    fn create(&mut self) -> Option<Choice> {
        if self.reach == 0 && !self.named() {
            return None;
        }
        self.invite();
        Some(Choice::Host)
    }

    pub fn limit(&mut self, name: &str, value: f32) {
        if self.page != Page::Lobby || self.guest {
            return;
        }
        let (plastic, most) = (self.table.plastic, self.table.most);
        match name {
            "lobby:plastic" => self.table.limit(value as i32, most),
            _ => self.table.limit(plastic, value as usize),
        }
    }

    fn call(&mut self, to: &str, far: bool, locked: bool, screen: &Screen) -> Option<Choice> {
        let password = screen.ui.values.field("password").trim().to_string();
        let again = self.wanted.as_deref() == Some(to);
        self.wanted = locked.then(|| to.to_string());
        if locked && !(again && !password.is_empty()) {
            self.message = format!("Type the password for {to}");
            self.focus = Some("secret");
            return None;
        }
        self.message = "Joining...".into();
        Some(Choice::Join(Call { to: to.to_string(), far, password, server: self.server.clone() }))
    }

    fn host_pick(&mut self, name: &str, mut pick: impl FnMut(usize) -> usize) -> Option<Choice> {
        let (moving, picking) = (self.moving.take(), self.picking.take());
        let placing = self.placing.take();
        match name {
            "lobby:start" if self.ready() => return Some(Choice::Start),
            "lobby:seat" => self.table.seat(pick(ARMIES), pick(SEATS.len()) as u8),
            "lobby:remove" => {
                let place = pick(PLACES);
                if self.table.id(place).is_some() && self.sure(place, self.table.title(place)) {
                    self.table.open(place);
                }
            }
            "lobby:team" => {
                let seat = pick(ARMIES);
                self.table.join_team(seat, pick(ARMIES) as u8);
            }
            "lobby:color" => self.picking = Some(pick(ARMIES)),
            "lobby:close" => {}
            "lobby:paint" => picking.into_iter().for_each(|n| self.table.paint(n, pick(COLORS) as u8)),
            "lobby:watch" => {
                let seat = pick(ARMIES);
                if self.table.watch(seat) && !self.shared {
                    self.table.seat(seat, NORMAL);
                }
            }
            "lobby:me" => self.table.sit(HOST, pick(ARMIES)),
            "lobby:move" => self.moving = self.table.id(pick(PLACES)).filter(|id| moving != Some(*id)),
            "lobby:put" => {
                let seat = pick(ARMIES);
                moving.into_iter().for_each(|id| self.table.sit(id, seat));
            }
            "lobby:spot" => self.placing = Some(pick(ARMIES)).filter(|s| placing != Some(*s)),
            "lobby:stand" => placing.into_iter().for_each(|spot| self.table.trade(pick(ARMIES), spot)),
            _ => return None,
        }
        self.message.clear();
        self.side = self.table.host();
        None
    }

    fn guest_pick(&mut self, name: &str, mut pick: impl FnMut(usize) -> usize) -> Option<Choice> {
        let picking = self.picking.take();
        if name == "lobby:paint" {
            return picking.map(|_| Choice::Ask(Ask::Color(pick(COLORS) as u8)));
        }
        let own = !self.watching() && pick(ARMIES) == self.side;
        if name == "lobby:color" && own {
            self.picking = Some(self.side);
        }
        Some(Choice::Ask(match name {
            "lobby:watch" if own => Ask::Watch,
            "lobby:ready" if !self.watching() => Ask::Ready(!self.table.seats[self.side].ready),
            "lobby:team" if own => Ask::Team(pick(ARMIES) as u8),
            _ => return None,
        }))
    }

    pub fn update(&mut self, input: &mut Input, screen: &mut Screen, size: (u32, u32), mods: &mut Mods) -> Option<Choice> {
        if !self.open() {
            return None;
        }
        if let Some(field) = self.focus.filter(|f| screen.ui.place(f).is_some()) {
            self.focus = None;
            screen.ui.begin_in(field);
        }
        let mut choice = None;
        let mut join = input.enter && self.page == Page::Join;
        if input.press.is_some_and(|(at, _)| !matches!(screen.ui.hit([at[0] * size.0 as f32, at[1] * size.1 as f32]), Hit::Action(_))) {
            (self.placing, self.removing) = (None, None);
        }
        if input.cancel {
            if self.placing.take().is_none() {
                self.back();
            }
        } else if let Some((at, _)) = input.press
            && let Hit::Action(name) = screen.ui.hit([at[0] * size.0 as f32, at[1] * size.1 as f32])
        {
            let (name, number) = name.split_once(' ').unwrap_or((name, ""));
            if !name.ends_with(":remove") {
                self.removing = None;
            }
            let mut numbers = number.split(' ').map(|n| n.parse::<usize>().unwrap_or(0));
            let mut pick = |most: usize| numbers.next().unwrap_or(0).min(most - 1);
            let calling = !self.playing;
            match name {
                "menu:play" if calling => self.turn(Page::Lobby),
                "menu:host" if calling => {
                    self.turn(Page::Create);
                    self.table = Table { plastic: self.table.plastic, most: self.table.most, ..Table::new(&self.nick) };
                    self.side = self.table.host();
                    if self.lobby.is_empty() && !self.nick.is_empty() {
                        self.lobby = meet::tidy(&format!("{}'s game", self.nick), meet::LONGEST_LOBBY);
                    }
                }
                "create:reach" if self.page == Page::Create => self.reach = pick(REACH.len()),
                "create:go" if self.page == Page::Create => choice = self.create(),
                "crew:remove" if self.playing => {
                    let place = pick(PLACES);
                    if let Some((_, name)) = self.crew.iter().find(|c| c.0 == place).cloned() {
                        choice = self.sure(place, name).then_some(Choice::Remove(place));
                    }
                }
                "menu:join" if calling => self.turn(Page::Join),
                "menu:benchmark" if calling => self.turn(Page::Benchmark),
                "menu:restart" if self.playing && !self.linked => choice = Some(Choice::Restart),
                "menu:pause" if self.playing && self.linked => choice = Some(Choice::Pause),
                "menu:leave" if self.playing => choice = Some(Choice::Leave),
                "lobby:say" if self.page == Page::Lobby => choice = Some(Choice::Say),
                _ if name.starts_with("lobby:") && self.page == Page::Lobby => {
                    choice = if !self.guest { self.host_pick(name, pick) } else { self.guest_pick(name, pick) };
                }
                "join:go" => join = true,
                "join:found" if self.page == Page::Join => {
                    if let Some(to) = self.found.get(pick(usize::MAX)).filter(|f| f.open() && !self.waiting).cloned() {
                        choice = self.call(&to.address, to.far, to.locked, screen);
                    }
                }
                "benchmark:run" => choice = Some(Choice::Measure),
                "benchmark:crowd" => choice = Some(Choice::Crowd(CROWDS[pick(CROWDS.len())])),
                "benchmark:copy" => copy(&self.report),
                "sound:step" => choice = Some(Choice::Volume(number.parse::<i32>().unwrap_or(0).signum())),
                "graphics:set" => choice = Some(Choice::Quality(pick(3) as u32)),
                "sound:mute" => choice = Some(Choice::Mute),
                "sound:music" => choice = Some(Choice::Music),
                "menu:update" => choice = Some(Choice::Update),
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
                "game:folder" => mods.show_game(),
                _ => {}
            }
        }
        if join && choice.is_none() && self.page == Page::Join && !self.waiting && let Some(to) = self.wanted.clone() {
            choice = self.call(&to, true, true, screen);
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
        self.guest || self.shared
    }

    pub fn write(&mut self, text: &str) {
        self.draft = text.chars().take(LONGEST_CHAT).collect();
    }

    pub fn talk(values: &mut Values, chat: &std::collections::VecDeque<Said>) {
        values.rows("chat", chat.len());
        for (n, said) in chat.iter().enumerate() {
            values.put("chat", n, "color", format_args!("{}", said.color.map_or(if said.name.is_empty() { "nobody" } else { "white" }, |c| NAMES[c as usize])));
            values.put("chat", n, "frame", format_args!("{}", if said.host { RACK } else if said.color.is_some() { PLAYER } else { EYE }));
            values.put("chat", n, "name", format_args!("{}", said.name));
            values.put("chat", n, "text", format_args!("{}", said.text));
        }
    }

    pub fn show(&self, values: &mut Values, mods: &Mods, keys: &Keys, hidden: bool) {
        let page = if hidden { Page::Shut } else { self.page };
        values.flag("playing", self.playing);
        values.set("info.side", format_args!("{}", if page == Page::Main && !self.playing { "aside" } else { "" }));
        values.flag("backdrop", page != Page::Shut && !self.playing);
        values.flag("menu", page == Page::Main);
        values.flag("lobby", page == Page::Lobby);
        values.flag("create", page == Page::Create);
        values.set("nick", format_args!("{}", self.nick));
        values.flag("crew", page == Page::Main && self.playing && !self.crew.is_empty());
        values.rows("crew", self.crew.len());
        for (n, (place, name)) in self.crew.iter().enumerate() {
            values.put("crew", n, "n", format_args!("{place}"));
            values.put("crew", n, "name", format_args!("{name}"));
            let sure = self.removing.as_ref().is_some_and(|r| r.0 == *place && r.1 == *name);
            values.put("crew", n, "button", format_args!("{}", if sure { "Sure?" } else { "Remove" }));
            values.put("crew", n, "state", format_args!("{}", if sure { "sure" } else { "" }));
            values.put("crew", n, "does", format_args!("{}", if *place < ARMIES { "Playing" } else { "Watching" }));
        }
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
        let (table, host) = (&self.table, !self.guest);
        let moving = self.moving.filter(|_| host).and_then(|id| table.place(id));
        let yes = |v: bool| if v { "yes" } else { "" };
        let sure = |place: usize| self.removing.as_ref().is_some_and(|r| r.0 == place && r.1 == table.title(place));
        values.rows("seats", ARMIES);
        for (n, seat) in table.seats.iter().enumerate() {
            let color = seat.color as usize;
            let mut put = |name: &str, value: std::fmt::Arguments| values.put("seats", n, name, value);
            let (you, person) = (n == self.side, table.person(n));
            let still = moving.is_none();
            put("put", format_args!("{}", yes(!still)));
            put("put.name", format_args!("{}", match moving {
                Some(m) if person => format!("Swap {} with {}", table.title(m), table.title(n)),
                Some(m) => format!("Put {} here", table.title(m)),
                None => String::new(),
            }));
            put("watch", format_args!("{}", yes(host || you)));
            put("open", format_args!("{}", yes(self.shared)));
            put("me", format_args!("{}", yes(!self.shared && self.watching())));
            put("n", format_args!("{n}"));
            put("color", format_args!("{}", NAMES[color]));
            put("name", format_args!("{}", TITLES[color]));
            put("you", format_args!("{}", yes(still && you)));
            put("choose", format_args!("{}", yes(still && host && !you && !person)));
            put("friend.here", format_args!("{}", yes(still && !you && person)));
            put("told", format_args!("{}", yes(!host && !you && !person)));
            put("remove", format_args!("{}", yes(host && !you && person)));
            put("remove.name", format_args!("{}", if sure(n) { "Sure?" } else { "Remove" }));
            put("remove.state", format_args!("{}", if sure(n) { "sure" } else { "" }));
            put("says", format_args!("{}", SAYS[seat.who as usize]));
            put("title", format_args!("{}", table.title(n)));
            put("nick", format_args!("{}", seat.name));
            let boss = person && seat.id == HOST;
            put("mark", format_args!("{}", match (boss, person) {
                (true, _) if self.linked_up() => "Host",
                (true, _) | (_, false) => "",
                _ if seat.ready => "Ready",
                _ => "Not ready",
            }));
            put("lamp", format_args!("{}", if person && (boss || seat.ready) { "on" } else { "" }));
            put("used", format_args!("{}", yes(seat.who > 0 && if host { you || !person } else { you })));
            for (who, name) in SEATS.iter().enumerate() {
                put(name, format_args!("{}", if seat.who as usize == who { "on" } else { "" }));
            }
            for (team, name) in ["team1", "team2", "team3", "team4"].into_iter().enumerate() {
                put(name, format_args!("{}", if seat.team as usize == team && seat.who > 0 { "on" } else { "" }));
            }
        }
        let people = || (0..PLACES).filter_map(|p| Some((p, table.id(p)?)));
        values.rows("people", people().count());
        for (n, (place, id)) in people().enumerate() {
            let seat = table.seats.get(place);
            let mut put = |name: &str, value: std::fmt::Arguments| values.put("people", n, name, value);
            put("n", format_args!("{place}"));
            put("name", format_args!("{}", table.title(place)));
            put("color", format_args!("{}", seat.map_or("white", |s| NAMES[s.color as usize])));
            put("frame", format_args!("{}", if id == HOST { RACK } else if seat.is_some() { PLAYER } else { EYE }));
            put("host", format_args!("{}", yes(id == HOST)));
            put("move", format_args!("{}", yes(host && seat.is_none())));
            put("remove", format_args!("{}", yes(host && id != HOST)));
            put("cross", format_args!("{}", if sure(place) { "Sure?" } else { "×" }));
            put("cross.state", format_args!("{}", if sure(place) { "sure" } else { "" }));
            put("state", format_args!("{}", if self.moving == Some(id) { "on" } else { "" }));
            put("button", format_args!("{}", if self.moving == Some(id) { "Cancel" } else { "Play" }));
        }
        values.set("people.count", format_args!("{} of {LOBBY}", people().count()));
        let picking = self.picking.filter(|n| page == Page::Lobby && (host || *n == self.side));
        values.flag("picking", picking.is_some());
        PALETTE.iter().for_each(|row| values.rows(row, COLORS / PALETTE.len()));
        for (n, name) in NAMES.iter().enumerate() {
            let own = picking.is_some_and(|p| table.seats[p].color as usize == n);
            let used = table.painted(n as u8).is_some();
            let mut put = |name: &str, value: std::fmt::Arguments| values.put(PALETTE[n * PALETTE.len() / COLORS], n % (COLORS / PALETTE.len()), name, value);
            put("n", format_args!("{n}"));
            put("color", format_args!("{name}"));
            put("name", format_args!("{}", TITLES[n]));
            put("free", format_args!("{}", yes(!used)));
            put("state", format_args!("{}", if own { "on" } else if used { "used" } else { "" }));
        }
        let wide = table.wide();
        values.rows("spots", if wide { ARMIES } else { 2 });
        let placing = self.placing.filter(|s| page == Page::Lobby && host && (wide || *s < 2));
        let armies = || (0..ARMIES).filter(|n| table.seats[*n].who > 0);
        values.set("spots.open", format_args!("{}", placing.unwrap_or(0)));
        values.flag("placing", placing.is_some());
        values.rows("placing", if placing.is_some() { armies().count() } else { 0 });
        for (row, n) in armies().enumerate().filter(|_| placing.is_some()) {
            values.put("placing", row, "n", format_args!("{n}"));
            values.put("placing", row, "color", format_args!("{}", NAMES[table.seats[n].color as usize]));
            values.put("placing", row, "name", format_args!("{}", called(table, n)));
            values.put("placing", row, "state", format_args!("{}", if table.spot(n) == placing { "on" } else { "" }));
        }
        for spot in 0..if wide { ARMIES } else { 2 } {
            let seat = table.starts(spot);
            let mut put = |name: &str, value: std::fmt::Arguments| values.put("spots", spot, name, value);
            put("n", format_args!("{spot}"));
            put("color", format_args!("{}", seat.map_or("nobody", |n| NAMES[table.seats[n].color as usize])));
            put("state", format_args!("{}", if placing == Some(spot) { "on" } else { "" }));
            put("name", format_args!("{}", seat.map_or("Empty".into(), |n| called(table, n))));
        }
        values.rows("found", self.found.len());
        for (n, f) in self.found.iter().enumerate() {
            let name = if f.name.is_empty() { "A friend" } else { &f.name };
            values.put("found", n, "n", format_args!("{n}"));
            values.put("found", n, "name", format_args!("{name}"));
            values.put("found", n, "detail", format_args!("{}", match f.people {
                _ if !f.same => "Version mismatch".to_string(),
                _ if f.started => format!("In battle, {} here", f.people),
                _ if f.people >= f.places => "Full".to_string(),
                _ if f.people == 1 => "1 person here".to_string(),
                _ => format!("{} people here", f.people),
            }));
            values.put("found", n, "odd", format_args!("{}", if f.same { "" } else { "odd" }));
            values.put("found", n, "where", format_args!("{}", if f.far { "Online" } else { "LAN" }));
            values.put("found", n, "lock", format_args!("{}", yes(f.locked)));
            values.put("found", n, "state", format_args!("{}", if self.wanted.as_ref() == Some(&f.address) { "on" } else { "" }));
            values.put("found", n, "open", format_args!("{}", yes(f.open() && !self.waiting)));
        }
        values.flag("found", !self.found.is_empty());
        values.flag("silent.online", self.silent);
        values.flag("wanted", self.wanted.is_some());
        let told = net::outdated(&self.message);
        let odd = self.found.iter().any(|f| !f.same);
        values.flag("old", self.outdated || told || odd);
        values.set("old.says", format_args!("{}", match (told, self.outdated) {
            (true, _) => "The newest version is on our download page",
            (_, true) => net::TOO_OLD,
            _ => "Version mismatch? You both need the newest version of the game",
        }));
        values.set("lobby.plastic", format_args!("{}", table.plastic));
        values.set("lobby.most", format_args!("{}", table.most));
        let mut list = |list: &str, chosen: usize, names: &mut dyn Iterator<Item = String>| {
            let names: Vec<String> = names.collect();
            values.rows(list, names.len());
            for (i, name) in names.iter().enumerate() {
                values.put(list, i, "n", format_args!("{i}"));
                values.put(list, i, "name", format_args!("{name}"));
                values.put(list, i, "state", format_args!("{}", if i == chosen { "on" } else { "" }));
            }
        };
        list("reaches", self.reach, &mut REACH.iter().map(|r| r.to_string()));
        list("crowds", usize::MAX, &mut CROWDS.iter().map(|c| c.to_string()));
        list("results", usize::MAX, &mut self.report.lines().filter(|l| !l.is_empty()).map(str::to_string));
        values.flag("measured", !self.report.is_empty());
        let own = table.seats.get(self.side).is_some_and(|s| s.ready);
        values.flag("host", host);
        values.flag("guest", !host && !self.watching());
        values.flag("onlooker", !host && self.watching());
        values.flag("inviting", host && self.shared);
        values.set("lobby.heading", format_args!("{}", self.heading()));
        values.flag("create.online", self.reach == 0);
        values.set("create.says", format_args!("{}", match self.reach {
            0 if self.password.is_empty() => "Everyone can see your lobby and join. People who join can see your internet address",
            0 => "Everyone can see your lobby, but only people with the password can join and see your internet address",
            _ => "Only people on your own network can see it and join",
        }));
        values.set("spots.say", format_args!("{}", match placing {
            _ if !host => "Where everyone starts",
            Some(_) => "Choose who starts here",
            None => "Click a place to choose who starts there",
        }));
        values.flag("sharing", self.linked_up());
        values.flag("ready", self.ready());
        values.set("ready.state", format_args!("{}", if own { "on" } else { "" }));
        values.set("ready.button", format_args!("{}", if own { "Ready" } else { "Ready?" }));
        values.flag("set", own);
        values.set("start.button", format_args!("{}", if !host || table.agreed() { "Start" } else { "Waiting for everyone to be ready" }));
        values.flag("wide", wide);
        values.set("chat.draft", format_args!("{}", self.draft));
        values.flag("old.host", self.online == Some(Online::Refused(net::TOO_OLD)));
        values.set("lobby.name", format_args!("{}", self.lobby));
        values.set("lobby.password", format_args!("{}", self.password));
        values.set("lobby.state", format_args!("{}", self.light()));
        values.set("lobby.warn", format_args!("{}", if self.light() == "failed" { "bad" } else { "" }));
        values.set("lobby.says", format_args!("{}", match self.online {
            None if self.reach == 0 => "Going online...".into(),
            None => "Friends on your own network choose Join a game and pick your lobby".into(),
            Some(Online::Asking) => "Going online...".into(),
            Some(Online::Up) => format!("Online. Friends choose Join a game and pick: {}", self.lobby),
            Some(Online::Silent) => "The online service isn't answering. Still trying. Your own network still works".to_string(),
            Some(Online::Refused(net::TOO_OLD)) => net::TOO_OLD.into(),
            Some(Online::Refused(why)) => format!("{why}: press Back, then Host a game"),
        }));
        values.set("menu.message", format_args!("{}", self.message));
        let waiting = table.watchers.iter().flatten().filter(|w| w.id != HOST).count();
        let open = table.seats.iter().any(|s| s.who == FRIEND && !s.joined);
        values.set("seats.say", format_args!("{}", match (host, table.opposed()) {
            (false, _) if self.watching() => "You are watching. The host can put you in a player's place",
            (false, _) if own => "You are ready. The host starts the battle when everyone is",
            (false, _) => "Choose your colour and team, then press Ready",
            _ if moving.is_some() => "Now choose a place for them",
            _ if self.shared && waiting > 0 && open => "Press Play beside someone who is watching, then choose their place",
            _ if self.shared && table.people() == 1 => "Set as many places as you like to Open. People who join start by watching, and you give them a place",
            (_, true) if self.watching() => if self.shared { "You are watching this battle. Press Play beside your name to take a place" } else { "You are watching this battle. Press You to take a place" },
            (_, true) if self.shared => "Open places stay empty. A change to the battle means everyone has to be ready again",
            (_, true) => "Click a colour to change it. Computers play by the same rules as you",
            _ => "Everyone is on one team. Put someone on another team to start",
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
        assert_eq!(click(&mut menu, &mut screen, "lobby:seat 1 3"), None);
        for (plastic, most, kept) in [(-5.0, 2.0, (0, 10)), (9e9, 9e9, (10000, 1000)), (5000.0, 100.0, (5000, 100))] {
            menu.limit("lobby:plastic", plastic);
            menu.limit("lobby:most", most);
            assert_eq!((menu.table.plastic, menu.table.most), kept);
        }
        assert_eq!(click(&mut menu, &mut screen, "lobby:start"), Some(Choice::Start));
        assert_eq!(menu.start(), Start { ai: [Skill::Person, Skill::Hard, Skill::Empty, Skill::Empty], team: [0, 1, 2, 3], spot: [0, 1, 2, 3], plastic: 5000, most: 100, ..Start::default() });
        click(&mut menu, &mut screen, "menu:back");
        menu.rename("Al");
        click(&mut menu, &mut screen, "menu:host");
        assert_eq!((menu.page, menu.lobby.as_str()), (Page::Create, "Al's game"));
        menu.lobby.clear();
        assert_eq!(click(&mut menu, &mut screen, "create:go"), None);
        assert!(!menu.message.is_empty() && menu.page == Page::Create);
        click(&mut menu, &mut screen, "create:reach 1");
        assert_eq!(click(&mut menu, &mut screen, "create:go"), Some(Choice::Host));
        assert!(menu.hosting() && !menu.ready() && menu.table.seats[1].who == FRIEND);
        assert_eq!((menu.heading().as_str(), menu.light()), ("LAN Lobby", "on"));
        menu.reach = 0;
        assert_eq!(menu.heading(), "Online Lobby");
        for (online, light) in [(None, "trying"), (Some(Online::Asking), "trying"), (Some(Online::Silent), "trying"), (Some(Online::Up), "on"), (Some(Online::Refused(net::TOO_OLD)), "failed")] {
            menu.online = online;
            assert_eq!(menu.light(), light);
        }
        assert_eq!(click(&mut menu, &mut screen, "menu:back"), None);
        assert!(menu.page == Page::Main && !menu.hosting() && menu.table == Table::new("Al"));
    }

    #[test]
    fn four_armies_can_take_sides() {
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(true);
        click(&mut menu, &mut screen, "menu:play");
        for action in ["lobby:seat 2 1", "lobby:seat 3 2", "lobby:team 2 0", "lobby:team 3 1", "lobby:color 0"] {
            assert_eq!(click(&mut menu, &mut screen, action), None);
        }
        show(&menu, &mut screen);
        for y in (0..900).step_by(6) {
            for x in (0..1600).step_by(8) {
                if let Hit::Action(name) = screen.ui.hit([x as f32, y as f32]) {
                    let open = name == "lobby:close" || name.strip_prefix("lobby:paint ").is_some_and(|n| n.parse::<usize>().unwrap() > 3);
                    assert!(open, "{name}");
                }
            }
        }
        assert_eq!(click(&mut menu, &mut screen, "lobby:paint 6"), None);
        assert_eq!(menu.start().ai, [Skill::Person, Skill::Normal, Skill::Easy, Skill::Normal]);
        assert_eq!((menu.start().team, menu.colors()), ([0, 1, 0, 1], [6, 1, 2, 3]));
        for action in ["lobby:team 1 0", "lobby:seat 3 0"] {
            click(&mut menu, &mut screen, action);
        }
        assert_eq!(menu.start().team, [0, 0, 0, 1]);
        assert!(!menu.ready());
        menu.shared = true;
        click(&mut menu, &mut screen, "lobby:seat 3 4");
        assert_eq!(menu.start().armies().collect::<Vec<_>>(), [0, 1, 2]);
        menu.table.welcome(3, "Sam");
        click(&mut menu, &mut screen, "lobby:move 4");
        assert_eq!(click(&mut menu, &mut screen, "lobby:put 3"), None);
        assert!(menu.table.person(3));
        assert!(!menu.ready());
        menu.table.ask(3, Ask::Ready(true));
        assert_eq!(click(&mut menu, &mut screen, "lobby:start"), Some(Choice::Start));
        assert_eq!(menu.start().ai[3], Skill::Person);
        for action in ["lobby:remove 3", "lobby:team 0 0", "lobby:remove 3"] {
            assert_eq!(click(&mut menu, &mut screen, action), None);
            assert!(menu.table.person(3), "one click must not remove anyone");
        }
        assert_eq!(click(&mut menu, &mut screen, "lobby:remove 3"), None);
        assert!(menu.hosting() && !menu.table.person(3));
    }

    #[test]
    fn computers_can_fight_alone() {
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(true);
        for action in ["menu:play", "lobby:watch 0", "lobby:seat 0 3"] {
            click(&mut menu, &mut screen, action);
        }
        assert!(menu.watching() && menu.ready());
        assert_eq!(menu.start().ai[..2], [Skill::Hard, Skill::Normal]);
        click(&mut menu, &mut screen, "lobby:me 1");
        assert!(!menu.watching() && menu.side == 1 && menu.start().ai[..2] == [Skill::Hard, Skill::Person]);
        click(&mut menu, &mut screen, "lobby:spot 0");
        click(&mut menu, &mut screen, "lobby:stand 1");
        assert_eq!((menu.start().spot[..2].to_vec(), menu.placing), (vec![1, 0], None));
        click(&mut menu, &mut screen, "lobby:seat 2 1");
        click(&mut menu, &mut screen, "lobby:seat 3 1");
        for spot in 0..ARMIES {
            click(&mut menu, &mut screen, &format!("lobby:spot {spot}"));
            let there = menu.table.starts(spot).unwrap();
            click(&mut menu, &mut screen, &format!("lobby:stand {there}"));
        }
        assert_eq!(menu.start().spot, [1, 0, 2, 3]);
        click(&mut menu, &mut screen, "lobby:spot 2");
        click(&mut menu, &mut screen, "lobby:stand 1");
        assert_eq!(menu.start().spot, [1, 2, 0, 3]);
        click(&mut menu, &mut screen, "lobby:spot 2");
        assert_eq!(menu.placing, Some(2));
        click(&mut menu, &mut screen, "lobby:spot 2");
        assert_eq!((menu.placing, menu.start().spot), (None, [1, 2, 0, 3]));
    }

    #[test]
    fn a_guest_only_changes_their_own_row() {
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(true);
        let mut table = Table::new("");
        (1..3).for_each(|n| {
            table.seat(n, FRIEND);
            table.welcome(n as u8, "Sam");
            table.sit(n as u8, n);
        });
        menu.nick = "Sam".into();
        menu.visit(table, 2, true);
        for (action, ask) in [("lobby:ready", Ask::Ready(true)), ("lobby:team 2 3", Ask::Team(3))] {
            assert_eq!(click(&mut menu, &mut screen, action), Some(Choice::Ask(ask)));
        }
        assert_eq!(click(&mut menu, &mut screen, "lobby:color 2"), None);
        assert_eq!(click(&mut menu, &mut screen, "lobby:paint 5"), Some(Choice::Ask(Ask::Color(5))));
        show(&menu, &mut screen);
        for y in (0..900).step_by(6) {
            for x in (0..1600).step_by(8) {
                if let Hit::Action(name) = screen.ui.hit([x as f32, y as f32]) {
                    let own = ["lobby:ready", "lobby:color 2", "lobby:say", "menu:back", "lobby:name", "lobby:watch 2"];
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
        for (action, page) in [("menu:join", Page::Join), ("menu:benchmark", Page::Benchmark), ("menu:play", Page::Lobby), ("menu:host", Page::Create), ("menu:settings", Page::Settings)] {
            screen.ui.values.flag("update", true);
            assert_eq!(click(&mut menu, &mut screen, "menu:update"), Some(Choice::Update));
            click(&mut menu, &mut screen, action);
            assert_eq!(menu.page, page);
            if page == Page::Settings {
                assert_eq!(click(&mut menu, &mut screen, "sound:backdrop"), Some(Choice::Backdrop));
            }
            click(&mut menu, &mut screen, "menu:back");
            assert_eq!(menu.page, Page::Main);
        }
        click(&mut menu, &mut screen, "menu:benchmark");
        assert_eq!(click(&mut menu, &mut screen, "benchmark:crowd 3"), Some(Choice::Crowd(5000)));
        assert_eq!(click(&mut menu, &mut screen, "benchmark:run"), Some(Choice::Measure));
    }

    #[test]
    fn a_locked_lobby_asks_for_its_password() {
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(true);
        menu.nick = "Al".into();
        click(&mut menu, &mut screen, "menu:join");
        menu.found = vec![Found::online("Open", false), Found::online("Locked", true)];
        show(&menu, &mut screen);
        assert!(screen.ui.place("secret").is_none());
        let call = |to: &str, password: &str| Some(Choice::Join(Call { to: to.into(), far: true, password: password.into(), ..Call::default() }));
        assert_eq!(click(&mut menu, &mut screen, "join:found 0"), call("Open", ""));
        assert_eq!(click(&mut menu, &mut screen, "join:found 1"), None);
        assert_eq!(click(&mut menu, &mut screen, "join:go"), None);
        assert!(screen.ui.place("secret").is_some() && menu.message.contains("Locked"));
        assert_eq!(menu.wanted.as_deref(), Some("Locked"));
        show(&menu, &mut screen);
        menu.update(&mut Input::default(), &mut screen, (1600, 900), &mut Mods::default());
        assert!(screen.ui.typing_in("secret"));
        for key in "hush".chars().map(ui::edit::Stroke::Type).chain([ui::edit::Stroke::Enter]) {
            screen.ui.stroke(key, false, false);
        }
        assert_eq!(click(&mut menu, &mut screen, "join:go"), call("Locked", "hush"));
        assert_eq!(click(&mut menu, &mut screen, "join:found 0").map(|_| menu.wanted.is_some()), Some(false));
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
