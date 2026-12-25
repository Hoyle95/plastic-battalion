use crate::colors::{COLORS, Colors, NAMES, TITLES};
use crate::keys::Keys;
use crate::link::Said;
use crate::mods::Mods;
use crate::net::{self, Call, Found, Online};
use crate::panel::Screen;
use crate::table::{TEAMS, Ask, FRIEND, HOST, LOBBY, LONGEST_CHAT, NORMAL, PLACES, Table, tidy};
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

pub struct Mate {
    pub place: usize,
    pub color: Option<u8>,
    pub name: String,
    pub ping: Option<u16>,
    pub host: bool,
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
    pub rules: (i32, usize),
    pub shared: bool,
    pub guest: bool,
    pub crew: Vec<Mate>,
    pub leading: bool,
    pub pings: Vec<(u8, u16)>,
    moving: Option<u8>,
    placing: Option<usize>,
    map: usize,
    mapping: bool,
    picking: Option<usize>,
    leveling: Option<usize>,
    teaming: Option<usize>,
    removing: Option<(usize, String)>,
    pub online: Option<Online>,
    pub server: String,
    focus: Option<&'static str>,
}

const TITLE: [(&str, &str); 3] = [("Benchmark", "menu:benchmark"), ("Settings", "menu:settings"), ("Quit", "menu:quit")];
const PAUSE: [(&str, &str); 6] = [("Carry on", "menu:back"), ("Start again", "menu:restart"), ("", "menu:pause"), ("Settings", "menu:settings"), ("Leave the battle", "menu:leave"), ("Quit", "menu:quit")];
const LEVELS: [&str; 3] = ["Easy", "Normal", "Hard"];
pub const SAYS: [&str; 5] = ["Open", "Easy AI", "Normal AI", "Hard AI", "Open"];
pub const CHANNELS: [(&str, &str); 3] = [("Global", "global"), ("Team", "team"), ("Spectators", "watch")];
const PALETTE: [&str; 3] = ["colors.top", "colors.middle", "colors.bottom"];
const PLAYER: usize = 23;
const COG: usize = 25;
const EXIT: usize = 26;
const ARROW: usize = 27;
const SWAP: usize = 28;
const QUICK: usize = 29;
const MOVE: usize = 15;
const CANCEL: usize = 17;
const MAPS: [(&str, usize); 1] = [("Table", ARMIES)];
const EYE: usize = 19;
const REACH: [&str; 2] = ["Online", "LAN"];
pub const CROWDS: [usize; 4] = [500, 1000, 2500, 5000];

fn signal(values: &mut Values, list: &str, row: usize, ping: Option<u16>) {
    let icon = match ping {
        Some(0..100) => QUICK,
        Some(100..250) => QUICK + 1,
        _ => QUICK + 2,
    };
    values.put(list, row, "pinged", format_args!("{}", if ping.is_some() { "yes" } else { "" }));
    values.put(list, row, "ping", format_args!("{} ms", ping.unwrap_or(0).min(999)));
    values.put(list, row, "signal", format_args!("{icon}"));
}

fn called(table: &Table, n: usize) -> String {
    if table.person(n) { table.title(n) } else { SAYS[table.seats[n].who as usize].into() }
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
            rules: (400, 500),
            shared: false,
            guest: false,
            crew: Vec::new(),
            leading: false,
            pings: Vec::new(),
            moving: None,
            placing: None,
            map: 0,
            mapping: false,
            picking: None,
            leveling: None,
            teaming: None,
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
            self.table = self.fresh();
        }
        (self.side, self.guest, self.shared) = (self.table.host(), false, false);
        self.draft.clear();
    }

    pub fn watching(&self) -> bool {
        self.side >= ARMIES
    }

    fn people(&self) -> Vec<(usize, u8)> {
        let mut people: Vec<_> = (0..PLACES).filter_map(|p| Some((p, self.table.id(p)?))).collect();
        people.sort_by_key(|p| (p.1 != HOST, p.0 != self.side));
        people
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
        (self.removing, self.leveling, self.teaming, self.mapping) = (None, None, None, false);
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
            (_, false, _) => "Play Offline".into(),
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

    fn fresh(&self) -> Table {
        let mut table = Table::new(&self.nick);
        table.limit(self.rules.0, self.rules.1);
        table
    }

    pub fn recall(&mut self, plastic: Option<&str>, most: Option<&str>) {
        let number = |text: Option<&str>| text.and_then(|t| t.parse::<u32>().ok()).map(|n| n.min(1 << 20));
        self.table.limit(number(plastic).map_or(self.rules.0, |n| n as i32), number(most).map_or(self.rules.1, |n| n as usize));
        self.rules = (self.table.plastic, self.table.most);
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
        self.rules = (self.table.plastic, self.table.most);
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
        let (placing, mapping) = (self.placing.take(), std::mem::take(&mut self.mapping));
        let (leveling, teaming) = (self.leveling.take(), self.teaming.take());
        match name {
            "lobby:start" if self.ready() => return Some(Choice::Start),
            "lobby:open" => {
                let seat = pick(ARMIES);
                if self.table.computer(seat) {
                    self.table.seat(seat, FRIEND);
                }
            }
            "lobby:ai" => {
                let seat = pick(ARMIES);
                if !self.table.computer(seat) && !self.table.person(seat) {
                    self.table.seat(seat, NORMAL);
                }
            }
            "lobby:levels" => self.leveling = Some(pick(ARMIES)).filter(|s| self.table.computer(*s) && leveling != Some(*s)),
            "lobby:level" => {
                let level = pick(LEVELS.len()) as u8 + 1;
                leveling.into_iter().for_each(|seat| self.table.seat(seat, level));
            }
            "lobby:remove" => {
                let place = pick(PLACES);
                if self.table.id(place).is_some() && self.sure(place, self.table.title(place)) {
                    self.table.open(place);
                }
            }
            "lobby:teams" => self.teaming = Some(pick(ARMIES)).filter(|s| teaming != Some(*s)),
            "lobby:team" => {
                let team = pick(TEAMS.len()) as u8;
                teaming.into_iter().for_each(|seat| self.table.join_team(seat, team));
            }
            "lobby:color" => self.picking = Some(pick(ARMIES)),
            "lobby:close" => {}
            "lobby:paint" => picking.into_iter().for_each(|n| self.table.paint(n, pick(COLORS) as u8)),
            "lobby:watch" => _ = self.table.watch(pick(ARMIES)),
            "lobby:move" => self.moving = self.table.id(pick(PLACES)).filter(|id| moving != Some(*id)),
            "lobby:put" => {
                let seat = pick(ARMIES);
                let who = moving.or((!self.shared).then_some(HOST));
                who.filter(|_| !self.table.computer(seat)).into_iter().for_each(|id| self.table.sit(id, seat));
            }
            "lobby:spot" => self.placing = Some(pick(ARMIES)).filter(|s| placing != Some(*s)),
            "lobby:maps" => self.mapping = !mapping,
            "lobby:map" => self.map = pick(MAPS.len()),
            "lobby:stand" => placing.into_iter().for_each(|spot| self.table.trade(pick(ARMIES), spot)),
            _ => return None,
        }
        self.message.clear();
        self.side = self.table.host();
        None
    }

    fn guest_pick(&mut self, name: &str, mut pick: impl FnMut(usize) -> usize) -> Option<Choice> {
        let (picking, moving, teaming) = (self.picking.take(), self.moving.take(), self.teaming.take());
        if name == "lobby:paint" {
            return picking.map(|_| Choice::Ask(Ask::Color(pick(COLORS) as u8)));
        }
        if name == "lobby:team" {
            return teaming.map(|_| Choice::Ask(Ask::Team(pick(TEAMS.len()) as u8)));
        }
        let own = !self.watching() && pick(ARMIES) == self.side;
        let ready = own && self.table.seats[self.side].ready;
        match name {
            "lobby:color" if own && !ready => self.picking = Some(self.side),
            "lobby:teams" if own && !ready => self.teaming = Some(self.side).filter(|_| teaming.is_none()),
            "lobby:move" if own => self.moving = self.table.id(self.side).filter(|_| moving.is_none()),
            _ => {}
        }
        Some(Choice::Ask(match name {
            "lobby:watch" if own => Ask::Watch,
            "lobby:ready" if !self.watching() => Ask::Ready(!self.table.seats[self.side].ready),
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
            if !input.press.is_some_and(|(at, _)| screen.ui.place("teams").is_some_and(|p| (0..2).all(|i| {
                let at = at[i] * [size.0, size.1][i] as f32 - p[i];
                (0.0..=p[i + 2]).contains(&at)
            }))) {
                self.teaming = None;
            }
            (self.placing, self.removing, self.leveling, self.mapping) = (None, None, None, false);
        }
        if input.cancel {
            let mapping = std::mem::take(&mut self.mapping);
            let listing = self.placing.take().is_some() || self.leveling.take().is_some() || self.teaming.take().is_some() || mapping;
            if !listing && self.moving.take().is_none() {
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
                    self.table = self.fresh();
                    self.side = self.table.host();
                    if self.lobby.is_empty() && !self.nick.is_empty() {
                        self.lobby = meet::tidy(&format!("{}'s game", self.nick), meet::LONGEST_LOBBY);
                    }
                }
                "create:reach" if self.page == Page::Create => self.reach = pick(REACH.len()),
                "create:go" if self.page == Page::Create => choice = self.create(),
                "crew:remove" if self.playing && self.leading => {
                    let place = pick(PLACES);
                    if let Some(name) = self.crew.iter().find(|c| c.place == place && !c.host).map(|c| c.name.clone()) {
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

    pub fn talk(values: &mut Values, list: &str, chat: &[&Said]) {
        values.rows(list, chat.len());
        for (n, said) in chat.iter().enumerate() {
            let (tag, kind) = CHANNELS[said.channel as usize];
            values.put(list, n, "tag", format_args!("{}", if said.name.is_empty() { "" } else { tag }));
            values.put(list, n, "channel", format_args!("{kind}"));
            values.put(list, n, "color", format_args!("{}", said.color.map_or(if said.name.is_empty() { "nobody" } else { "white" }, |c| NAMES[c as usize])));
            values.put(list, n, "frame", format_args!("{}", if said.color.is_some() { PLAYER } else { EYE }));
            values.put(list, n, "host", format_args!("{}", if said.host { "yes" } else { "" }));
            values.put(list, n, "name", format_args!("{}", said.name));
            values.put(list, n, "text", format_args!("{}", said.text));
        }
    }

    pub fn show(&self, values: &mut Values, mods: &Mods, keys: &Keys, hidden: bool) {
        let page = if hidden { Page::Shut } else { self.page };
        values.flag("playing", self.playing);
        values.set("info.side", format_args!("{}", if page == Page::Main && !self.playing { "aside" } else { "" }));
        values.flag("backdrop", page != Page::Shut && !self.playing);
        values.flag("menu", page == Page::Main);
        values.flag("front", !self.playing);
        values.flag("lobby", page == Page::Lobby);
        values.flag("create", page == Page::Create);
        values.set("nick", format_args!("{}", self.nick));
        values.flag("crew", page == Page::Main && self.playing && !self.crew.is_empty());
        values.rows("crew", self.crew.len());
        for (n, Mate { place, color, name, ping, host }) in self.crew.iter().enumerate() {
            let sure = self.removing.as_ref().is_some_and(|r| r.0 == *place && r.1 == *name);
            signal(values, "crew", n, *ping);
            let mut put = |field: &str, value: std::fmt::Arguments| values.put("crew", n, field, value);
            let yes = |v: bool| if v { "yes" } else { "" };
            put("n", format_args!("{place}"));
            put("name", format_args!("{name}"));
            put("host", format_args!("{}", yes(*host)));
            put("color", format_args!("{}", color.map_or("white", |c| NAMES[c as usize])));
            put("player", format_args!("{}", yes(color.is_some())));
            put("watcher", format_args!("{}", yes(color.is_none())));
            put("remove", format_args!("{}", yes(self.leading && !host)));
            put("state", format_args!("{}", if sure { "sure" } else { "" }));
            put("sure", format_args!("{}", yes(sure)));
            put("calm", format_args!("{}", yes(!sure)));
        }
        values.flag("join", page == Page::Join);
        values.flag("benchmark", page == Page::Benchmark);
        values.set("menu.kind", format_args!("{}", if self.playing { "pause" } else { "front" }));
        let rows = if self.playing { &PAUSE[..] } else { &TITLE };
        let rows = || rows.iter().filter(|r| r.1 != if self.linked { "menu:restart" } else { "menu:pause" } && !(r.0.is_empty() && self.pause.is_empty()));
        values.rows("menu", rows().count());
        for (i, (name, action)) in rows().enumerate() {
            values.put("menu", i, "name", format_args!("{}", if name.is_empty() { self.pause } else { name }));
            values.put("menu", i, "action", format_args!("{action}"));
            values.put("menu", i, "state", format_args!("{}", if i == 0 && self.playing { "first" } else { "" }));
            let icon = match *action {
                "menu:settings" => Some(COG),
                "menu:quit" => Some(EXIT),
                _ => None,
            };
            values.put("menu", i, "icon", format_args!("{}", if icon.is_some() { "yes" } else { "" }));
            values.put("menu", i, "frame", format_args!("{}", icon.unwrap_or(0)));
        }
        let (table, host) = (&self.table, !self.guest);
        let moving = self.moving.and_then(|id| table.place(id)).filter(|p| host || *p == self.side);
        let yes = |v: bool| if v { "yes" } else { "" };
        let sure = |place: usize| self.removing.as_ref().is_some_and(|r| r.0 == place && r.1 == table.title(place));
        values.rows("seats", ARMIES);
        for (n, seat) in table.seats.iter().enumerate() {
            let color = seat.color as usize;
            let mut put = |name: &str, value: std::fmt::Arguments| values.put("seats", n, name, value);
            let (you, person) = (n == self.side, table.person(n));
            let computer = table.computer(n);
            let still = moving.is_none() || computer || (!host && !you);
            let back = !self.shared && host && self.watching() && still && !computer;
            put("put", format_args!("{}", yes(host && moving.is_some_and(|m| m != n) && !computer)));
            put("put.icon", format_args!("{}", if person { SWAP } else { ARROW }));
            put("leave", format_args!("{}", yes(moving == Some(n))));
            put("put.name", format_args!("{}", match moving {
                Some(m) if person => format!("Swap {} with {}", table.title(m), table.title(n)),
                Some(m) => format!("Move {} here", table.title(m)),
                None => String::new(),
            }));
            put("watch", format_args!("{}", yes(host || you)));
            put("n", format_args!("{n}"));
            put("color", format_args!("{}", NAMES[color]));
            put("name", format_args!("{}", TITLES[color]));
            put("you", format_args!("{}", yes(still && you)));
            put("choose", format_args!("{}", yes(still && host && !you && !person)));
            put("back", format_args!("{}", yes(back)));
            put("friend.here", format_args!("{}", yes(still && !you && person)));
            put("told", format_args!("{}", yes(!host && !you && !person)));
            put("remove", format_args!("{}", yes(host && !you && person)));
            put("free", format_args!("{}", if computer { "" } else { "on" }));
            put("ai", format_args!("{}", if computer { "on" } else { "" }));
            put("computer", format_args!("{}", yes(computer)));
            put("level", format_args!("{}", if computer { LEVELS[seat.who as usize - 1] } else { "" }));
            put("level.state", format_args!("{}", if self.leveling == Some(n) { "on" } else { "" }));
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
            put("set", format_args!("{}", yes(person && !boss && seat.ready)));
            put("used", format_args!("{}", yes(host || you && !seat.ready)));
            put("team", format_args!("{}", TEAMS[seat.team as usize]));
            put("team.state", format_args!("{}", if self.teaming == Some(n) { "on" } else { "" }));
        }
        let leveling = self.leveling.filter(|n| page == Page::Lobby && host && table.computer(*n));
        values.flag("leveling", leveling.is_some());
        values.set("level.row", format_args!("{}", leveling.unwrap_or(0)));
        let teaming = self.teaming.filter(|n| page == Page::Lobby && (host || *n == self.side));
        values.flag("teaming", teaming.is_some());
        values.set("team.row", format_args!("{}", teaming.unwrap_or(0)));
        let people = self.people();
        values.rows("people", people.len());
        for (n, &(place, id)) in people.iter().enumerate() {
            let seat = table.seats.get(place);
            let ping = self.pings.iter().find(|p| p.0 == id);
            signal(values, "people", n, ping.map(|p| p.1));
            let mut put = |name: &str, value: std::fmt::Arguments| values.put("people", n, name, value);
            put("n", format_args!("{place}"));
            put("name", format_args!("{}", table.title(place)));
            put("color", format_args!("{}", seat.map_or("white", |s| NAMES[s.color as usize])));
            put("frame", format_args!("{}", if seat.is_some() { PLAYER } else { EYE }));
            put("host", format_args!("{}", yes(id == HOST)));
            put("set", format_args!("{}", yes(id != HOST && seat.is_some_and(|s| s.ready))));
            put("move", format_args!("{}", yes(host && seat.is_none() && !sure(place))));
            put("room", format_args!("{}", match (host && id != HOST, seat.is_some(), sure(place)) {
                (true, true, true) => "tight",
                (true, true, false) => "near",
                (true, false, _) => "close",
                _ => "",
            }));
            put("remove", format_args!("{}", yes(host && id != HOST)));
            put("sure", format_args!("{}", yes(sure(place))));
            put("calm", format_args!("{}", yes(!sure(place))));
            put("cross.state", format_args!("{}", if sure(place) { "sure" } else { "" }));
            put("state", format_args!("{}", if self.moving == Some(id) { "on" } else { "" }));
            put("button", format_args!("{}", if self.moving == Some(id) { CANCEL } else { MOVE }));
        }
        values.set("people.count", format_args!("{} of {LOBBY}", people.len()));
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
        values.rows("spots", ARMIES);
        let placing = self.placing.filter(|_| page == Page::Lobby && host);
        let armies = || (0..ARMIES).filter(|n| table.plays(*n));
        values.set("spots.open", format_args!("{}", placing.unwrap_or(0)));
        values.flag("placing", placing.is_some());
        values.rows("placing", if placing.is_some() { armies().count() } else { 0 });
        for (row, n) in armies().enumerate().filter(|_| placing.is_some()) {
            values.put("placing", row, "n", format_args!("{n}"));
            values.put("placing", row, "color", format_args!("{}", NAMES[table.seats[n].color as usize]));
            values.put("placing", row, "name", format_args!("{}", called(table, n)));
            values.put("placing", row, "state", format_args!("{}", if table.spot(n) == placing { "on" } else { "" }));
        }
        for spot in 0..ARMIES {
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
        list("maps", self.map, &mut MAPS.iter().map(|(name, most)| format!("{name} ({most})")));
        list("levels", leveling.map_or(LEVELS.len(), |n| table.seats[n].who as usize - 1), &mut LEVELS.iter().map(|l| l.to_string()));
        list("teams", teaming.map_or(0, |n| table.seats[n].team as usize), &mut TEAMS.iter().map(|t| t.to_string()));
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
            0 if self.password.is_empty() => "Everyone can see your lobby and join",
            0 => "Everyone can see your lobby, but only people with the password can join",
            _ => "Only people on your own network can see it and join",
        }));
        let (name, most) = MAPS[self.map];
        values.set("map.name", format_args!("{name} ({most})"));
        values.set("map.state", format_args!("{}", if self.mapping { "on" } else { "" }));
        values.flag("mapping", self.mapping && host);
        values.flag("sharing", self.linked_up());
        values.flag("ready", self.ready());
        values.set("ready.state", format_args!("{}", if own { "on" } else { "" }));
        values.set("ready.button", format_args!("{}", if own { "Ready" } else { "Ready?" }));
        values.flag("set", own);
        values.set("start.button", format_args!("{}", if !host || table.agreed() { "Start" } else { "Waiting for everyone to be ready" }));
        values.set("chat.draft", format_args!("{}", self.draft));
        values.flag("old.host", self.online == Some(Online::Refused(net::TOO_OLD)));
        values.set("lobby.name", format_args!("{}", self.lobby));
        values.set("lobby.password", format_args!("{}", self.password));
        values.set("lobby.state", format_args!("{}", self.light()));
        values.set("lobby.warn", format_args!("{}", if self.light() == "failed" { "bad" } else { "" }));
        values.set("lobby.says", format_args!("{}", match self.online {
            None if self.reach == 0 => "Going online...".into(),
            None => "Friends on your own network choose Join and pick your lobby".into(),
            Some(Online::Asking) => "Going online...".into(),
            Some(Online::Up) => format!("Online. Friends choose Join and pick: {}", self.lobby),
            Some(Online::Silent) => "The online service isn't answering. Still trying. Your own network still works".to_string(),
            Some(Online::Refused(net::TOO_OLD)) => net::TOO_OLD.into(),
            Some(Online::Refused(why)) => format!("{why}: press Back, then Host"),
        }));
        values.set("menu.message", format_args!("{}", self.message));
        let waiting = table.watchers.iter().flatten().filter(|w| w.id != HOST).count();
        let open = table.seats.iter().any(|s| s.who == FRIEND && !s.joined);
        values.set("seats.say", format_args!("{}", match (host, table.opposed()) {
            (false, _) if self.watching() => "You are watching. The host can put you in a player's place",
            (false, _) if own => "You are ready. To change your colour or team, press Ready again first",
            (false, _) => "Choose your colour and team, then press Ready",
            _ if moving.is_some() => "Now choose where to move them",
            _ if self.shared && waiting > 0 && open => "Press the arrows beside someone who is watching, then choose their place",
            _ if self.shared && table.people() == 1 => "People who join start by watching, and you move them to an open place",
            (_, true) if self.watching() => if self.shared { "You are watching this battle. Press the arrows beside your name to take a place" } else { "You are watching this battle. Press Move here to take an open place" },
            (_, true) if self.shared => "Open places can stay empty. If you change someone's colour or team, they have to press Ready again",
            (_, true) => "Click a colour to change it. Open places stay empty. AI plays by the same rules as you",
            _ if (0..ARMIES).filter(|n| table.plays(*n)).count() < 2 => "A battle needs two armies. Set an open place to AI, or move someone into it",
            _ => "Everyone is on one team. Change someone's team to start",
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
        assert_eq!(click(&mut menu, &mut screen, "lobby:ai 1"), None);
        assert_eq!(menu.leveling, None);
        assert_eq!(click(&mut menu, &mut screen, "lobby:levels 1"), None);
        assert_eq!(click(&mut menu, &mut screen, "lobby:level 2"), None);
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
        assert!(menu.page == Page::Main && !menu.hosting() && menu.table == Table { plastic: 5000, most: 100, ..Table::new("Al") });
        for (plastic, most, kept) in [(None, None, (5000, 100)), (Some("250"), Some("90"), (250, 90)), (Some("-3"), Some("lots"), (250, 90)), (Some("99999999"), Some("1"), (10000, 10))] {
            menu.recall(plastic, most);
            assert_eq!((menu.rules, menu.fresh().plastic, menu.fresh().most), (kept, kept.0, kept.1));
        }
        let theirs = Table::new("Sam");
        menu.visit(theirs, 4, true);
        menu.limit("lobby:plastic", 700.0);
        click(&mut menu, &mut screen, "menu:back");
        assert_eq!((menu.table.plastic, menu.table.most), (10000, 10));
    }

    #[test]
    fn a_monkey_can_not_break_the_menus() {
        use crate::wire::tests::{Dice, wild_table};
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(true);
        let mut mods = Mods::load(None, &mut screen);
        let mut dice = Dice(3);
        let mut seen = std::collections::BTreeSet::new();
        for n in 0..12_000 {
            let mut input = Input { enter: dice.roll(12) == 0, cancel: dice.roll(40) == 0, ..Default::default() };
            for _ in 0..200 {
                let at = [dice.roll(1600) as f32, dice.roll(900) as f32];
                if let Hit::Action(name) = screen.ui.hit(at) {
                    let name = name.to_string();
                    if ["menu:quit", "game:folder", "mods:new", "benchmark:copy"].contains(&name.as_str()) || name == "menu:back" && dice.roll(8) > 0 {
                        continue;
                    }
                    seen.insert(name.split(' ').next().unwrap().to_string());
                    input.press = Some(([at[0] / 1600.0, at[1] / 900.0], 1));
                    break;
                }
            }
            let choice = menu.update(&mut input, &mut screen, (1600, 900), &mut mods);
            assert!(choice != Some(Choice::Start) || menu.ready(), "step {n}");
            for (name, value) in std::mem::take(&mut screen.asked) {
                menu.limit(&name, value.parse().unwrap_or(f32::NAN));
            }
            match dice.roll(12) {
                0 if menu.page == Page::Lobby => menu.table = wild_table(&mut dice),
                1 if menu.page == Page::Join => {
                    let table = wild_table(&mut dice);
                    let side = (0..PLACES).filter(|p| table.id(*p).is_some_and(|id| id != HOST)).last();
                    side.into_iter().for_each(|side| menu.visit(table.clone(), side as u8, true));
                }
                2 => menu.found = (0..dice.roll(60)).map(|n| Found::online(&"W".repeat(n), n % 2 == 0)).collect(),
                3 => menu.rename(["", "Sam", "WWWWWWWWWWWWWWWWWWWWWWWW"][dice.roll(3)]),
                4 => menu.side = if menu.guest { dice.roll(PLACES) } else { menu.table.host() },
                5 => (menu.playing, menu.linked, menu.leading) = (dice.roll(3) == 0, dice.roll(2) == 0, dice.roll(2) == 0),
                6 => menu.pings = (0..16).map(|id| (id, dice.roll(65536) as u16)).collect(),
                _ => {}
            }
            if menu.page == Page::Shut {
                menu.page = Page::Main;
            }
            assert!(menu.table.id(menu.table.host()) == Some(HOST), "step {n}");
            menu.show(&mut screen.ui.values, &mods, &Keys::usual(), false);
            screen.ui.values.flag("keys", false);
            screen.ui.update([1600.0, 900.0], 1.0, None, false);
        }
        assert!(seen.len() > 35, "{seen:?}");
    }

    #[test]
    fn four_armies_can_take_sides() {
        let mut screen = Screen::new().unwrap();
        let mut menu = Menu::new(true);
        click(&mut menu, &mut screen, "menu:play");
        for action in ["lobby:ai 2", "lobby:levels 2", "lobby:level 0", "lobby:ai 3", "lobby:teams 2", "lobby:team 1", "lobby:teams 0", "lobby:team 1", "lobby:teams 3", "lobby:team 2", "lobby:teams 1", "lobby:team 2", "lobby:color 0"] {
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
        for action in ["lobby:teams 1", "lobby:team 1", "lobby:open 3"] {
            click(&mut menu, &mut screen, action);
        }
        assert_eq!(menu.start().team, [0, 0, 0, 3]);
        assert!(!menu.ready());
        menu.shared = true;
        assert_eq!(menu.start().armies().collect::<Vec<_>>(), [0, 1, 2]);
        menu.table.welcome(3, "Sam");
        click(&mut menu, &mut screen, "lobby:move 4");
        assert_eq!(click(&mut menu, &mut screen, "lobby:put 3"), None);
        assert!(menu.table.person(3) && menu.moving.is_none());
        for (action, place) in [("lobby:move 3", 3), ("lobby:move 3", 3), ("lobby:move 3", 3), ("lobby:put 0", 0), ("lobby:move 0", 0), ("lobby:watch 0", 4), ("lobby:move 4", 4), ("lobby:put 0", 0), ("lobby:move 0", 0), ("lobby:put 3", 3)] {
            click(&mut menu, &mut screen, action);
            assert_eq!((menu.table.place(3), menu.side), (Some(place), menu.table.host()), "{action}");
            assert_eq!(menu.people()[0].1, HOST);
            let own = std::mem::replace(&mut menu.side, menu.table.place(3).unwrap());
            assert_eq!([menu.people()[0].1, menu.people()[1].1], [HOST, 3]);
            menu.side = own;
        }
        click(&mut menu, &mut screen, "lobby:move 3");
        menu.host_pick("lobby:put", |_| 1);
        assert!(menu.table.computer(1) && menu.table.person(3));
        assert!(!menu.ready());
        menu.table.ask(3, Ask::Ready(true));
        for change in [["lobby:teams 3", "lobby:team 3"], ["lobby:color 3", "lobby:paint 9"]] {
            assert!(menu.ready());
            change.iter().for_each(|action| _ = click(&mut menu, &mut screen, action));
            assert!(!menu.ready(), "{change:?}");
            menu.table.ask(3, Ask::Ready(true));
        }
        assert_eq!((menu.table.seats[3].team, menu.colors()[3]), (3, 9));
        assert_eq!(click(&mut menu, &mut screen, "lobby:start"), Some(Choice::Start));
        assert_eq!(menu.start().ai[3], Skill::Person);
        for action in ["lobby:remove 3", "lobby:teams 0", "lobby:remove 3"] {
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
        for action in ["menu:play", "lobby:move 0", "lobby:watch 0", "lobby:ai 0", "lobby:levels 0", "lobby:level 2"] {
            click(&mut menu, &mut screen, action);
        }
        assert!(menu.watching() && menu.ready());
        assert_eq!(menu.start().ai[..2], [Skill::Hard, Skill::Normal]);
        click(&mut menu, &mut screen, "lobby:open 1");
        assert!(!menu.ready());
        click(&mut menu, &mut screen, "lobby:put 1");
        assert!(!menu.watching() && menu.side == 1 && menu.start().ai[..2] == [Skill::Hard, Skill::Person]);
        click(&mut menu, &mut screen, "lobby:spot 2");
        click(&mut menu, &mut screen, "lobby:stand 1");
        assert_eq!(menu.start().spot, [0, 2, 1, 3]);
        click(&mut menu, &mut screen, "lobby:spot 1");
        click(&mut menu, &mut screen, "lobby:maps");
        assert!(menu.mapping && menu.placing.is_none());
        click(&mut menu, &mut screen, "lobby:map 0");
        assert!(!menu.mapping);
        click(&mut menu, &mut screen, "lobby:spot 1");
        click(&mut menu, &mut screen, "lobby:stand 1");
        assert_eq!(menu.start().spot, [0, 1, 2, 3]);
        click(&mut menu, &mut screen, "lobby:spot 0");
        click(&mut menu, &mut screen, "lobby:stand 1");
        assert_eq!((menu.start().spot[..2].to_vec(), menu.placing), (vec![1, 0], None));
        click(&mut menu, &mut screen, "lobby:ai 2");
        click(&mut menu, &mut screen, "lobby:ai 3");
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
        for (action, ask) in [("lobby:ready", Ask::Ready(true)), ("lobby:team 3", Ask::Team(3))] {
            if action != "lobby:ready" {
                assert_eq!(click(&mut menu, &mut screen, "lobby:teams 2"), None);
            }
            assert_eq!(click(&mut menu, &mut screen, action), Some(Choice::Ask(ask)));
        }
        menu.table.seats[2].ready = true;
        show(&menu, &mut screen);
        for y in (0..900).step_by(6) {
            for x in (0..1600).step_by(8) {
                if let Hit::Action(name) = screen.ui.hit([x as f32, y as f32]) {
                    assert!(!name.starts_with("lobby:color") && !name.starts_with("lobby:team"), "{name}");
                }
            }
        }
        for action in ["lobby:color", "lobby:teams"] {
            assert_eq!(menu.guest_pick(action, |_| 2), None);
            assert!(menu.picking.is_none() && menu.teaming.is_none(), "{action}");
        }
        menu.table.seats[2].ready = false;
        assert_eq!(click(&mut menu, &mut screen, "lobby:color 2"), None);
        assert_eq!(click(&mut menu, &mut screen, "lobby:paint 5"), Some(Choice::Ask(Ask::Color(5))));
        click(&mut menu, &mut screen, "lobby:move 2");
        assert_eq!(click(&mut menu, &mut screen, "lobby:watch 2"), Some(Choice::Ask(Ask::Watch)));
        show(&menu, &mut screen);
        for y in (0..900).step_by(6) {
            for x in (0..1600).step_by(8) {
                if let Hit::Action(name) = screen.ui.hit([x as f32, y as f32]) {
                    let own = ["lobby:ready", "lobby:color 2", "lobby:say", "menu:back", "lobby:name", "lobby:move 2"];
                    assert!(own.contains(&name) || name == "lobby:teams 2", "{name}");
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
        assert_eq!(screen.ui.values.list("menu").unwrap().1, PAUSE.len() - 2);
        menu.pause = "Ask to pause";
        show(&menu, &mut screen);
        assert_eq!(screen.ui.values.list("menu").unwrap().1, PAUSE.len() - 1);
        assert_eq!(click(&mut menu, &mut screen, "menu:pause"), Some(Choice::Pause));
        menu.linked = false;
        assert_eq!(click(&mut menu, &mut screen, "menu:restart"), Some(Choice::Restart));
    }
}
