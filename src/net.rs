use crate::stream::Stream;
use crate::table::{HOST, LONGEST_NAME, Table, tidy};
use crate::wire::{Message, decode, encode};
use meet::seal::{self, Desk, Key, Public, Seal};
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
const SERVER_KEY: &str = "214eed58180efa2b3464eb4c3e5e44ce3417ed0c198ba47a7869ff071b945f23";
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
const MOST_FAR: usize = 48;
const GREETS: usize = 32;
const HOLES: usize = 16;
const AGAIN: Duration = Duration::from_millis(150);
const STRAIGHT: Duration = Duration::from_millis(2500);
const SHARED: usize = 8;
const LINGER: Duration = Duration::from_secs(2);
const HURRY: Duration = Duration::from_millis(400);
const RETRY: Duration = Duration::from_secs(5);
const KEEP: Duration = Duration::from_secs(10);
const MISSES: u32 = 4;
const BURST: f32 = 20.0;
const CALM: f32 = 5.0;

const KNOCK: u8 = 0xD1;
const WELCOME: u8 = 0xD2;
const HAIL: u8 = 0xD3;
const HEED: u8 = 0xD4;
const DATA: u8 = 0xD5;
const REFUSED: u64 = 0;
const BARRED: u64 = 1;
const MOST_BARRED: usize = 64;
const BOOTED: Duration = Duration::from_secs(600);
const HAILS: usize = 100;
const HAILS_EACH: usize = 20;
const PINGS: usize = 16;
const HOLE: [u8; 9] = [0xD0; 9];

pub const FULL: u8 = 0;
pub const STARTED: u8 = 1;
pub const REMOVED: u8 = 2;
pub const DIFFERS: u8 = 3;
pub const SLOW: u8 = 4;

pub const SAME_VERSION: &str = "You have different versions of the game. You both need the newest one";
pub const TOO_OLD: &str = "Download the latest release to play online";
pub const BEHIND: &str = "Your game is older than the host's. Update it to join";
pub const AHEAD_OF: &str = "The host's game is older than yours. They need to update";
const LOST: &str = "The connection was lost";
const UNREACHED: &str = "The online service can't be reached. Playing on your own network still works";

pub fn sorry(why: u8) -> &'static str {
    match why {
        FULL => "That battle is full",
        STARTED => "That battle has already started",
        REMOVED => "You were booted by the host. You can come back after 10 minutes",
        DIFFERS => "Your game stopped matching the others, so your battle has ended",
        SLOW => "Your game stopped answering, so the others carried on without you",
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
    seal: Seal,
    stream: Stream,
    partial: Vec<u8>,
    inbox: VecDeque<Message>,
    begun: Instant,
    left: Option<(Instant, u32)>,
    dead: bool,
}

impl Peer {
    fn new(own: u64, their: u64, path: Path, seal: Seal) -> Peer {
        let now = Instant::now();
        Peer { own, their, path, seal, stream: Stream::new(now), partial: Vec::new(), inbox: VecDeque::new(), begun: now, left: None, dead: false }
    }

    fn flush(&mut self, now: Instant, post: &Post) {
        let (their, path, seal) = (self.their, self.path, &mut self.seal);
        self.stream.packets(now, &mut |data| post.send(path, &sealed(their, seal, data)));
    }

    fn part(&mut self, post: &Post) {
        let (their, path, seal) = (self.their, self.path, &mut self.seal);
        self.stream.farewell(&mut |data| post.send(path, &sealed(their, seal, data)));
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

fn headed(kind: u8, token: u64, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(9 + body.len());
    out.push(kind);
    out.extend(token.to_le_bytes());
    out.extend(body);
    out
}

fn sealed(token: u64, seal: &mut Seal, data: &[u8]) -> Vec<u8> {
    headed(DATA, token, &seal.close(data))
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

    fn ask(&self, ask: &Ask, desk: &mut Desk) {
        if let Some(server) = self.server {
            let _ = self.socket.send_to(&desk.ask(ask), server);
        }
    }
}

struct Greet {
    own: u64,
    their: u64,
    name: String,
    since: Instant,
    seal: Seal,
    reply: Vec<u8>,
    home: Option<Ipv4Addr>,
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
    desk: Option<Desk>,
    asked: Option<Instant>,
    misses: u32,
    how: Online,
}

impl Shown {
    fn ask(&mut self, post: &Post) {
        if let Some(desk) = &mut self.desk {
            post.ask(&Ask::Open(self.notice.clone()), desk);
        }
    }
}

#[derive(Default)]
struct State {
    key: Option<Key>,
    hails: Option<(Instant, Vec<Ipv4Addr>)>,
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
    barred: VecDeque<(Ipv4Addr, Instant)>,
    passes: VecDeque<(u64, Ipv4Addr)>,
}

#[cfg(windows)]
mod wait {
    use std::{net::UdpSocket, os::windows::io::AsRawSocket};

    #[repr(C)]
    struct Watch {
        socket: usize,
        wanted: i16,
        found: i16,
    }

    #[link(name = "ws2_32")]
    unsafe extern "system" {
        fn WSAPoll(list: *mut Watch, count: u32, wait: i32) -> i32;
    }

    pub fn arrival(socket: &UdpSocket, wait: i32) {
        let mut watch = Watch { socket: socket.as_raw_socket() as usize, wanted: 0x100, found: 0 };
        unsafe { WSAPoll(&mut watch, 1, wait) };
    }
}

#[cfg(unix)]
mod wait {
    use std::{ffi::c_ulong, net::UdpSocket, os::fd::AsRawFd};

    #[repr(C)]
    struct Watch {
        socket: i32,
        wanted: i16,
        found: i16,
    }

    unsafe extern "C" {
        fn poll(list: *mut Watch, count: c_ulong, wait: i32) -> i32;
    }

    pub fn arrival(socket: &UdpSocket, wait: i32) {
        let mut watch = Watch { socket: socket.as_raw_fd(), wanted: 1, found: 0 };
        unsafe { poll(&mut watch, 1, wait) };
    }
}

fn listen(socket: &UdpSocket, data: &mut [u8], wait: Duration) -> std::io::Result<(usize, SocketAddr)> {
    match socket.recv_from(data) {
        Err(e) if e.kind() == ErrorKind::WouldBlock => {
            wait::arrival(socket, wait.as_millis() as i32);
            socket.recv_from(data)
        }
        done => done,
    }
}

struct Hub {
    socket: UdpSocket,
    state: Mutex<State>,
}

impl Hub {
    fn start(socket: UdpSocket, state: State) -> std::io::Result<Arc<Hub>> {
        socket.set_nonblocking(true)?;
        let hub = Arc::new(Hub { socket, state: Mutex::new(state) });
        let own = hub.clone();
        crate::log::side("network", move || own.run());
        Ok(hub)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn run(self: Arc<Hub>) {
        let mut data = vec![0; 1 << 16];
        let mut ticked = Instant::now();
        loop {
            match listen(&self.socket, &mut data, Duration::from_millis(5)) {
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

    fn crowded(&self, own: u64) -> bool {
        let home = |p: &Peer| self.whose(p.path).filter(|ip| !ip.is_loopback());
        let Some(ip) = self.peers.iter().find(|p| p.own == own).and_then(home) else { return false };
        self.peers.iter().filter(|p| p.left.is_none() && home(p) == Some(ip)).count() > SHARED
    }

    fn bar(&mut self, ip: Ipv4Addr) {
        self.barred.retain(|b| b.0 != ip);
        self.barred.push_back((ip, Instant::now() + BOOTED));
        if self.barred.len() > MOST_BARRED {
            self.barred.pop_front();
        }
    }

    fn kept_out(&self, ip: Ipv4Addr) -> bool {
        self.barred.iter().any(|b| b.0 == ip && Instant::now() < b.1)
    }

    fn hear(&mut self, socket: &UdpSocket, from: SocketAddrV4, data: &[u8]) {
        let post = Post { socket, server: self.server };
        if self.server == Some(from) {
            if let Some((pass, inner)) = talk::unwrap(data) {
                return self.meet(&post, Path::Relay(pass), inner);
            }
            if let Some(tell) = self.shown.as_mut().and_then(|s| s.desk.as_mut()).and_then(|d| d.hear(data)) {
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
                    if self.arrivals.len() >= GREETS {
                        return;
                    }
                    let Some((data, _)) = self.greets[n].seal.open(body) else { return };
                    let greet = self.greets.remove(n);
                    let mut peer = Peer::new(greet.own, greet.their, path, greet.seal);
                    peer.hear(now, &data);
                    self.peers.push(peer);
                    self.arrivals.push_back((greet.own, greet.name));
                } else if let Some(peer) = self.peers.iter_mut().find(|p| p.own == token)
                    && let Some((data, latest)) = peer.seal.open(body)
                {
                    if latest {
                        peer.path = path;
                    }
                    peer.hear(now, &data);
                }
            }
            KNOCK if data.len() == KNOCK_SIZE => {
                let (Some((version, _)), Some(key)) = (&self.door, &self.key) else { return };
                let mut own = card(version, "");
                let same = body[..8 + VERSION] == own[..8 + VERSION];
                if same {
                    own[8 + VERSION..][..32].copy_from_slice(&key.public);
                }
                let mut reply = headed(WELCOME, token, &(same as u64).to_le_bytes());
                reply.extend(own);
                post.send(path, &reply);
            }
            HAIL => {
                if let Some(greet) = self.greets.iter().find(|g| g.their == token) {
                    return post.send(path, &greet.reply);
                }
                let (Some((version, _)), Some(key)) = (&self.door, &self.key) else { return };
                if self.peers.iter().any(|p| p.their == token) {
                    return;
                }
                let Some(ip) = self.whose(path) else { return };
                let home = Some(ip).filter(|ip| !ip.is_loopback());
                let hails = self.hails.get_or_insert((now, Vec::new()));
                if now - hails.0 > BEAT {
                    *hails = (now, Vec::new());
                }
                if hails.1.len() >= HAILS || home.is_some() && hails.1.iter().filter(|h| **h == ip).count() >= HAILS_EACH {
                    return;
                }
                hails.1.push(ip);
                let Some((listening, said)) = seal::listen(key, body).filter(|(_, said)| said.len() == CARD) else { return };
                let own = match () {
                    _ if said[..8 + VERSION] != card(version, "")[..8 + VERSION] => REFUSED,
                    _ if self.kept_out(ip) => BARRED,
                    _ => meet::random(),
                };
                let Some((seal, reply)) = listening.answer(&own.to_le_bytes()) else { return };
                let reply = headed(HEED, token, &reply);
                post.send(path, &reply);
                if own > BARRED {
                    let same = |g: &Greet| home.is_some() && g.home == home;
                    if self.greets.iter().filter(|g| same(g)).count() >= SHARED {
                        self.greets.remove(self.greets.iter().position(same).unwrap_or(0));
                    } else if self.greets.len() >= GREETS {
                        self.greets.remove(0);
                    }
                    self.greets.push(Greet { own, their: token, name: name_on(&said), since: now, seal, reply, home });
                }
            }
            _ => {}
        }
    }

    fn told(&mut self, post: &Post, tell: Tell) {
        let now = Instant::now();
        match tell {
            Tell::Cookie(_) => {
                if let Some(shown) = &mut self.shown {
                    shown.asked = Some(now);
                    shown.ask(post);
                }
            }
            Tell::Outdated => {
                if let Some(shown) = &mut self.shown {
                    shown.how = Online::Refused(TOO_OLD);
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
                shown.ask(&post);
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
    spare: (f32, Instant),
}

impl Line {
    fn new(hub: Arc<Hub>, own: u64) -> Line {
        let begun = hub.state().peers.iter().find(|p| p.own == own).map_or(Instant::now(), |p| p.begun);
        Line { hub, own, begun, heard: Instant::now(), beat: None, trips: VecDeque::new(), spare: (BURST, begun) }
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
        for _ in 0..PINGS {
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
        Ok(None)
    }

    pub fn welcome(&mut self) -> bool {
        let left = (self.spare.0 + self.spare.1.elapsed().as_secs_f32() * CALM).min(BURST);
        let fine = left >= 1.0;
        self.spare = (left - fine as u32 as f32, Instant::now());
        fine
    }

    #[cfg(test)]
    pub fn forgive(&mut self) {
        self.spare.0 = BURST;
    }

    pub fn ping(&self) -> Option<u16> {
        self.trips.iter().min().map(|t| (*t).min(u16::MAX as u32) as u16)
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

    pub fn crowded(&self) -> bool {
        self.hub.state().crowded(self.own)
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

fn find_server(service: &str) -> Option<(SocketAddrV4, Public)> {
    let mut words = service.split_whitespace();
    let address = words.next()?;
    let key = seal::unhex(words.next().or((address == SERVER).then_some(SERVER_KEY))?)?;
    let full = if address.contains(':') { address.to_string() } else { format!("{address}:{}", meet::PORT) };
    lookup(&full).map(|at| (at, key))
}

pub fn newest(server: &str) -> Receiver<Option<String>> {
    let (tell, answer) = channel();
    let address = server.to_string();
    crate::log::side("version check", move || ask_newest(&address).map(|version| tell.send(version)));
    answer
}

fn ask_newest(address: &str) -> Option<Option<String>> {
    let (server, key) = find_server(address)?;
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.set_nonblocking(true).ok()?;
    let (mut desk, mut data) = (Desk::new(key), [0; 256]);
    for _ in 0..5 {
        socket.send_to(&desk.ask(&Ask::Newest), server).ok()?;
        match listen(&socket, &mut data, Duration::from_secs(2)) {
            Ok((size, from)) if from == SocketAddr::V4(server) => match desk.hear(&data[..size]) {
                Some(Tell::Newest(version)) => return Some(Some(version)),
                Some(Tell::Outdated) => return Some(None),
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
        Ok(Door { hub: Hub::start(socket, State { hosted: true, key: Some(Key::fresh()), ..State::default() }).map_err(failed)?, stamp, private })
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

    pub fn show(&self, server: &str, version: &str, name: &str, password: &str, people: usize, places: usize) {
        let near = if self.private { Some(Ipv4Addr::LOCALHOST) } else { own_ip() };
        let near = near.zip(self.hub.socket.local_addr().ok()).map(|(ip, own)| SocketAddrV4::new(ip, own.port()));
        let door = self.hub.state().key.as_ref().map(|k| k.public).unwrap_or_default();
        let notice = Notice {
            key: meet::random(),
            door,
            games: 0,
            version: version.into(),
            name: meet::tidy(name, LONGEST_LOBBY),
            password: meet::tidy(password, LONGEST_PASSWORD),
            started: false,
            people: people as u8,
            places: places as u8,
            near,
        };
        let key = notice.key;
        self.hub.state().shown = Some(Shown { notice, desk: None, asked: None, misses: 0, how: Online::Asking });
        let (hub, server) = (Arc::downgrade(&self.hub), server.to_string());
        crate::log::side("listing", move || {
            loop {
                let found = find_server(&server);
                let Some(hub) = hub.upgrade() else { return };
                let mut state = hub.state();
                let Some(shown) = state.shown.as_mut().filter(|s| s.notice.key == key) else { return };
                if let Some((at, key)) = found {
                    shown.desk = Some(Desk::new(key));
                    state.server = Some(at);
                    return;
                }
                shown.how = Online::Silent;
                drop(state);
                drop(hub);
                std::thread::sleep(RETRY);
            }
        });
    }

    fn hide(&self) {
        let mut state = self.hub.state();
        if let Some(Shown { notice, desk: Some(mut desk), .. }) = state.shown.take() {
            let post = Post { socket: &self.hub.socket, server: state.server };
            (0..3).for_each(|_| post.ask(&Ask::Close(notice.key), &mut desk));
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
    address: String,
    sought: Option<Instant>,
    looking: Option<Receiver<Option<(SocketAddrV4, Public)>>>,
    server: Option<(SocketAddrV4, Desk)>,
    pub silent: bool,
    pub outdated: bool,
    misses: u32,
    pub found: Vec<Found>,
}

impl Found {
    #[cfg(test)]
    pub fn online(name: &str, locked: bool) -> Found {
        Found { address: name.into(), name: name.into(), people: 1, places: 16, same: true, started: false, far: true, locked, stamp: 0, seen: Instant::now() }
    }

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
        Search { socket, asked: None, wrote: None, address: server.to_string(), sought: None, looking: None, server: None, silent: false, outdated: false, misses: 0, found: Vec::new() }
    }

    pub fn look(&mut self, version: &str) {
        self.look_at(version, PORT);
    }

    fn look_at(&mut self, version: &str, port: u16) {
        let Some(socket) = &self.socket else { return };
        if self.server.is_none() && self.looking.is_none() && !self.address.is_empty() && self.sought.is_none_or(|s| s.elapsed() > RETRY) {
            let (tell, answer) = channel();
            let address = self.address.clone();
            crate::log::side("find server", move || tell.send(find_server(&address)));
            (self.looking, self.sought) = (Some(answer), Some(Instant::now()));
        }
        if let Some(found) = self.looking.as_ref().and_then(|l| l.try_recv().ok()) {
            self.server = found.map(|(at, key)| (at, Desk::new(key)));
            (self.silent, self.looking) = (found.is_none(), None);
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
        if let Some((at, desk)) = self.server.as_mut().filter(|_| self.wrote.is_none_or(|w| w.elapsed() > BEAT * 3)) {
            self.wrote = Some(Instant::now());
            self.misses += 1;
            self.silent = self.misses > 2;
            Post { socket, server: Some(*at) }.ask(&list, desk);
        }
        let mut data = [0; 2048];
        for _ in 0..32 {
            let (size, from) = match socket.recv_from(&mut data) {
                Ok((size, SocketAddr::V4(from))) => (size, from),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                _ => continue,
            };
            if let Some((_, desk)) = self.server.as_mut().filter(|s| s.0 == from) {
                match desk.hear(&data[..size]) {
                    Some(Tell::Cookie(_)) => Post { socket, server: Some(from) }.ask(&list, desk),
                    Some(Tell::Outdated) => (self.misses, self.silent, self.outdated) = (0, false, true),
                    Some(Tell::List(_, lobbies)) => {
                        (self.misses, self.silent, self.outdated) = (0, false, false);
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
    pub far: bool,
    pub password: String,
    pub server: String,
}

pub type Joined = Result<(Line, Table, u8), String>;

pub fn join(call: Call, version: &'static str, name: &str) -> Receiver<Joined> {
    let (tell, answer) = channel();
    let name = name.to_string();
    crate::log::side("join", move || {
        let _ = tell.send(enter(&call, version, &name));
    });
    answer
}

struct Visit {
    socket: UdpSocket,
    server: Option<SocketAddrV4>,
    desk: Option<Desk>,
    knock: Option<Ask>,
    to: Vec<SocketAddrV4>,
    pass: Option<u64>,
    door: Option<Public>,
}

impl Visit {
    fn post(&self) -> Post<'_> {
        Post { socket: &self.socket, server: self.server }
    }

    fn hear(&self, data: &mut [u8]) -> Option<(usize, SocketAddrV4)> {
        match listen(&self.socket, data, Duration::from_millis(20)) {
            Ok((size, SocketAddr::V4(from))) => Some((size, from)),
            _ => None,
        }
    }

    fn wonder(&mut self) {
        if let (Some(knock), Some(desk)) = (&self.knock, &mut self.desk) {
            Post { socket: &self.socket, server: self.server }.ask(knock, desk);
        }
    }

    fn told(&mut self, from: SocketAddrV4, data: &[u8]) -> Option<Tell> {
        self.desk.as_mut().filter(|_| self.server == Some(from))?.hear(data)
    }

    fn ask(&mut self, call: &Call, version: &str) -> Result<(), &'static str> {
        let (server, key) = find_server(&call.server).ok_or(UNREACHED)?;
        (self.server, self.desk) = (Some(server), Some(Desk::new(key)));
        let near = own_ip().zip(self.socket.local_addr().ok()).map(|(ip, own)| SocketAddrV4::new(ip, own.port()));
        let name = meet::tidy(&call.to, LONGEST_LOBBY);
        self.knock = Some(Ask::Knock { nonce: meet::random(), version: version.into(), name, password: meet::tidy(&call.password, LONGEST_PASSWORD), near });
        let (start, mut asked) = (Instant::now(), None::<Instant>);
        let mut data = [0; 2048];
        while start.elapsed() < PATIENCE / 2 {
            if asked.is_none_or(|a| a.elapsed() > AGAIN * 4) {
                asked = Some(Instant::now());
                self.wonder();
            }
            let Some((size, from)) = self.hear(&mut data) else { continue };
            match self.told(from, &data[..size]) {
                Some(Tell::Cookie(_)) => self.wonder(),
                Some(Tell::Outdated) => return Err(TOO_OLD),
                Some(Tell::Meet { pass, to, near, door, .. }) => {
                    self.to = [Some(to), near].into_iter().flatten().collect();
                    (self.pass, self.door) = (Some(pass), Some(door));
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
        let hail = |door: &Public| seal::call(door, &card(version, name)).map(|(calling, hello)| (calling, headed(HAIL, own, &hello)));
        let mut calling = self.door.as_ref().and_then(hail);
        let mut knock = headed(KNOCK, own, &card(version, ""));
        knock.resize(KNOCK_SIZE, 0);
        let (start, mut asked, mut again) = (Instant::now(), None::<Instant>, Instant::now());
        let mut data = [0; 2048];
        while start.elapsed() < PATIENCE {
            if asked.is_none_or(|a| a.elapsed() > AGAIN) {
                asked = Some(Instant::now());
                let hello = calling.as_ref().map_or(&knock, |c| &c.1);
                let post = self.post();
                self.to.iter().for_each(|to| post.send(Path::Straight(*to), hello));
                if let Some(pass) = self.pass.filter(|_| start.elapsed() > STRAIGHT) {
                    post.send(Path::Relay(pass), hello);
                }
            }
            if again.elapsed() > BEAT {
                again = Instant::now();
                self.wonder();
            }
            let Some((size, from)) = self.hear(&mut data) else { continue };
            let (path, inner) = match talk::unwrap(&data[..size]).filter(|_| self.server == Some(from)) {
                Some((pass, inner)) => (Path::Relay(pass), inner),
                None => (Path::Straight(from), &data[..size]),
            };
            self.told(from, inner);
            if inner.len() < 9 || inner[1..9] != own.to_le_bytes() {
                continue;
            }
            if calling.is_none() && inner.len() == KNOCK_SIZE && inner[0] == WELCOME {
                let theirs = &inner[17..];
                if theirs[..8 + VERSION] != card(version, "")[..8 + VERSION] {
                    return Err(differs(&theirs[8..8 + VERSION], version));
                }
                calling = theirs[8 + VERSION..].first_chunk::<32>().and_then(hail);
                (asked, self.to) = (None, vec![from]);
            } else if inner[0] == HEED
                && let Some(answer) = calling.as_mut().and_then(|c| c.0.hear(&inner[9..]))
            {
                let their = answer.try_into().map(u64::from_le_bytes).map_err(|_| LOST)?;
                match their {
                    REFUSED => return Err(SAME_VERSION),
                    BARRED => return Err(sorry(REMOVED)),
                    _ => {}
                }
                let seal = calling.and_then(|c| c.0.seal()).ok_or(LOST)?;
                return Ok(Peer::new(own, their, path, seal));
            }
        }
        Err(if self.pass.is_some() { "Your friend's game didn't answer. Try again" } else { "No game found at that address" })
    }
}

fn differs(theirs: &[u8], own: &str) -> &'static str {
    let theirs = String::from_utf8_lossy(theirs);
    let theirs = theirs.trim_end_matches('\0');
    match (meet::newer(theirs, own), meet::newer(own, theirs)) {
        (true, _) => BEHIND,
        (_, true) => AHEAD_OF,
        _ => SAME_VERSION,
    }
}

pub fn outdated(why: &str) -> bool {
    [SAME_VERSION, TOO_OLD, BEHIND].contains(&why)
}

fn typed_address(text: &str) -> Option<SocketAddrV4> {
    text.parse().ok().or_else(|| text.parse::<Ipv4Addr>().ok().map(|ip| SocketAddrV4::new(ip, PORT)))
}

pub fn enter(call: &Call, version: &str, name: &str) -> Joined {
    let to = call.to.trim();
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|_| LOST)?;
    socket.set_nonblocking(true).map_err(|_| LOST)?;
    let mut visit = Visit { socket, server: None, desk: None, knock: None, to: Vec::new(), pass: None, door: None };
    match typed_address(to).filter(|_| !call.far) {
        Some(at) => visit.to.push(at),
        None => {
            if let Err(why) = visit.ask(call, version) {
                let site = !call.far && !to.contains(' ') && (to.contains('.') || to.contains(':'));
                let full = if to.contains(':') { to.to_string() } else { format!("{to}:{PORT}") };
                visit.to.push(site.then_some(full).and_then(|f| lookup(&f)).ok_or(why)?);
                (visit.knock, visit.pass, visit.door) = (None, None, None);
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
            Ok(Some(_)) => {}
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
        socket.set_nonblocking(true).unwrap();
        let (stop, wall) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let key = Key::fresh();
        let at = format!("{} {}", socket.local_addr().unwrap(), seal::hex(&key.public));
        let (end, behind) = (stop.clone(), wall.clone());
        std::thread::spawn(move || {
            let mut server = Server::new(Limits::default(), key, Instant::now());
            server.newest = "1.0".into();
            let (mut data, mut out) = ([0; 2048], Vec::new());
            while !end.load(Ordering::Relaxed) {
                let Ok((size, SocketAddr::V4(from))) = listen(&socket, &mut data, Duration::from_millis(20)) else { continue };
                server.limits.direct = !behind.load(Ordering::Relaxed);
                server.hear(Instant::now(), from, &data[..size], &mut out);
                for (to, message) in out.drain(..) {
                    let _ = socket.send_to(&message, to);
                }
            }
        });
        Middle { at, stop, wall }
    }

    fn seals() -> (Seal, Seal) {
        let key = Key::fresh();
        let (mut calling, hello) = seal::call(&key.public, b"").unwrap();
        let (seal, reply) = seal::listen(&key, &hello).unwrap().0.answer(b"").unwrap();
        calling.hear(&reply).unwrap();
        (calling.seal().unwrap(), seal)
    }

    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(8), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_lobby_named_like_an_address_is_not_an_address() {
        let door = Door::at(0, 1, true).unwrap();
        let to = format!("127.0.0.1:{}", door.port());
        assert_eq!(enter(&Call { to, far: true, ..Call::default() }, "1.0", "Sam").err().as_deref(), Some(UNREACHED));
    }

    #[test]
    fn being_booted_wears_off() {
        let mut state = State::default();
        let [eve, sam] = [7, 8].map(|n| Ipv4Addr::new(203, 0, 113, n));
        state.bar(eve);
        assert!(state.kept_out(eve) && !state.kept_out(sam));
        assert!(state.barred[0].1 > Instant::now() + Duration::from_secs(590));
        state.barred[0].1 = Instant::now();
        assert!(!state.kept_out(eve));
        state.bar(eve);
        assert!(state.kept_out(eve) && state.barred.len() == 1);
        (0..MOST_BARRED as u8).for_each(|n| state.bar(Ipv4Addr::new(198, 51, 100, n)));
        assert!(!state.kept_out(eve) && state.barred.len() == MOST_BARRED);
    }

    #[test]
    fn one_address_can_not_fill_a_lobby() {
        let mut state = State::default();
        let mut come = |ip: [u8; 4], own: u64| {
            let path = Path::Straight(SocketAddrV4::new(ip.into(), own as u16));
            state.peers.push(Peer::new(own, own, path, seals().0));
            state.crowded(own)
        };
        assert!((1..=SHARED as u64).all(|n| !come([203, 0, 113, 7], n)));
        assert!(come([203, 0, 113, 7], 50) && !come([203, 0, 113, 8], 51));
        assert!((100..130).all(|n| !come([127, 0, 0, 1], n)));
        state.peers.iter_mut().find(|p| p.own == 1).unwrap().left = Some((Instant::now(), 0));
        assert!(!state.crowded(50));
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
        assert_eq!(newest(&middle.at).recv_timeout(Duration::from_secs(8)), Ok(Some("1.0".into())));
    }

    #[test]
    fn a_lobby_is_found_by_name() {
        let middle = middle();
        let door = Door::at(0, 1, true).unwrap();
        door.show(&middle.at, "1.0", "Friday night", "", 1, 2);
        until("up", || door.online() == Some(Online::Up));
        let mut search = Search::new(&middle.at);
        until("listed", || {
            search.look_at("1.0", 9);
            search.found.iter().any(|f| f.far && f.name == "Friday night" && !f.locked)
        });
        let other = Door::at(0, 2, true).unwrap();
        other.show(&middle.at, "1.0", "friday NIGHT", "", 1, 2);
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
        other.show(&middle.at, "1.0", "Friday night", "", 1, 2);
        until("free again", || other.online() == Some(Online::Up));
        other.show("127.0.0.1:9", "1.0", "Friday night", "", 1, 2);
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
        assert_eq!(guest.join().unwrap().as_deref(), Some(AHEAD_OF));
        assert_eq!([("1.2", "1.1"), ("1.1+a", "1.1+b"), ("junk", "1.1")].map(|(theirs, own)| differs(theirs.as_bytes(), own)), [BEHIND, SAME_VERSION, SAME_VERSION]);
    }

    #[test]
    fn hosting_again_straight_away_works() {
        let door = Door::at(0, 1, true).unwrap();
        let port = door.port();
        door.hub.state().peers.push(Peer::new(1, 2, Path::Straight(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9)), seals().0));
        let line = Line::new(door.hub.clone(), 1);
        line.send(&Message::Ping(1));
        drop((door, line));
        let door = Door::at(port, 2, true).unwrap();
        assert!(Door::at(port, 3, true).is_err());
        drop(door);
        assert!(Door::at(port, 4, true).is_ok());
    }

    #[test]
    fn a_flood_of_pings_can_not_hold_up_the_game() {
        let door = Door::at(0, 1, true).unwrap();
        let mut peer = Peer::new(1, 2, Path::Straight(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9)), seals().0);
        peer.inbox.extend((0..5000).map(Message::Ping));
        door.hub.state().peers.push(peer);
        let mut line = Line::new(door.hub.clone(), 1);
        assert!(line.next().unwrap().is_none());
        assert!(door.hub.state().peers[0].inbox.len() > 4000);
    }

    #[test]
    fn one_stranger_can_not_push_the_others_out_of_the_queue() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let post = Post { socket: &socket, server: None };
        let key = Key::fresh();
        let public = key.public;
        let mut state = State { key: Some(key), door: Some(("1.0", "Host".into())), ..State::default() };
        let mut hail = |ip: u8, n: u64| {
            let hello = headed(HAIL, n, &seal::call(&public, &card("1.0", "Sam")).unwrap().1);
            state.meet(&post, Path::Straight(SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, ip), 9)), &hello);
            state.greets.iter().filter(|g| g.their == 1).count()
        };
        assert_eq!(hail(1, 1), 1);
        assert!((100..180).all(|n| hail(2, n) == 1));
        assert!((0..5).all(|n| hail(3 + n, 200 + n as u64) == 1));
        assert_eq!(state.greets.len(), 1 + SHARED + 5);
        let unknown = headed(HAIL, 999, &seal::call(&public, &card("1.0", "Sam")).unwrap().1);
        state.meet(&post, Path::Relay(5), &unknown);
        assert!(state.greets.iter().all(|g| g.their != 999), "a way in that the online service never told us about");
    }

    #[test]
    fn strangers_are_forgotten() {
        let mut door = Door::at(0, 1, true).unwrap();
        door.knock("1.0", "Host");
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let to = ("127.0.0.1", door.port());
        let key = door.hub.state().key.as_ref().unwrap().public;
        for n in 0..200u64 {
            if n % 50 == 0 {
                door.hub.state().hails = None;
            }
            let hello = headed(HAIL, n, &seal::call(&key, &card("1.0", "Sam")).unwrap().1);
            socket.send_to(&hello, to).unwrap();
            socket.send_to(&hello[..(n as usize * 7) % hello.len()], to).unwrap();
            socket.send_to(&sealed(n, &mut seals().0, &[1; 30]), to).unwrap();
            std::thread::sleep(Duration::from_micros(200));
        }
        until("greeted", || door.hub.state().greets.len() == GREETS);
        assert!(door.knock("1.0", "Host").is_none() && door.hub.state().peers.is_empty());
    }

    #[test]
    fn a_battle_can_not_be_taken_over_from_outside() {
        let (mut guest, host) = seals();
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let [home, away] = [5, 6].map(|n| Path::Straight(SocketAddrV4::new(Ipv4Addr::LOCALHOST, n)));
        let post = Post { socket: &socket, server: None };
        let mut state = State { peers: vec![Peer::new(1, 2, home, host)], ..State::default() };
        let first = sealed(1, &mut guest, b"");
        let second = sealed(1, &mut guest, b"");
        state.meet(&post, away, &sealed(1, &mut seals().0, b""));
        assert_eq!(state.peers[0].path, home);
        state.meet(&post, home, &second);
        state.meet(&post, away, &second);
        state.meet(&post, away, &first);
        assert_eq!(state.peers[0].path, home);
        state.meet(&post, away, &sealed(1, &mut guest, b""));
        assert_eq!(state.peers[0].path, away);
    }

    #[test]
    fn a_game_too_old_for_the_service_is_told() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let at = format!("{} {}", socket.local_addr().unwrap(), seal::hex(&Key::fresh().public));
        std::thread::spawn(move || {
            let mut data = [0; 2048];
            while let Ok((_, from)) = socket.recv_from(&mut data) {
                let _ = socket.send_to(talk::OUTDATED, from);
            }
        });
        assert_eq!(newest(&at).recv_timeout(Duration::from_secs(8)), Ok(None));
        assert_eq!(enter(&Call { to: "Friday".into(), server: at.clone(), ..Call::default() }, "1.0", "Sam").err().as_deref(), Some(TOO_OLD));
        let door = Door::at(0, 1, true).unwrap();
        door.show(&at, "1.0", "Friday", "", 1, 2);
        until("told", || door.online() == Some(Online::Refused(TOO_OLD)));
        let mut search = Search::new(&at);
        until("told in the list", || {
            search.look_at("1.0", 9);
            search.outdated && !search.silent
        });
    }

    #[test]
    fn names_fit_on_the_card() {
        for name in ["", "Sam", "\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}"] {
            let card = card("0.7.0-pre-alpha", name);
            assert_eq!((card.len(), name_on(&card).as_str()), (CARD, name));
        }
    }
}
