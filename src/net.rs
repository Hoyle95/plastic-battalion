use crate::stream::Stream;
use crate::table::{HOST, LONGEST_NAME, Table, tidy};
use crate::wire::{Message, decode, encode};
use meet::talk::{self, Ask, Notice, Tell};
use meet::{LONGEST_LOBBY, LONGEST_PASSWORD};
use std::collections::VecDeque;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const PORT: u16 = 24680;
pub const SERVER: &str = "play.plasticbattalion.com";
pub const GONE: Duration = Duration::from_secs(20);
const HELLO: &[u8; 8] = b"PLASTICB";
const CALL: &[u8; 8] = b"PLASTIC?";
const VERSION: usize = 24;
const NAME: usize = LONGEST_NAME * 4 + 1;
const CARD: usize = 8 + VERSION + NAME;
const REPLY: usize = CARD + 10;
const LARGEST: usize = 1 << 18;
const AHEAD: usize = 256;
const TRIPS: usize = 6;
const BEAT: Duration = Duration::from_secs(1);
const PATIENCE: Duration = Duration::from_secs(8);
const FORGET: Duration = Duration::from_secs(4);
const MOST_FOUND: usize = 4;
const MOST_FAR: usize = 45;
const GREETS: usize = 32;
const HOLES: usize = 16;
const AGAIN: Duration = Duration::from_millis(150);
const STRAIGHT: Duration = Duration::from_millis(2500);
const LINGER: Duration = Duration::from_secs(2);
const HURRY: Duration = Duration::from_millis(400);
const RETRY: Duration = Duration::from_secs(5);
const KEEP: Duration = Duration::from_secs(10);
const MISSES: u32 = 4;

const KNOCK: u8 = 0xD1;
const WELCOME: u8 = 0xD2;
const DATA: u8 = 0xD5;
const REFUSED: u64 = 0;
const BARRED: u64 = 1;
const MOST_BARRED: usize = 64;
const HOLE: [u8; 9] = [0xD0; 9];

pub const FULL: u8 = 0;
pub const STARTED: u8 = 1;
pub const REMOVED: u8 = 2;
pub const DIFFERS: u8 = 3;

const SAME_VERSION: &str = "You both need the same version of the game";
const LOST: &str = "The connection was lost";
const UNREACHED: &str = "The online service can't be reached. Playing on your own network still works";

pub fn sorry(why: u8) -> &'static str {
    match why {
        FULL => "That battle is full",
        STARTED => "That battle has already started",
        REMOVED => "The host has removed you",
        DIFFERS => "Your game stopped matching the others, so your battle has ended",
        _ => "That game can't be joined",
    }
}

fn refusal(why: u8) -> &'static str {
    match why {
        talk::TAKEN => "Another lobby has that name. Choose a different one",
        talk::RUDE => "That name can't be used. Choose a different one",
        talk::BUSY => "The online service is full. Try again in a while",
        talk::ABSENT => "There is no lobby with that name",
        talk::LOCKED => "That lobby needs the right password",
        talk::FULL => sorry(FULL),
        talk::STARTED => sorry(STARTED),
        talk::OTHER => SAME_VERSION,
        talk::TOO_MANY => "Too many wrong passwords. Try again in five minutes",
        _ => sorry(u8::MAX),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Path {
    Straight(SocketAddrV4),
    Relay(u64),
}

struct Peer {
    own: u64,
    their: u64,
    path: Path,
    stream: Stream,
    partial: Vec<u8>,
    inbox: VecDeque<Message>,
    begun: Instant,
    left: Option<(Instant, u32)>,
    dead: bool,
}

impl Peer {
    fn new(own: u64, their: u64, path: Path) -> Peer {
        let now = Instant::now();
        Peer { own, their, path, stream: Stream::new(now), partial: Vec::new(), inbox: VecDeque::new(), begun: now, left: None, dead: false }
    }

    fn flush(&mut self, now: Instant, post: &Post) {
        let (their, path) = (self.their, self.path);
        self.stream.packets(now, &mut |data| post.send(path, &sealed(their, data)));
    }

    fn part(&mut self, post: &Post) {
        let (their, path) = (self.their, self.path);
        self.stream.farewell(&mut |data| post.send(path, &sealed(their, data)));
    }

    fn hear(&mut self, now: Instant, data: &[u8]) {
        let room = self.inbox.len() < AHEAD || self.left.is_some();
        let Some(new) = self.stream.read(now, data, room) else { return };
        if self.left.is_some() {
            return;
        }
        self.partial.extend(new);
        let mut at = 0;
        while let Some(size) = self.partial[at..].first_chunk::<4>().map(|s| u32::from_le_bytes(*s) as usize) {
            if size > LARGEST {
                self.dead = true;
                break;
            }
            let Some(body) = self.partial.get(at + 4..at + 4 + size) else { break };
            match decode(body) {
                Some(Message::Pong(stamp)) => self.inbox.push_back(Message::Pong((self.begun.elapsed().as_millis() as u32).wrapping_sub(stamp))),
                Some(message) => self.inbox.push_back(message),
                None => {
                    self.dead = true;
                    break;
                }
            }
            at += 4 + size;
        }
        self.partial.drain(..at);
    }
}

fn sealed(token: u64, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(9 + data.len());
    out.push(DATA);
    out.extend(token.to_le_bytes());
    out.extend(data);
    out
}

struct Post<'a> {
    socket: &'a UdpSocket,
    server: Option<SocketAddrV4>,
}

impl Post<'_> {
    fn send(&self, path: Path, data: &[u8]) {
        let _ = match (path, self.server) {
            (Path::Straight(to), _) => self.socket.send_to(data, to),
            (Path::Relay(pass), Some(server)) => self.socket.send_to(&talk::wrap(pass, data), server),
            _ => return,
        };
    }

    fn ask(&self, ask: &Ask, cookie: u64) {
        if let Some(server) = self.server {
            let _ = self.socket.send_to(&ask.encode(cookie), server);
        }
    }
}

struct Greet {
    own: u64,
    their: u64,
    name: String,
    since: Instant,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Online {
    Asking,
    Up,
    Silent,
    Refused(&'static str),
}

struct Shown {
    notice: Notice,
    cookie: u64,
    asked: Option<Instant>,
    misses: u32,
    how: Online,
}

#[derive(Default)]
struct State {
    peers: Vec<Peer>,
    door: Option<(&'static str, String)>,
    hosted: bool,
    card: Option<Vec<u8>>,
    greets: Vec<Greet>,
    arrivals: VecDeque<(u64, String)>,
    server: Option<SocketAddrV4>,
    shown: Option<Shown>,
    holes: Vec<(SocketAddrV4, Instant)>,
    dug: Option<Instant>,
    barred: Vec<Ipv4Addr>,
    passes: VecDeque<(u64, Ipv4Addr)>,
}

struct Hub {
    socket: UdpSocket,
    state: Mutex<State>,
}

impl Hub {
    fn start(socket: UdpSocket, state: State) -> std::io::Result<Arc<Hub>> {
        socket.set_nonblocking(false)?;
        socket.set_read_timeout(Some(Duration::from_millis(5)))?;
        let hub = Arc::new(Hub { socket, state: Mutex::new(state) });
        let own = hub.clone();
        std::thread::spawn(move || own.run());
        Ok(hub)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn run(self: Arc<Hub>) {
        let mut data = [0; 2048];
        let mut ticked = Instant::now();
        loop {
            match self.socket.recv_from(&mut data) {
                Ok((size, SocketAddr::V4(from))) => self.state().hear(&self.socket, from, &data[..size]),
                Err(e) if !matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::ConnectionReset | ErrorKind::Interrupted) => std::thread::sleep(Duration::from_millis(5)),
                _ => {}
            }
            let now = Instant::now();
            if now - ticked >= Duration::from_millis(4) {
                ticked = now;
                let mut state = self.state();
                state.tick(&self.socket, now);
                if state.peers.is_empty() && Arc::strong_count(&self) == 1 {
                    return;
                }
            }
        }
    }
}

impl State {
    fn whose(&self, path: Path) -> Option<Ipv4Addr> {
        match path {
            Path::Straight(at) => Some(*at.ip()),
            Path::Relay(pass) => self.passes.iter().find(|p| p.0 == pass).map(|p| p.1),
        }
    }

    fn bar(&mut self, ip: Ipv4Addr) {
        if self.barred.len() < MOST_BARRED && !self.barred.contains(&ip) {
            self.barred.push(ip);
        }
    }

    fn hear(&mut self, socket: &UdpSocket, from: SocketAddrV4, data: &[u8]) {
        let post = Post { socket, server: self.server };
        if self.server == Some(from) {
            if let Some((pass, inner)) = talk::unwrap(data) {
                return self.meet(&post, Path::Relay(pass), inner);
            }
            if let Some(tell) = Tell::decode(data) {
                return self.told(&post, tell);
            }
        }
        if data.len() == REPLY + 1 && data[..8] == CALL[..] {
            if let Some(card) = &self.card {
                post.send(Path::Straight(from), card);
            }
            return;
        }
        self.meet(&post, Path::Straight(from), data);
    }

    fn meet(&mut self, post: &Post, path: Path, data: &[u8]) {
        let now = Instant::now();
        let Some((token, body)) = data.get(1..).and_then(|d| d.split_first_chunk::<8>()).map(|(t, b)| (u64::from_le_bytes(*t), b)) else { return };
        match data[0] {
            DATA => {
                if let Some(n) = self.greets.iter().position(|g| g.own == token) {
                    let greet = self.greets.remove(n);
                    self.peers.push(Peer::new(greet.own, greet.their, path));
                    self.arrivals.push_back((greet.own, greet.name));
                }
                if let Some(peer) = self.peers.iter_mut().find(|p| p.own == token) {
                    peer.path = path;
                    peer.hear(now, body);
                }
            }
            KNOCK if data.len() == KNOCK_SIZE => {
                let Some((version, name)) = &self.door else { return };
                let own = card(version, name);
                let same = body[..8 + VERSION] == own[..8 + VERSION];
                let known = self.peers.iter().map(|p| (p.own, p.their)).chain(self.greets.iter().map(|g| (g.own, g.their))).find(|k| k.1 == token);
                let answer = match known {
                    _ if !same => REFUSED,
                    None if self.whose(path).is_some_and(|ip| self.barred.contains(&ip)) => BARRED,
                    Some((own, _)) => own,
                    None => {
                        if self.greets.len() >= GREETS {
                            self.greets.remove(0);
                        }
                        let own = meet::random();
                        self.greets.push(Greet { own, their: token, name: name_on(&body[..CARD]), since: now });
                        own
                    }
                };
                let mut reply = vec![WELCOME];
                reply.extend(token.to_le_bytes());
                reply.extend(answer.to_le_bytes());
                reply.extend(own);
                post.send(path, &reply);
            }
            _ => {}
        }
    }

    fn told(&mut self, post: &Post, tell: Tell) {
        let now = Instant::now();
        match tell {
            Tell::Cookie(cookie) => {
                if let Some(shown) = self.shown.as_mut().filter(|s| s.cookie != cookie) {
                    (shown.cookie, shown.asked) = (cookie, Some(now));
                    post.ask(&Ask::Open(shown.notice.clone()), cookie);
                }
            }
            Tell::Opened(key, how) => {
                if let Some(shown) = self.shown.as_mut().filter(|s| s.notice.key == key) {
                    shown.misses = 0;
                    shown.how = if how == talk::UP { Online::Up } else { Online::Refused(refusal(how)) };
                }
            }
            Tell::Guest { pass, to, near } if self.door.is_some() => {
                if self.passes.iter().all(|p| p.0 != pass) {
                    self.passes.push_back((pass, *to.ip()));
                    if self.passes.len() > MOST_BARRED {
                        self.passes.pop_front();
                    }
                }
                for to in [Some(to), near].into_iter().flatten() {
                    let room = self.holes.len() < HOLES;
                    match self.holes.iter_mut().find(|h| h.0 == to) {
                        Some(hole) => hole.1 = now,
                        None if room => self.holes.push((to, now)),
                        None => {}
                    }
                    post.send(Path::Straight(to), &HOLE);
                }
            }
            _ => {}
        }
    }

    fn tick(&mut self, socket: &UdpSocket, now: Instant) {
        let post = Post { socket, server: self.server };
        if self.door.is_none() {
            for (own, _) in self.arrivals.drain(..) {
                self.peers.iter_mut().filter(|p| p.own == own).for_each(|p| p.left = Some((now, 0)));
            }
        }
        self.greets.retain(|g| now - g.since < PATIENCE);
        let linger = if self.hosted && self.door.is_none() { HURRY } else { LINGER };
        self.peers.retain_mut(|p| {
            p.flush(now, &post);
            p.dead |= p.stream.broken;
            let Some((since, count)) = p.left else { return true };
            if p.stream.quiet() && now - since > Duration::from_millis(60) * count {
                p.part(&post);
                p.left = Some((since, count + 1));
            }
            now - since < linger && count < 4 && !p.dead
        });
        self.holes.retain(|h| now - h.1 < PATIENCE);
        if !self.holes.is_empty() && self.dug.is_none_or(|d| now - d > AGAIN) {
            self.dug = Some(now);
            self.holes.iter().for_each(|h| post.send(Path::Straight(h.0), &HOLE));
        }
        if let Some(shown) = self.shown.as_mut().filter(|_| self.server.is_some()) {
            let wait = if shown.how == Online::Up && shown.misses == 0 { KEEP } else { BEAT };
            if !matches!(shown.how, Online::Refused(_)) && shown.asked.is_none_or(|a| now - a > wait) {
                shown.asked = Some(now);
                shown.misses += 1;
                if shown.misses > MISSES {
                    shown.how = Online::Silent;
                }
                post.ask(&Ask::Open(shown.notice.clone()), shown.cookie);
            }
        }
    }
}

pub struct Line {
    hub: Arc<Hub>,
    own: u64,
    begun: Instant,
    pub heard: Instant,
    beat: Option<Instant>,
    trips: VecDeque<u32>,
}

impl Line {
    fn new(hub: Arc<Hub>, own: u64) -> Line {
        let begun = hub.state().peers.iter().find(|p| p.own == own).map_or(Instant::now(), |p| p.begun);
        Line { hub, own, begun, heard: Instant::now(), beat: None, trips: VecDeque::new() }
    }

    pub fn send(&self, message: &Message) {
        let mut state = self.hub.state();
        let post = Post { socket: &self.hub.socket, server: state.server };
        if let Some(peer) = state.peers.iter_mut().find(|p| p.own == self.own) {
            peer.stream.write(&encode(message));
            peer.flush(Instant::now(), &post);
        }
    }

    pub fn beat(&mut self) {
        if self.beat.is_none_or(|b| b.elapsed() > BEAT) {
            self.beat = Some(Instant::now());
            self.send(&Message::Ping(self.begun.elapsed().as_millis() as u32));
        }
    }

    fn take(&self) -> Result<Option<Message>, ()> {
        let mut state = self.hub.state();
        let peer = state.peers.iter_mut().find(|p| p.own == self.own).ok_or(())?;
        match peer.inbox.pop_front() {
            None if peer.dead || peer.stream.closed => Err(()),
            message => Ok(message),
        }
    }

    pub fn next(&mut self) -> Result<Option<Message>, ()> {
        loop {
            match self.take()? {
                Some(Message::Pong(trip)) => {
                    self.trips.push_back(trip);
                    if self.trips.len() > TRIPS {
                        self.trips.pop_front();
                    }
                }
                Some(message) => {
                    self.heard = Instant::now();
                    if let Message::Ping(stamp) = message {
                        self.send(&Message::Pong(stamp));
                        continue;
                    }
                    return Ok(Some(message));
                }
                None if self.heard.elapsed() < GONE => return Ok(None),
                None => return Err(()),
            }
        }
    }

    pub fn trip(&self) -> u32 {
        self.trips.iter().copied().max().unwrap_or(0)
    }

    pub fn bar(&self) {
        let mut state = self.hub.state();
        let path = state.peers.iter().find(|p| p.own == self.own).map(|p| p.path);
        if let Some(ip) = path.and_then(|p| state.whose(p)).filter(|ip| !ip.is_loopback()) {
            state.bar(ip);
        }
    }

    pub fn relayed(&self) -> bool {
        self.hub.state().peers.iter().any(|p| p.own == self.own && matches!(p.path, Path::Relay(_)))
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        let mut state = self.hub.state();
        let post = Post { socket: &self.hub.socket, server: state.server };
        if let Some(peer) = state.peers.iter_mut().find(|p| p.own == self.own) {
            peer.left = Some((Instant::now(), 0));
            peer.inbox.clear();
            peer.stream.close();
            peer.flush(Instant::now(), &post);
            peer.part(&post);
        }
    }
}

fn card(version: &str, name: &str) -> Vec<u8> {
    let mut out = HELLO.to_vec();
    let short = version.len().min(VERSION);
    out.extend(&version.as_bytes()[..short]);
    out.resize(8 + VERSION, 0);
    let name = tidy(name);
    out.push(name.len() as u8);
    out.extend(name.as_bytes());
    out.resize(CARD, 0);
    out
}

fn name_on(card: &[u8]) -> String {
    let name = &card[8 + VERSION..];
    let size = (name[0] as usize).min(NAME - 1);
    tidy(&String::from_utf8_lossy(&name[1..1 + size]))
}

const KNOCK_SIZE: usize = 1 + 8 + CARD + 8;

fn find_server(address: &str) -> Option<SocketAddrV4> {
    let full = if address.contains(':') { address.to_string() } else { format!("{address}:{}", meet::PORT) };
    lookup(&full)
}

pub fn newest(server: &str) -> Receiver<String> {
    let (tell, answer) = channel();
    let address = server.to_string();
    std::thread::spawn(move || ask_newest(&address).map(|version| tell.send(version)));
    answer
}

fn ask_newest(address: &str) -> Option<String> {
    let server = find_server(address)?;
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let (mut cookie, mut data) = (0, [0; 256]);
    for _ in 0..5 {
        socket.send_to(&Ask::Newest.encode(cookie), server).ok()?;
        match socket.recv_from(&mut data) {
            Ok((size, from)) if from == SocketAddr::V4(server) => match Tell::decode(&data[..size]) {
                Some(Tell::Cookie(new)) => cookie = new,
                Some(Tell::Newest(version)) => return Some(version),
                _ => {}
            },
            _ => {}
        }
    }
    None
}

fn lookup(address: &str) -> Option<SocketAddrV4> {
    address.to_socket_addrs().ok()?.find_map(|a| if let SocketAddr::V4(a) = a { Some(a) } else { None })
}

pub struct Door {
    hub: Arc<Hub>,
    stamp: u64,
    private: bool,
}

impl Door {
    pub fn new(stamp: u64, private: bool) -> Result<Door, String> {
        Self::at(PORT, stamp, private)
    }

    pub fn at(port: u16, stamp: u64, private: bool) -> Result<Door, String> {
        let place = (if private { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED }, port);
        let failed = |e: std::io::Error| match e.kind() {
            ErrorKind::AddrInUse => "Another copy of the game is already hosting on this computer".to_string(),
            _ => format!("Could not host: {e}"),
        };
        let start = Instant::now();
        let socket = loop {
            match UdpSocket::bind(place) {
                Err(e) if e.kind() == ErrorKind::AddrInUse && start.elapsed() < HURRY * 2 => std::thread::sleep(Duration::from_millis(10)),
                other => break other.map_err(failed)?,
            }
        };
        Ok(Door { hub: Hub::start(socket, State { hosted: true, ..State::default() }).map_err(failed)?, stamp, private })
    }

    #[cfg(test)]
    pub fn port(&self) -> u16 {
        self.hub.socket.local_addr().unwrap().port()
    }

    pub fn knock(&mut self, version: &'static str, name: &str) -> Option<(Line, String)> {
        let mut state = self.hub.state();
        if state.door.as_ref().is_none_or(|d| d.0 != version || d.1 != name) {
            state.door = Some((version, name.to_string()));
        }
        let (own, name) = state.arrivals.pop_front()?;
        drop(state);
        Some((Line::new(self.hub.clone(), own), name))
    }

    pub fn answer(&self, version: &str, name: &str, people: usize, places: usize) {
        let mut reply = card(version, name);
        reply.extend([people as u8, places as u8]);
        reply.extend(self.stamp.to_le_bytes());
        let mut state = self.hub.state();
        state.card = Some(reply);
        Self::change(&mut state, false, people as u8, places as u8);
    }

    #[cfg(test)]
    pub fn bar(&self, ip: Ipv4Addr) {
        self.hub.state().bar(ip);
    }

    pub fn hush(&self, people: usize) {
        let mut state = self.hub.state();
        state.card = None;
        if let Some(places) = state.shown.as_ref().map(|s| s.notice.places) {
            Self::change(&mut state, true, people as u8, places);
        }
    }

    pub fn finish(&self) {
        if let Some(shown) = &mut self.hub.state().shown {
            shown.notice.games = (shown.notice.games + 1) % 64;
            shown.asked = None;
        }
    }

    fn change(state: &mut State, started: bool, people: u8, places: u8) {
        if let Some(shown) = &mut state.shown {
            let new = Notice { started, people, places, ..shown.notice.clone() };
            if new != shown.notice {
                (shown.notice, shown.asked) = (new, None);
            }
        }
    }

    pub fn show(&self, server: &str, version: &str, name: &str, password: &str, listed: bool, people: usize, places: usize) {
        let near = if self.private { Some(Ipv4Addr::LOCALHOST) } else { own_ip() };
        let near = near.zip(self.hub.socket.local_addr().ok()).map(|(ip, own)| SocketAddrV4::new(ip, own.port()));
        let notice = Notice {
            key: meet::random(),
            games: 0,
            version: version.into(),
            name: meet::tidy(name, LONGEST_LOBBY),
            password: meet::tidy(password, LONGEST_PASSWORD),
            listed,
            started: false,
            people: people as u8,
            places: places as u8,
            near,
        };
        let key = notice.key;
        self.hub.state().shown = Some(Shown { notice, cookie: 0, asked: None, misses: 0, how: Online::Asking });
        let (hub, server) = (Arc::downgrade(&self.hub), server.to_string());
        std::thread::spawn(move || {
            loop {
                let found = find_server(&server);
                let Some(hub) = hub.upgrade() else { return };
                let mut state = hub.state();
                let Some(shown) = state.shown.as_mut().filter(|s| s.notice.key == key) else { return };
                if found.is_some() {
                    state.server = found;
                    return;
                }
                shown.how = Online::Silent;
                drop(state);
                drop(hub);
                std::thread::sleep(RETRY);
            }
        });
    }

    pub fn hide(&self) {
        let mut state = self.hub.state();
        if let Some(shown) = state.shown.take() {
            Post { socket: &self.hub.socket, server: state.server }.ask(&Ask::Close(shown.notice.key), shown.cookie);
        }
    }

    pub fn online(&self) -> Option<Online> {
        self.hub.state().shown.as_ref().map(|s| s.how)
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.hide();
        let mut state = self.hub.state();
        (state.door, state.card) = (None, None);
        state.greets.clear();
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub address: String,
    pub name: String,
    pub people: u8,
    pub places: u8,
    pub same: bool,
    pub started: bool,
    pub far: bool,
    pub locked: bool,
    stamp: u64,
    seen: Instant,
}

pub struct Search {
    socket: Option<UdpSocket>,
    asked: Option<Instant>,
    wrote: Option<Instant>,
    cookie: u64,
    address: String,
    sought: Option<Instant>,
    looking: Option<Receiver<Option<SocketAddrV4>>>,
    server: Option<SocketAddrV4>,
    pub silent: bool,
    misses: u32,
    pub found: Vec<Found>,
}

impl Found {
    pub fn open(&self) -> bool {
        self.same && !self.started && self.people < self.places
    }
}

impl Search {
    pub fn new(server: &str) -> Search {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok().filter(|s| s.set_nonblocking(true).is_ok());
        if let Some(s) = &socket {
            let _ = s.set_broadcast(true);
        }
        Search { socket, asked: None, wrote: None, cookie: 0, address: server.to_string(), sought: None, looking: None, server: None, silent: false, misses: 0, found: Vec::new() }
    }

    pub fn look(&mut self, version: &str) {
        self.look_at(version, PORT);
    }

    fn look_at(&mut self, version: &str, port: u16) {
        let Some(socket) = &self.socket else { return };
        if self.server.is_none() && self.looking.is_none() && !self.address.is_empty() && self.sought.is_none_or(|s| s.elapsed() > RETRY) {
            let (tell, answer) = channel();
            let address = self.address.clone();
            std::thread::spawn(move || tell.send(find_server(&address)));
            (self.looking, self.sought) = (Some(answer), Some(Instant::now()));
        }
        if let Some(found) = self.looking.as_ref().and_then(|l| l.try_recv().ok()) {
            (self.server, self.silent, self.looking) = (found, found.is_none(), None);
        }
        if self.asked.is_none_or(|a| a.elapsed() > BEAT) {
            self.asked = Some(Instant::now());
            let mut call = CALL.to_vec();
            call.resize(REPLY + 1, 0);
            let near = own_ip().map(|ip| Ipv4Addr::from(u32::from(ip) | 255));
            for to in [Some(Ipv4Addr::BROADCAST), near, Some(Ipv4Addr::LOCALHOST)].into_iter().flatten() {
                let _ = socket.send_to(&call, (to, port));
            }
        }
        let list = Ask::List(version.to_string());
        let post = Post { socket, server: self.server };
        if self.server.is_some() && self.wrote.is_none_or(|w| w.elapsed() > BEAT * 3) {
            self.wrote = Some(Instant::now());
            self.misses += 1;
            self.silent = self.misses > 2;
            post.ask(&list, self.cookie);
        }
        let mut data = [0; 2048];
        for _ in 0..32 {
            let (size, from) = match socket.recv_from(&mut data) {
                Ok((size, SocketAddr::V4(from))) => (size, from),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                _ => continue,
            };
            if self.server == Some(from) {
                match Tell::decode(&data[..size]) {
                    Some(Tell::Cookie(cookie)) if cookie != self.cookie => {
                        self.cookie = cookie;
                        post.ask(&list, cookie);
                    }
                    Some(Tell::List(_, lobbies)) => {
                        (self.misses, self.silent) = (0, false);
                        for l in lobbies.into_iter().filter(|l| !l.name.is_empty() && meet::decent(&l.name)) {
                            let new = Found { address: l.name.clone(), name: l.name, people: l.people, places: l.places, same: l.version == version, started: l.started, far: true, locked: l.locked, stamp: 0, seen: Instant::now() };
                            let room = self.found.len() < MOST_FAR + MOST_FOUND;
                            match self.found.iter_mut().find(|f| f.far && f.name == new.name) {
                                Some(old) => *old = new,
                                None if room => self.found.push(new),
                                None => {}
                            }
                        }
                    }
                    _ => {}
                }
            } else if size == REPLY && data[..7] == HELLO[..7] {
                let stamp = u64::from_le_bytes(data[CARD + 2..REPLY].try_into().unwrap());
                let own = card(version, "");
                let new = Found {
                    address: from.ip().to_string(),
                    name: name_on(&data[..CARD]),
                    people: data[CARD],
                    places: data[CARD + 1],
                    same: data[..8 + VERSION] == own[..8 + VERSION],
                    started: false,
                    far: false,
                    locked: false,
                    stamp,
                    seen: Instant::now(),
                };
                if let Some(old) = self.found.iter_mut().find(|f| !f.far && f.stamp == stamp) {
                    *old = Found { address: std::mem::take(&mut old.address), ..new };
                } else if self.found.iter().filter(|f| !f.far).count() < MOST_FOUND {
                    self.found.insert(0, new);
                }
            }
        }
        self.found.retain(|f| f.seen.elapsed() < if f.far { FORGET * 2 } else { FORGET });
        self.found.sort_by_key(|f| (!f.open(), f.far));
    }
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Call {
    pub to: String,
    pub password: String,
    pub server: String,
}

pub type Joined = Result<(Line, Table, u8), String>;

pub fn join(call: Call, version: &'static str, name: &str) -> Receiver<Joined> {
    let (tell, answer) = channel();
    let name = name.to_string();
    std::thread::spawn(move || {
        let _ = tell.send(enter(&call, version, &name));
    });
    answer
}

struct Visit {
    socket: UdpSocket,
    server: Option<SocketAddrV4>,
    cookie: u64,
    knock: Option<Ask>,
    to: Vec<SocketAddrV4>,
    pass: Option<u64>,
}

impl Visit {
    fn post(&self) -> Post<'_> {
        Post { socket: &self.socket, server: self.server }
    }

    fn hear(&self, data: &mut [u8]) -> Option<(usize, SocketAddrV4)> {
        match self.socket.recv_from(data) {
            Ok((size, SocketAddr::V4(from))) => Some((size, from)),
            _ => None,
        }
    }

    fn ask(&mut self, call: &Call, version: &str) -> Result<(), &'static str> {
        self.server = find_server(&call.server).filter(|_| !call.server.is_empty());
        if self.server.is_none() {
            return Err(UNREACHED);
        }
        let near = own_ip().zip(self.socket.local_addr().ok()).map(|(ip, own)| SocketAddrV4::new(ip, own.port()));
        let name = meet::tidy(&call.to, LONGEST_LOBBY);
        let knock = Ask::Knock { nonce: meet::random(), version: version.into(), name, password: meet::tidy(&call.password, LONGEST_PASSWORD), near };
        self.knock = Some(knock.clone());
        let (start, mut asked) = (Instant::now(), None::<Instant>);
        let mut data = [0; 2048];
        while start.elapsed() < PATIENCE / 2 {
            if asked.is_none_or(|a| a.elapsed() > AGAIN * 4) {
                asked = Some(Instant::now());
                self.post().ask(&knock, self.cookie);
            }
            let Some((size, from)) = self.hear(&mut data) else { continue };
            match Tell::decode(&data[..size]).filter(|_| self.server == Some(from)) {
                Some(Tell::Cookie(cookie)) if cookie != self.cookie => {
                    self.cookie = cookie;
                    self.post().ask(&knock, cookie);
                }
                Some(Tell::Meet { pass, to, near, .. }) => {
                    self.to = [Some(to), near].into_iter().flatten().collect();
                    self.pass = Some(pass);
                    return Ok(());
                }
                Some(Tell::Sorry(_, why)) => return Err(refusal(why)),
                _ => {}
            }
        }
        Err(UNREACHED)
    }

    fn greet(&mut self, version: &str, name: &str) -> Result<Peer, &'static str> {
        let own = meet::random();
        let mut hello = vec![KNOCK];
        hello.extend(own.to_le_bytes());
        hello.extend(card(version, name));
        hello.resize(KNOCK_SIZE, 0);
        let (start, mut asked, mut again) = (Instant::now(), None::<Instant>, Instant::now());
        let mut data = [0; 2048];
        while start.elapsed() < PATIENCE {
            if asked.is_none_or(|a| a.elapsed() > AGAIN) {
                asked = Some(Instant::now());
                let post = self.post();
                self.to.iter().for_each(|to| post.send(Path::Straight(*to), &hello));
                if let Some(pass) = self.pass.filter(|_| start.elapsed() > STRAIGHT) {
                    post.send(Path::Relay(pass), &hello);
                }
            }
            if let Some(knock) = self.knock.as_ref().filter(|_| again.elapsed() > BEAT) {
                again = Instant::now();
                self.post().ask(knock, self.cookie);
            }
            let Some((size, from)) = self.hear(&mut data) else { continue };
            let (path, inner) = match talk::unwrap(&data[..size]).filter(|_| self.server == Some(from)) {
                Some((pass, inner)) => (Path::Relay(pass), inner),
                None => (Path::Straight(from), &data[..size]),
            };
            if let Some(Tell::Cookie(cookie)) = Tell::decode(inner).filter(|_| self.server == Some(from)) {
                self.cookie = cookie;
            }
            if inner.len() != KNOCK_SIZE || inner[0] != WELCOME || inner[1..9] != own.to_le_bytes() {
                continue;
            }
            let their = u64::from_le_bytes(inner[9..17].try_into().unwrap());
            let wanted = card(version, "");
            if inner[17..17 + 8 + VERSION] != wanted[..8 + VERSION] || their == REFUSED {
                return Err(SAME_VERSION);
            }
            if their == BARRED {
                return Err(sorry(REMOVED));
            }
            return Ok(Peer::new(own, their, path));
        }
        Err(if self.pass.is_some() { "Your friend's game didn't answer. Try again" } else { "No game found at that address" })
    }
}

fn typed_address(text: &str) -> Option<SocketAddrV4> {
    text.parse().ok().or_else(|| text.parse::<Ipv4Addr>().ok().map(|ip| SocketAddrV4::new(ip, PORT)))
}

pub fn enter(call: &Call, version: &str, name: &str) -> Joined {
    let to = call.to.trim();
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|_| LOST)?;
    socket.set_read_timeout(Some(Duration::from_millis(20))).map_err(|_| LOST)?;
    let mut visit = Visit { socket, server: None, cookie: 0, knock: None, to: Vec::new(), pass: None };
    match typed_address(to) {
        Some(at) => visit.to.push(at),
        None => {
            if let Err(why) = visit.ask(call, version) {
                let site = !to.contains(' ') && (to.contains('.') || to.contains(':'));
                let full = if to.contains(':') { to.to_string() } else { format!("{to}:{PORT}") };
                visit.to.push(site.then_some(full).and_then(|f| lookup(&f)).ok_or(why)?);
                (visit.knock, visit.pass) = (None, None);
            }
        }
    }
    let peer = visit.greet(version, name)?;
    let own = peer.own;
    let hub = Hub::start(visit.socket, State { peers: vec![peer], server: visit.server, ..State::default() }).map_err(|_| LOST)?;
    let mut line = Line::new(hub, own);
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        line.beat();
        match line.next() {
            Ok(Some(Message::Table(table, seat))) if table.id(seat as usize).is_some_and(|id| id != HOST) => return Ok((line, table, seat)),
            Ok(Some(Message::Sorry(why))) => return Err(sorry(why).into()),
            Ok(Some(_)) => return Err(sorry(u8::MAX).into()),
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(()) => break,
        }
    }
    Err(LOST.into())
}

fn own_ip() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(("192.0.2.1", 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(_) => None,
    }
}

pub fn own_address() -> String {
    own_ip().map_or("this computer's address".into(), |ip| ip.to_string())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use meet::server::{Limits, Server};
    use std::sync::atomic::{AtomicBool, Ordering};

    pub fn call(to: &str) -> Call {
        Call { to: to.into(), ..Call::default() }
    }

    pub struct Middle {
        pub at: String,
        stop: Arc<AtomicBool>,
        pub wall: Arc<AtomicBool>,
    }

    impl Drop for Middle {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn middle() -> Middle {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        let (stop, wall) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let at = socket.local_addr().unwrap().to_string();
        let (end, behind) = (stop.clone(), wall.clone());
        std::thread::spawn(move || {
            let mut server = Server::new(Limits::default(), Instant::now());
            server.newest = "9.9.9".into();
            let (mut data, mut out) = ([0; 2048], Vec::new());
            while !end.load(Ordering::Relaxed) {
                let Ok((size, SocketAddr::V4(from))) = socket.recv_from(&mut data) else { continue };
                server.hear(Instant::now(), from, &data[..size], &mut out);
                for (to, message) in out.drain(..) {
                    let nowhere = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9);
                    let message = match Tell::decode(&message) {
                        Some(Tell::Meet { nonce, pass, .. }) if behind.load(Ordering::Relaxed) => Tell::Meet { nonce, pass, to: nowhere, near: None }.encode(),
                        Some(Tell::Guest { pass, .. }) if behind.load(Ordering::Relaxed) => Tell::Guest { pass, to: nowhere, near: None }.encode(),
                        _ => message,
                    };
                    let _ = socket.send_to(&message, to);
                }
            }
        });
        Middle { at, stop, wall }
    }

    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(8), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_game_on_the_network_is_found() {
        let door = Door::at(0, 77, true).unwrap();
        let port = door.port();
        let mut search = Search::new("");
        door.answer("1.0", "Sam", 2, 4);
        until("found", || {
            search.look_at("1.0", port);
            !search.found.is_empty()
        });
        assert_eq!(search.found.len(), 1);
        let f = &search.found[0];
        assert_eq!((f.name.as_str(), f.address.as_str(), f.people, f.places, f.same, f.far), ("Sam", "127.0.0.1", 2, 4, true, false));
        search.asked = None;
        until("another version", || {
            search.look_at("1.1", port);
            !search.found[0].same
        });
        door.hush(2);
        search.found[0].seen -= FORGET * 2;
        search.look_at("1.1", port);
        assert!(search.found.is_empty());
    }

    #[test]
    fn the_newest_version_is_told() {
        let middle = middle();
        assert_eq!(newest(&middle.at).recv_timeout(Duration::from_secs(8)).as_deref(), Ok("9.9.9"));
    }

    #[test]
    fn a_lobby_is_found_by_name() {
        let middle = middle();
        let door = Door::at(0, 1, true).unwrap();
        door.show(&middle.at, "1.0", "Friday night", "", true, 1, 2);
        until("up", || door.online() == Some(Online::Up));
        let mut search = Search::new(&middle.at);
        until("listed", || {
            search.look_at("1.0", 9);
            search.found.iter().any(|f| f.far && f.name == "Friday night" && !f.locked)
        });
        let other = Door::at(0, 2, true).unwrap();
        other.show(&middle.at, "1.0", "friday NIGHT", "", true, 1, 2);
        until("taken", || matches!(other.online(), Some(Online::Refused(why)) if why == refusal(talk::TAKEN)));
        door.answer("1.0", "Sam", 2, 2);
        search.found.clear();
        std::thread::sleep(Duration::from_millis(100));
        (0..40).for_each(|_| {
            search.look_at("1.0", 9);
            std::thread::sleep(Duration::from_millis(5));
        });
        assert!(search.found.is_empty());
        drop(door);
        other.show(&middle.at, "1.0", "Friday night", "", true, 1, 2);
        until("free again", || other.online() == Some(Online::Up));
        other.show("127.0.0.1:9", "1.0", "Friday night", "", true, 1, 2);
        until("silent", || other.online() == Some(Online::Silent));
    }

    #[test]
    fn other_versions_are_told_why() {
        let mut door = Door::at(0, 1, true).unwrap();
        let to = call(&format!("127.0.0.1:{}", door.port()));
        let guest = std::thread::spawn(move || enter(&to, "1.1", "Sam").err());
        while !guest.is_finished() {
            assert!(door.knock("1.0", "Host").is_none());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(guest.join().unwrap().unwrap().contains("same version"));
    }

    #[test]
    fn hosting_again_straight_away_works() {
        let door = Door::at(0, 1, true).unwrap();
        let port = door.port();
        door.hub.state().peers.push(Peer::new(1, 2, Path::Straight(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9))));
        let line = Line::new(door.hub.clone(), 1);
        line.send(&Message::Ping(1));
        drop((door, line));
        let door = Door::at(port, 2, true).unwrap();
        assert!(Door::at(port, 3, true).is_err());
        drop(door);
        assert!(Door::at(port, 4, true).is_ok());
    }

    #[test]
    fn strangers_are_forgotten() {
        let mut door = Door::at(0, 1, true).unwrap();
        door.knock("1.0", "Host");
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let to = ("127.0.0.1", door.port());
        for n in 0..200u64 {
            let mut hello = vec![KNOCK];
            hello.extend(n.to_le_bytes());
            hello.extend(card("1.0", "Sam"));
            hello.resize(KNOCK_SIZE, 0);
            socket.send_to(&hello, to).unwrap();
            socket.send_to(&hello[..(n as usize * 7) % hello.len()], to).unwrap();
            socket.send_to(&sealed(n, &[1; 30]), to).unwrap();
            std::thread::sleep(Duration::from_micros(200));
        }
        until("greeted", || door.hub.state().greets.len() == GREETS);
        assert!(door.knock("1.0", "Host").is_none() && door.hub.state().peers.is_empty());
    }

    #[test]
    fn names_fit_on_the_card() {
        for name in ["", "Sam", "\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}"] {
            let card = card("0.7.0-pre-alpha", name);
            assert_eq!((card.len(), name_on(&card).as_str()), (CARD, name));
        }
    }
}
