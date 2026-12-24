use crate::seal::{self, Channel, Key};
use crate::talk::{ABSENT, Ask, BUSY, FULL, LARGEST, LOCKED, Listed, MARK, Notice, OTHER, OUTDATED, RELAY_HEAD, RUDE, STARTED, TAKEN, TOO_MANY, Tell, UP, unwrap, wrap};
use crate::{decent, old, random, release, tidy};
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::{Duration, Instant};

const COOKIE: u64 = 60;
const FORGET: Duration = Duration::from_secs(35);
const IDLE: Duration = Duration::from_secs(40);
const PENANCE: Duration = Duration::from_secs(300);
const GUESSES: u32 = 8;
const SHORTEST: Duration = Duration::from_secs(60);
const PAGE: usize = 8;
const PAGES: usize = 6;
const NOWHERE: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9);
const SHOWN: usize = 200;
pub const BEAT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
pub struct Limits {
    pub relay: bool,
    pub direct: bool,
    pub lobbies: usize,
    pub each: usize,
    pub pairs: usize,
    pub pairs_each: usize,
    pub asks: f32,
    pub way_bytes: f32,
    pub all_bytes: f32,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { relay: true, direct: true, lobbies: 2000, each: 8, pairs: 4000, pairs_each: 24, asks: 10.0, way_bytes: 24_000.0, all_bytes: 2_000_000.0 }
    }
}

struct Bucket {
    left: f32,
    since: Instant,
}

impl Bucket {
    fn full(rate: f32, now: Instant) -> Bucket {
        Bucket { left: rate * 3.0, since: now }
    }

    fn spend(&mut self, cost: f32, rate: f32, now: Instant) -> bool {
        self.left = (self.left + (now - self.since).as_secs_f32() * rate).min(rate * 3.0);
        self.since = now;
        let enough = self.left >= cost;
        self.left -= if enough { cost } else { 0.0 };
        enough
    }
}

struct Lobby {
    notice: Notice,
    at: SocketAddrV4,
    seen: Instant,
    begun: Instant,
    over: bool,
    order: u64,
    channel: Option<Channel>,
}

struct Way {
    here: SocketAddrV4,
    there: u64,
    lobby: u64,
    host: bool,
    nonce: u64,
    seen: Instant,
    bucket: Bucket,
}

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Count {
    pub lobbies: usize,
    pub finished: u64,
    pub introduced: u64,
    pub relayed: u64,
    pub refused: u64,
}

pub struct Server {
    pub limits: Limits,
    key: Key,
    secret: RandomState,
    begun: Instant,
    lobbies: HashMap<u64, Lobby>,
    names: HashMap<String, u64>,
    ways: HashMap<u64, Way>,
    knocks: HashMap<(SocketAddrV4, u64), u64>,
    askers: HashMap<Ipv4Addr, Bucket>,
    guesses: HashMap<Ipv4Addr, (u32, Instant)>,
    all: Bucket,
    order: u64,
    count: Count,
    pub newest: String,
}

pub type Out = Vec<(SocketAddrV4, Vec<u8>)>;

pub fn numbered(version: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-+".contains(c);
    version.starts_with(|c: char| c.is_ascii_digit()) && version.chars().all(plain) && decent(release(version))
}

fn quoted(text: &str) -> String {
    let safe = |c: char| if c.is_alphanumeric() || " .-+".contains(c) { c.to_string() } else { c.encode_utf16(&mut [0; 2]).iter().map(|u| format!("\\u{u:04x}")).collect() };
    format!("\"{}\"", text.chars().map(safe).collect::<String>())
}

fn squash(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

impl Server {
    pub fn new(limits: Limits, key: Key, now: Instant) -> Server {
        Server {
            limits,
            key,
            secret: RandomState::new(),
            begun: now,
            lobbies: HashMap::new(),
            names: HashMap::new(),
            ways: HashMap::new(),
            knocks: HashMap::new(),
            askers: HashMap::new(),
            guesses: HashMap::new(),
            all: Bucket::full(limits.all_bytes, now),
            order: 0,
            count: Count::default(),
            newest: String::new(),
        }
    }

    fn cookie(&self, from: SocketAddrV4, slot: u64) -> u64 {
        self.secret.hash_one((from.ip().octets(), from.port(), slot)).max(1)
    }

    pub fn hear(&mut self, now: Instant, from: SocketAddrV4, data: &[u8], out: &mut Out) {
        if let Some((pass, inner)) = unwrap(data) {
            return self.relay(now, from, pass, inner, out);
        }
        let sealed = data.strip_prefix(MARK).and_then(|d| d.split_first_chunk::<8>()).filter(|(_, hello)| hello.len() > seal::EXTRA);
        let Some(cookie) = sealed.map(|(c, _)| u64::from_le_bytes(*c)).or_else(|| old::seen(data)) else {
            if data.starts_with(b"PBM") && ![MARK, OUTDATED, b"PBM1"].iter().any(|m| data.starts_with(*m)) {
                out.push((from, OUTDATED.to_vec()));
            }
            return;
        };
        let slot = (now - self.begun).as_secs() / COOKIE + 1;
        if cookie != self.cookie(from, slot) && cookie != self.cookie(from, slot - 1) {
            let new = self.cookie(from, slot);
            return out.push((from, if sealed.is_some() { seal::cookie(new) } else { old::cookie(new) }));
        }
        let rate = self.limits.asks;
        if !self.askers.entry(*from.ip()).or_insert_with(|| Bucket::full(rate, now)).spend(1.0, rate, now) {
            self.count.refused += 1;
            return;
        }
        let Some((_, hello)) = sealed else {
            return out.extend(old::answer(data, release(&self.newest)).map(|d| (from, d)));
        };
        if let Some((channel, ask)) = Channel::open(&self.key, hello) {
            self.act(now, from, channel, ask, out);
        }
    }

    fn latest(&self, version: &str) -> bool {
        let own = if self.newest.contains('+') { version } else { release(version) };
        self.newest.is_empty() || own == self.newest
    }

    fn act(&mut self, now: Instant, from: SocketAddrV4, mut channel: Channel, ask: Ask, out: &mut Out) {
        let version = match &ask {
            Ask::List(version) | Ask::Knock { version, .. } => Some(version),
            Ask::Open(_) | Ask::Close(_) | Ask::Newest => None,
        };
        if version.is_some_and(|v| !self.latest(v)) {
            self.count.refused += 1;
            return out.push((from, OUTDATED.to_vec()));
        }
        match ask {
            Ask::Open(notice) => {
                let key = notice.key;
                let late = !notice.started && !self.latest(&notice.version);
                let how = if late && !self.lobbies.contains_key(&key) { OTHER } else { self.open(now, from, notice) };
                if late {
                    self.close(key);
                    self.count.refused += 1;
                    return out.push((from, OUTDATED.to_vec()));
                }
                out.push((from, channel.say(&Tell::Opened(key, how))));
                if let Some(lobby) = self.lobbies.get_mut(&key).filter(|_| how == UP) {
                    lobby.channel = Some(channel);
                }
            }
            Ask::Close(key) => self.close(key),
            Ask::List(version) => self.list(from, &version, &mut channel, out),
            Ask::Newest => out.push((from, channel.say(&Tell::Newest(release(&self.newest).to_string())))),
            Ask::Knock { nonce, version, name, password, near } => {
                if let Err(why) = self.knock(now, from, nonce, &version, &name, &password, near, &mut channel, out) {
                    self.count.refused += 1;
                    out.push((from, channel.say(&Tell::Sorry(nonce, why))));
                }
            }
        }
    }

    fn open(&mut self, now: Instant, from: SocketAddrV4, mut notice: Notice) -> u8 {
        let name = squash(&notice.name);
        if notice.key == 0 || name.is_empty() || tidy(&notice.name, crate::LONGEST_LOBBY) != notice.name || !decent(&notice.name) {
            return RUDE;
        }
        if !numbered(&notice.version) {
            return OTHER;
        }
        notice.people = notice.people.min(notice.places);
        if let Some(key) = self.names.get(&name).copied().filter(|key| *key != notice.key) {
            if self.lobbies.get(&key).is_some_and(|l| l.at != from) {
                return TAKEN;
            }
            self.close(key);
        }
        notice.near = notice.near.filter(|n| n.ip().is_private() || n.ip().is_loopback());
        let key = notice.key;
        if let Some(old) = self.lobbies.get_mut(&key) {
            let before = squash(&old.notice.name);
            if before != name {
                self.names.remove(&before);
                self.names.insert(name, key);
            }
            if old.at != from {
                self.ways.values_mut().filter(|w| w.host && w.lobby == key).for_each(|w| w.here = from);
            }
            if notice.games != old.notice.games && old.notice.started && !old.over {
                self.count.finished += (now - old.begun >= SHORTEST) as u64;
                old.over = true;
            }
            if !(notice.started && old.notice.started) {
                (old.begun, old.over) = (now, false);
            }
            (old.notice, old.at, old.seen) = (notice, from, now);
            return UP;
        }
        let own = self.lobbies.values().filter(|l| l.at.ip() == from.ip()).count();
        if self.lobbies.len() >= self.limits.lobbies || own >= self.limits.each {
            return BUSY;
        }
        self.order += 1;
        self.names.insert(name, key);
        self.lobbies.insert(key, Lobby { notice, at: from, seen: now, begun: now, over: false, order: self.order, channel: None });
        UP
    }

    fn close(&mut self, key: u64) {
        if let Some(old) = self.lobbies.remove(&key) {
            self.names.remove(&squash(&old.notice.name));
        }
    }

    fn list(&self, from: SocketAddrV4, version: &str, channel: &mut Channel, out: &mut Out) {
        let open = |n: &Notice| !n.started && n.version == version && n.people < n.places;
        let mut found: Vec<&Lobby> = self.lobbies.values().filter(|l| self.latest(&l.notice.version)).collect();
        found.sort_unstable_by_key(|l| (!open(&l.notice), std::cmp::Reverse(l.order)));
        found.truncate(PAGE * PAGES);
        let pages = found.chunks(PAGE).enumerate().map(|(n, page)| {
            let lobbies = page.iter().map(|l| &l.notice).map(|n| Listed { name: n.name.clone(), version: n.version.clone(), locked: !n.password.is_empty(), started: n.started, people: n.people, places: n.places });
            Tell::List(n as u8, lobbies.collect())
        });
        let none = found.is_empty().then(|| Tell::List(0, Vec::new()));
        out.extend(pages.chain(none).map(|p| (from, channel.say(&p))));
    }

    #[allow(clippy::too_many_arguments)]
    fn knock(&mut self, now: Instant, from: SocketAddrV4, nonce: u64, version: &str, name: &str, password: &str, near: Option<SocketAddrV4>, channel: &mut Channel, out: &mut Out) -> Result<(), u8> {
        let lobby = self.names.get(&squash(name)).and_then(|key| self.lobbies.get(key)).ok_or(ABSENT)?;
        let n = &lobby.notice;
        if n.version != version {
            return Err(OTHER);
        }
        if !n.password.is_empty() && n.password != password {
            let wrong = self.guesses.entry(*from.ip()).or_insert((0, now));
            if wrong.0 >= GUESSES {
                return Err(TOO_MANY);
            }
            *wrong = (wrong.0 + !password.is_empty() as u32, now);
            return Err(LOCKED);
        }
        if self.guesses.get(from.ip()).is_some_and(|g| g.0 >= GUESSES) && !n.password.is_empty() {
            return Err(TOO_MANY);
        }
        if n.started {
            return Err(STARTED);
        }
        if n.people >= n.places {
            return Err(FULL);
        }
        let (host, key, door) = (lobby.at, n.key, n.door);
        let same = host.ip() == from.ip();
        let theirs = n.near.filter(|_| same);
        let near = near.filter(|a| same && (a.ip().is_private() || a.ip().is_loopback()));
        let pass = match self.knocks.get(&(from, nonce)) {
            Some(pass) => *pass,
            None if self.ways.len() + 2 > self.limits.pairs * 2 => return Err(BUSY),
            None if self.ways.values().filter(|w| !w.host && w.here.ip() == from.ip()).count() >= self.limits.pairs_each => return Err(BUSY),
            None => {
                let (guest, other) = (random(), random());
                let way = |here, there, host| Way { here, there, lobby: key, host, nonce, seen: now, bucket: Bucket::full(self.limits.way_bytes, now) };
                let (a, b) = (way(from, other, false), way(host, guest, true));
                self.ways.insert(guest, a);
                self.ways.insert(other, b);
                self.knocks.insert((from, nonce), guest);
                self.count.introduced += 1;
                guest
            }
        };
        let Some(other) = self.ways.get(&pass).map(|w| w.there) else { return Err(BUSY) };
        let shown = |to, near: Option<SocketAddrV4>| if self.limits.direct { (to, near) } else { (NOWHERE, None) };
        let ((to, theirs), (back, near)) = (shown(host, theirs), shown(from, near));
        out.push((from, channel.say(&Tell::Meet { nonce, pass, to, near: theirs, door })));
        if let Some(channel) = self.lobbies.get_mut(&key).and_then(|l| l.channel.as_mut()) {
            out.push((host, channel.say(&Tell::Guest { pass: other, to: back, near })));
        }
        Ok(())
    }

    fn relay(&mut self, now: Instant, from: SocketAddrV4, pass: u64, inner: &[u8], out: &mut Out) {
        if !self.limits.relay || inner.is_empty() || inner.len() + RELAY_HEAD > LARGEST {
            return;
        }
        let cost = (inner.len() + RELAY_HEAD + 28) as f32;
        let Some(way) = self.ways.get_mut(&pass).filter(|w| w.here == from) else { return };
        if !way.bucket.spend(cost, self.limits.way_bytes, now) || !self.all.spend(cost, self.limits.all_bytes, now) {
            self.count.refused += 1;
            return;
        }
        way.seen = now;
        let there = way.there;
        if let Some(other) = self.ways.get_mut(&there) {
            other.seen = now;
            self.count.relayed += inner.len() as u64;
            out.push((other.here, wrap(there, inner)));
        }
    }

    pub fn sweep(&mut self, now: Instant) {
        let gone: Vec<u64> = self.lobbies.iter().filter(|(_, l)| now - l.seen > FORGET).map(|(key, _)| *key).collect();
        gone.into_iter().for_each(|key| self.close(key));
        self.ways.retain(|_, w| now - w.seen < IDLE);
        let ways = &self.ways;
        self.knocks.retain(|(from, nonce), pass| ways.get(pass).is_some_and(|w| w.here == *from && w.nonce == *nonce));
        self.askers.retain(|_, b| now - b.since < Duration::from_secs(5));
        self.guesses.retain(|_, g| now - g.1 < PENANCE);
    }

    pub fn keep(&self, now: Instant) -> String {
        let mut out = String::new();
        for l in self.lobbies.values() {
            let notice: String = Ask::Open(l.notice.clone()).encode().iter().map(|b| format!("{b:02x}")).collect();
            out += &format!("lobby {} {} {} {} {notice}\n", l.at, (now - l.begun).as_secs(), l.over, l.order);
        }
        for (pass, w) in &self.ways {
            out += &format!("way {pass} {} {} {} {} {}\n", w.here, w.there, w.lobby, w.host, w.nonce);
        }
        out
    }

    pub fn recall(&mut self, now: Instant, away: Duration, text: &str) {
        for line in text.lines() {
            let words: Vec<&str> = line.split(' ').collect();
            let _ = match words[..] {
                ["lobby", at, begun, over, order, notice] => self.recall_lobby(now, away, [at, begun, over, order, notice]),
                ["way", pass, here, there, lobby, host, nonce] => self.recall_way(now, [pass, here, there, lobby, host, nonce]),
                _ => None,
            };
        }
    }

    fn recall_lobby(&mut self, now: Instant, away: Duration, [at, begun, over, order, notice]: [&str; 5]) -> Option<()> {
        let data: Vec<u8> = notice.as_bytes().chunks(2).map(|b| u8::from_str_radix(std::str::from_utf8(b).ok()?, 16).ok()).collect::<Option<_>>()?;
        let Ask::Open(notice) = Ask::decode(&data)? else { return None };
        let begun = now.checked_sub(away.saturating_add(Duration::from_secs(begun.parse().ok()?))).unwrap_or(now);
        let (at, over, order) = (at.parse().ok()?, over.parse().ok()?, order.parse().ok()?);
        let name = squash(&notice.name);
        if name.is_empty() || self.lobbies.contains_key(&notice.key) || self.names.contains_key(&name) {
            return None;
        }
        self.order = self.order.max(order);
        self.names.insert(name, notice.key);
        self.lobbies.insert(notice.key, Lobby { notice, at, seen: now, begun, over, order, channel: None });
        Some(())
    }

    fn recall_way(&mut self, now: Instant, [pass, here, there, lobby, host, nonce]: [&str; 6]) -> Option<()> {
        let (pass, here, host, nonce) = (pass.parse().ok()?, here.parse().ok()?, host.parse().ok()?, nonce.parse().ok()?);
        let bucket = Bucket::full(self.limits.way_bytes, now);
        self.ways.insert(pass, Way { here, there: there.parse().ok()?, lobby: lobby.parse().ok()?, host, nonce, seen: now, bucket });
        if !host {
            self.knocks.insert((here, nonce), pass);
        }
        Some(())
    }

    pub fn board(&self, [today, week, month, all]: [u64; 4]) -> String {
        let mut found: Vec<&Lobby> = self.lobbies.values().collect();
        found.sort_unstable_by_key(|l| std::cmp::Reverse(l.order));
        let people = |fighting| found.iter().filter(|l| (l.notice.started && !l.over) == fighting).map(|l| l.notice.people as usize).sum::<usize>();
        let battles = found.iter().filter(|l| l.notice.started).count();
        let rows: Vec<String> = found.iter().take(SHOWN).map(|l| (&l.notice, l.over)).map(|(n, over)| {
            format!("{{\"name\":{},\"version\":{},\"locked\":{},\"started\":{},\"over\":{over},\"people\":{},\"places\":{}}}", quoted(&n.name), quoted(release(&n.version)), !n.password.is_empty(), n.started, n.people, n.places)
        }).collect();
        format!("{{\"every\":{},\"newest\":{},\"waiting\":{},\"playing\":{},\"lobbies\":{},\"battles\":{battles},\"finished\":{{\"today\":{today},\"week\":{week},\"month\":{month},\"all\":{all}}},\"list\":[{}]}}\n", BEAT.as_secs(), quoted(release(&self.newest)), people(false), people(true), found.len() - battles, rows.join(","))
    }

    pub fn count(&self) -> Count {
        Count { lobbies: self.lobbies.len(), ..self.count }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seal::{Desk, Public};

    struct World {
        server: Server,
        now: Instant,
        desks: HashMap<SocketAddrV4, Desk>,
        key: Public,
    }

    fn at(ip: u8, port: u16) -> SocketAddrV4 {
        SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, ip), port)
    }

    fn notice(key: u64, name: &str) -> Notice {
        let near = Some(SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 5), 24680));
        Notice { key, games: 0, version: "1.0".into(), name: name.into(), password: String::new(), started: false, people: 1, places: 2, near, door: [key as u8; 32] }
    }

    impl World {
        fn new(limits: Limits) -> World {
            let now = Instant::now();
            let key = Key::fresh();
            World { key: key.public, server: Server::new(limits, key, now), now, desks: HashMap::new() }
        }

        fn desk(&mut self, at: SocketAddrV4) -> &mut Desk {
            let key = self.key;
            self.desks.entry(at).or_insert_with(|| Desk::new(key))
        }

        fn sealed(&mut self, from: SocketAddrV4, ask: &Ask) -> Vec<u8> {
            self.desk(from).ask(ask)
        }

        fn raw(&mut self, from: SocketAddrV4, data: &[u8]) -> Out {
            let mut out = Vec::new();
            self.server.hear(self.now, from, data, &mut out);
            out
        }

        fn ask(&mut self, from: SocketAddrV4, ask: Ask) -> Vec<(SocketAddrV4, Tell)> {
            self.now += Duration::from_millis(200);
            for _ in 0..2 {
                let data = self.sealed(from, &ask);
                let out = self.raw(from, &data);
                let out: Vec<_> = out.into_iter().map(|(to, data)| (to, self.desk(to).hear(&data).unwrap())).collect();
                if !matches!(out[..], [(_, Tell::Cookie(_))]) {
                    return out;
                }
            }
            panic!("no cookie was good enough");
        }

        fn act(&mut self, from: SocketAddrV4, ask: Ask) {
            let data = Desk::new(self.key).ask(&Ask::Newest);
            let (channel, _) = Channel::open(&self.server.key, &data[12..]).unwrap();
            self.server.act(self.now, from, channel, ask, &mut Vec::new());
        }

        fn open(&mut self, from: SocketAddrV4, notice: Notice) -> u8 {
            match self.ask(from, Ask::Open(notice))[..] {
                [(_, Tell::Opened(_, how))] => how,
                _ => panic!(),
            }
        }

        fn knock(&mut self, from: SocketAddrV4, name: &str, password: &str) -> Vec<(SocketAddrV4, Tell)> {
            let near = Some(SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 9), 5000));
            self.ask(from, Ask::Knock { nonce: 1, version: "1.0".into(), name: name.into(), password: password.into(), near })
        }

        fn why(&mut self, from: SocketAddrV4, name: &str, password: &str) -> u8 {
            match self.knock(from, name, password)[..] {
                [(_, Tell::Sorry(1, why))] => why,
                _ => UP,
            }
        }

        fn list(&mut self) -> Vec<String> {
            self.ask(at(99, 1), Ask::List("1.0".into())).into_iter().flat_map(|(_, t)| if let Tell::List(_, l) = t { l } else { panic!() }).map(|l| l.name).collect()
        }
    }

    #[test]
    fn friends_are_introduced() {
        let mut w = World::new(Limits::default());
        assert_eq!(w.open(at(1, 10), notice(5, "Bob's table")), UP);
        assert_eq!(w.list(), ["Bob's table"]);
        let met = w.knock(at(2, 20), "bobs TABLE", "");
        let [(a, Tell::Meet { pass, to, near: None, door: [5, ..], .. }), (b, Tell::Guest { pass: other, to: back, near: None })] = met[..] else { panic!("{met:?}") };
        assert_eq!((a, to, b, back), (at(2, 20), at(1, 10), at(1, 10), at(2, 20)));
        assert_eq!(w.knock(at(2, 20), "bobs TABLE", ""), met);
        assert_eq!(w.raw(at(2, 20), &wrap(pass, b"hi")), [(at(1, 10), wrap(other, b"hi"))]);
        assert_eq!(w.raw(at(1, 10), &wrap(other, b"yo")), [(at(2, 20), wrap(pass, b"yo"))]);
        assert!(w.raw(at(3, 20), &wrap(pass, b"hi")).is_empty() && w.raw(at(2, 20), &wrap(9, b"hi")).is_empty());
        assert_eq!(w.open(at(1, 11), notice(5, "Bob's table")), UP);
        assert_eq!(w.raw(at(2, 20), &wrap(pass, b"hi"))[0].0, at(1, 11));
        w.now += IDLE * 2;
        w.server.sweep(w.now);
        assert!(w.raw(at(2, 20), &wrap(pass, b"hi")).is_empty() && w.server.knocks.is_empty() && w.server.names.is_empty() && w.list().is_empty());
    }

    #[test]
    fn a_home_address_is_only_told_to_the_same_home() {
        let mut w = World::new(Limits::default());
        w.open(at(1, 10), notice(5, "Home"));
        let met = w.knock(at(1, 20), "Home", "");
        assert!(matches!(met[..], [(_, Tell::Meet { near: Some(_), .. }), (_, Tell::Guest { near: Some(_), .. })]));
        w.open(at(1, 10), Notice { near: Some(at(77, 80)), ..notice(5, "Home") });
        assert!(matches!(w.knock(at(1, 21), "Home", "")[0].1, Tell::Meet { near: None, .. }));
    }

    #[test]
    fn some_lobbies_can_not_be_joined() {
        let mut w = World::new(Limits::default());
        w.open(at(1, 10), notice(5, "One"));
        assert_eq!(w.why(at(2, 1), "Two", ""), ABSENT);
        w.open(at(1, 10), Notice { started: true, ..notice(5, "One") });
        assert_eq!((w.why(at(2, 1), "One", ""), w.list().len()), (STARTED, 1));
        w.open(at(1, 10), Notice { people: 2, ..notice(5, "One") });
        assert_eq!(w.why(at(2, 1), "One", ""), FULL);
        w.open(at(1, 10), Notice { version: "0.9".into(), ..notice(5, "One") });
        assert_eq!((w.why(at(2, 1), "One", ""), w.list().len()), (OTHER, 1));
        w.open(at(1, 10), Notice { password: "secret".into(), ..notice(5, "One") });
        assert_eq!((w.why(at(2, 1), "One", ""), w.list().len()), (LOCKED, 1));
        assert_eq!(w.why(at(2, 1), "One", "secret"), UP);
        (0..GUESSES).for_each(|_| assert_eq!(w.why(at(3, 1), "One", "guess"), LOCKED));
        assert_eq!((w.why(at(3, 1), "One", "guess"), w.why(at(3, 2), "One", "secret"), w.why(at(4, 1), "One", "secret")), (TOO_MANY, TOO_MANY, UP));
        w.ask(at(1, 10), Ask::Close(5));
        assert_eq!(w.why(at(2, 1), "One", "secret"), ABSENT);
    }

    #[test]
    fn names_are_checked_and_belong_to_one_lobby() {
        let mut w = World::new(Limits { each: 2, ..Limits::default() });
        for name in ["", "  ", "...", "Hitler", " Bob", "Bob\u{202e}"] {
            assert_eq!(w.open(at(1, 10), notice(5, name)), RUDE);
        }
        assert_eq!(w.open(at(1, 10), notice(5, "Bob")), UP);
        assert_eq!(w.open(at(2, 10), notice(6, "B.O.B")), TAKEN);
        assert_eq!(w.open(at(1, 10), notice(9, "Bob")), UP);
        assert_eq!((w.server.lobbies.len(), w.open(at(1, 10), notice(5, "Bill"))), (1, UP));
        w.ask(at(1, 10), Ask::Close(9));
        assert_eq!(w.open(at(2, 10), notice(6, "Bob")), UP);
        assert_eq!((w.open(at(2, 11), notice(7, "C")), w.open(at(2, 12), notice(8, "D"))), (UP, BUSY));
    }

    #[test]
    fn strangers_get_no_more_than_they_send() {
        let mut w = World::new(Limits::default());
        for ask in [Ask::Open(notice(5, "Bob")), Ask::Close(1), Ask::List("1.0".into())] {
            let data = Desk::new(w.key).ask(&ask);
            let out = w.raw(at(1, 10), &data);
            assert!(out.len() == 1 && out[0].1.len() <= data.len() && matches!(Desk::new(w.key).hear(&out[0].1), Some(Tell::Cookie(_))));
        }
        assert!(w.server.lobbies.is_empty() && w.server.askers.is_empty());
        w.ask(at(1, 10), Ask::List("1.0".into()));
        let stolen = w.sealed(at(1, 10), &Ask::List("1.0".into()));
        assert!(matches!(Desk::new(w.key).hear(&w.raw(at(2, 10), &stolen)[0].1), Some(Tell::Cookie(_))));
        w.now += Duration::from_secs(COOKIE * 2);
        assert!(matches!(Desk::new(w.key).hear(&w.raw(at(1, 10), &stolen)[0].1), Some(Tell::Cookie(_))));
    }

    #[test]
    fn nobody_can_flood_it() {
        let mut w = World::new(Limits::default());
        w.open(at(1, 10), notice(5, "Bob"));
        let Tell::Meet { pass, .. } = w.knock(at(2, 20), "Bob", "")[0].1 else { panic!() };
        let list = w.sealed(at(2, 20), &Ask::List("1.0".into()));
        let answered = (0..1000).filter(|_| !w.raw(at(2, 20), &list).is_empty()).count();
        assert!(answered <= 30, "{answered}");
        let sent: usize = (0..1000).map(|_| w.raw(at(2, 20), &wrap(pass, &[0; 1000])).len()).sum();
        assert!((60..80).contains(&sent), "{sent}");
        assert!(w.raw(at(2, 20), &wrap(pass, &[0; 1300])).is_empty());
        let mut quiet = World::new(Limits { relay: false, ..Limits::default() });
        quiet.open(at(1, 10), notice(5, "Bob"));
        let Tell::Meet { pass, .. } = quiet.knock(at(2, 20), "Bob", "")[0].1 else { panic!() };
        assert!(quiet.raw(at(2, 20), &wrap(pass, b"hi")).is_empty());
    }

    #[test]
    fn one_place_can_not_take_every_way_through() {
        let mut w = World::new(Limits::default());
        w.open(at(1, 10), notice(5, "Bob"));
        let why: Vec<u8> = (0..30).map(|n| w.why(at(2, 20 + n), "Bob", "")).collect();
        assert_eq!(why.iter().filter(|y| **y == UP).count(), 24);
        assert!(why[24..].iter().all(|y| *y == BUSY));
        assert_eq!(w.why(at(3, 20), "Bob", ""), UP);
    }

    #[test]
    fn the_list_fits_in_small_packets() {
        let mut w = World::new(Limits { each: 100, ..Limits::default() });
        for n in 0..60 {
            assert_eq!(w.open(at(1, 10), Notice { version: "1.0+34567890123456789012".into(), ..notice(n + 1, &format!("{n:02}{}", "\u{20000}".repeat(22))) }), UP);
        }
        let list = w.list();
        assert!(list.len() == PAGE * PAGES && list[0].starts_with("59"));
        let data = w.sealed(at(99, 1), &Ask::List("1.0".into()));
        assert!(w.raw(at(99, 1), &data).iter().all(|(_, d)| d.len() <= LARGEST));
    }

    #[test]
    fn every_lobby_is_listed_and_the_open_ones_come_first() {
        let mut w = World::new(Limits::default());
        w.open(at(1, 10), notice(1, "Open"));
        w.open(at(1, 11), Notice { password: "secret".into(), ..notice(2, "Locked") });
        w.open(at(1, 12), Notice { version: "0.9+ab".into(), ..notice(3, "Older") });
        w.open(at(1, 13), Notice { started: true, people: 9, ..notice(4, "It's \"on\" <b>") });
        assert_eq!(w.list(), ["Locked", "Open", "It's \"on\" <b>", "Older"]);
        w.server.newest = "1.0+ab".into();
        let board = w.server.board([1, 2, 3, 4]);
        w.server.newest.clear();
        assert!(board.starts_with("{\"every\":10,\"newest\":\"1.0\",\"waiting\":3,\"playing\":2,\"lobbies\":3,\"battles\":1,\"finished\":{\"today\":1,\"week\":2,\"month\":3,\"all\":4},"), "{board}");
        assert!(board.contains("{\"name\":\"Older\",\"version\":\"0.9\",\"locked\":false,\"started\":false,\"over\":false,\"people\":1,\"places\":2}"), "{board}");
        assert!(board.contains("It\\u0027s \\u0022on\\u0022 \\u003cb\\u003e") && !board.contains("secret") && !board.contains("203.0"), "{board}");
        for version in ["", "v1", "1.0 <b>", "1.0-nazi", "1.0\u{e9}"] {
            assert_eq!(w.open(at(2, 10), Notice { version: version.into(), ..notice(9, "Odd") }), OTHER);
        }
    }

    #[test]
    fn finished_battles_are_counted_once() {
        let mut w = World::new(Limits::default());
        let mut tell = |wait: u64, games, started| {
            w.now += Duration::from_secs(wait);
            assert_eq!(w.open(at(1, 10), Notice { games, started, ..notice(1, "Bob") }), UP);
            w.server.count().finished
        };
        assert_eq!([tell(0, 5, false), tell(90, 5, true), tell(10, 6, true), tell(5, 5, false)], [0; 4]);
        assert_eq!([tell(5, 5, true), tell(300, 5, true), tell(10, 6, true), tell(10, 6, true), tell(10, 6, false)], [0, 0, 1, 1, 1]);
        assert_eq!([tell(10, 6, true), tell(200, 6, false), tell(5, 6, true), tell(90, 7, false)], [1, 1, 1, 2]);
        assert_eq!([tell(5, 7, true), tell(20, 8, true), tell(300, 9, true)], [2; 3]);
    }

    #[test]
    fn a_finished_battle_says_so() {
        let mut w = World::new(Limits::default());
        for (games, started, says) in [(0, true, "\"waiting\":0,\"playing\":2"), (1, true, "\"waiting\":2,\"playing\":0"), (1, false, "\"waiting\":2"), (1, true, "\"playing\":2")] {
            w.now += Duration::from_secs(9);
            w.open(at(1, 10), Notice { games, started, people: 2, ..notice(1, "Bob") });
            let board = w.server.board([0; 4]);
            assert!(board.contains(says) && board.contains(&format!("\"over\":{}", says.contains(":2,\"playing\""))), "{board}");
        }
    }

    #[test]
    fn passwords_and_names_can_not_be_read_on_the_way() {
        let mut w = World::new(Limits::default());
        let secret = Notice { password: "opensesame".into(), ..notice(5, "Friday night") };
        w.open(at(1, 10), secret.clone());
        let data = w.sealed(at(1, 10), &Ask::Open(secret));
        let back = w.raw(at(1, 10), &data);
        let list = w.sealed(at(1, 10), &Ask::List("1.0".into()));
        let list = w.raw(at(1, 10), &list);
        for sent in [&data, &back[0].1, &list[0].1] {
            assert!(!sent.windows(6).any(|w| w == b"opense" || w == b"Friday"));
        }
        let mut stranger = Desk::new(Key::fresh().public);
        let first = stranger.ask(&Ask::Newest);
        assert!(matches!(stranger.hear(&w.raw(at(4, 10), &first)[0].1), Some(Tell::Cookie(_))));
        assert!(w.raw(at(4, 10), &stranger.ask(&Ask::Newest)).is_empty());
    }

    #[test]
    fn older_games_are_told_to_update() {
        let mut w = World::new(Limits::default());
        w.open(at(1, 10), notice(5, "Bob"));
        w.server.newest = "9.9.9+ab12cd".into();
        let old = |kind: u8, cookie: &[u8], rest: &[u8]| [b"PBM1", &[kind][..], cookie, rest].concat();
        let asked = w.raw(at(2, 10), &old(3, &[0; 8], b"\x031.0"));
        let cookie = asked[0].1.strip_prefix(b"PBM1\x41").unwrap().to_vec();
        let mut says = |kind, rest: &[u8]| {
            w.now += Duration::from_millis(200);
            w.raw(at(2, 10), &old(kind, &cookie, rest)).pop().map(|o| o.1).unwrap_or_default()
        };
        let nonce = [7; 8];
        assert_eq!(says(1, &nonce), [b"PBM1\x42", &nonce[..], &[OTHER]].concat());
        assert_eq!(says(4, &nonce), [b"PBM1\x45", &nonce[..], &[OTHER]].concat());
        assert_eq!(says(3, b"\x031.0"), b"PBM1\x47\x00\x01\x15Update to play online\x010\0\0\0");
        assert_eq!(says(5, b""), b"PBM1\x48\x059.9.9");
        assert!(says(1, b"junk").is_empty() && says(9, &nonce).is_empty());
        assert_eq!(w.raw(at(2, 10), b"PBM9 whatever comes next"), [(at(2, 10), OUTDATED.to_vec())]);
        for ours in [asked[0].1.clone(), OUTDATED.to_vec(), seal::cookie(5), old::answer(&old(5, &[0; 8], b""), "9.9.9").unwrap()] {
            assert!(w.raw(at(2, 10), &ours).is_empty());
        }
        assert!(w.raw(at(2, 10), b"hello").is_empty() && w.raw(at(2, 10), b"PBM2").is_empty());
    }

    #[test]
    fn only_the_latest_build_gets_in() {
        let mut w = World::new(Limits::default());
        let build = |version: &str| Notice { version: version.into(), ..notice(5, "Bob") };
        w.server.newest = "1.1+aa".into();
        for version in ["1.0", "1.1", "1.1+bb", "1.2+aa"] {
            for ask in [Ask::Open(build(version)), Ask::List(version.into()), Ask::Knock { nonce: 1, version: version.into(), name: "Bob".into(), password: String::new(), near: None }] {
                assert_eq!(w.ask(at(1, 10), ask), [(at(1, 10), Tell::Outdated)], "{version}");
            }
        }
        assert_eq!(w.open(at(1, 10), build("1.1+aa")), UP);
        assert!(matches!(w.ask(at(2, 10), Ask::List("1.1+aa".into()))[..], [(_, Tell::List(0, ref l))] if l.len() == 1));
        assert_eq!(w.ask(at(3, 10), Ask::Newest), [(at(3, 10), Tell::Newest("1.1".into()))]);
        w.server.newest = "1.1".into();
        assert_eq!(w.open(at(1, 10), build("1.1+bb")), UP);
        assert_eq!(w.ask(at(1, 10), Ask::Open(build("1.0+aa"))), [(at(1, 10), Tell::Outdated)]);
    }

    #[test]
    fn a_battle_outlives_a_restart_and_a_new_release() {
        let mut w = World::new(Limits::default());
        w.server.newest = "1.0".into();
        let bob = |games, started| Notice { games, started, password: "hush".into(), people: 2, places: 4, ..notice(5, "Bob's table") };
        w.open(at(1, 10), bob(0, false));
        let met = w.knock(at(2, 20), "Bob's table", "hush");
        let [(_, Tell::Meet { pass, .. }), (_, Tell::Guest { pass: other, .. })] = met[..] else { panic!("{met:?}") };
        w.open(at(1, 10), bob(0, true));
        w.now += Duration::from_secs(30);
        w.open(at(1, 10), bob(0, true));
        let (before, kept) = (w.server.board([0; 4]), w.server.keep(w.now));

        let mut w = World::new(Limits::default());
        w.server.newest = "2.0".into();
        w.server.recall(w.now, Duration::from_secs(2), &kept);
        assert_eq!(w.server.board([0; 4]), before.replace("\"newest\":\"1.0\"", "\"newest\":\"2.0\""));
        assert_eq!(w.raw(at(2, 20), &wrap(pass, b"hi")), [(at(1, 10), wrap(other, b"hi"))]);
        assert_eq!(w.raw(at(1, 10), &wrap(other, b"yo")), [(at(2, 20), wrap(pass, b"yo"))]);
        w.now += Duration::from_secs(29);
        assert_eq!(w.open(at(1, 10), bob(0, true)), UP);
        assert_eq!(w.server.board([0; 4]), before.replace("\"newest\":\"1.0\"", "\"newest\":\"2.0\""));
        assert!(matches!(w.ask(at(9, 1), Ask::List("2.0".into()))[..], [(_, Tell::List(0, ref l))] if l.is_empty()));
        assert_eq!((w.open(at(1, 10), bob(1, true)), w.server.count().finished), (UP, 1));
        assert_eq!(w.ask(at(1, 10), Ask::Open(bob(1, false))), [(at(1, 10), Tell::Outdated)]);
        assert_eq!((w.server.count().finished, w.server.count().lobbies), (1, 0));
        for (n, _) in kept.char_indices() {
            World::new(Limits::default()).server.recall(w.now, Duration::ZERO, &kept[..n]);
        }
        World::new(Limits::default()).server.recall(w.now, Duration::MAX / 4, &kept.replace(' ', "  "));
    }

    #[test]
    fn a_battle_ends_and_counts_after_a_new_release() {
        let mut w = World::new(Limits::default());
        assert_eq!(w.open(at(1, 10), Notice { started: true, ..notice(5, "Bob") }), UP);
        w.server.newest = "2.0".into();
        w.now += SHORTEST;
        assert_eq!(w.ask(at(1, 10), Ask::Open(Notice { games: 1, ..notice(5, "Bob") })), [(at(1, 10), Tell::Outdated)]);
        assert_eq!((w.server.count().finished, w.server.count().lobbies), (1, 0));
    }

    #[test]
    fn a_damaged_state_never_stops_it_starting() {
        let mut w = World::new(Limits::default());
        for n in 1..6 {
            w.open(at(n, 10), notice(n as u64, &format!("Room {n}")));
            w.ask(at(n + 10, 10), Ask::Knock { nonce: 1, version: "1.0".into(), name: format!("Room {n}"), password: String::new(), near: None });
        }
        let good = w.server.keep(w.now).into_bytes();
        assert!(good.starts_with(b"lobby") && good.windows(4).any(|g| g == b"\nway"));
        let mut seed = 11u64;
        let mut roll = |most: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % most
        };
        for _ in 0..20_000 {
            let mut data = good.clone();
            for _ in 0..1 + roll(6) {
                let place = roll(data.len());
                data[place] = b"0123456789abcdef \n:.-"[roll(21)];
            }
            data.truncate(if roll(4) == 0 { roll(data.len()) } else { data.len() });
            let mut server = Server::new(Limits::default(), Key::fresh(), w.now);
            server.recall(w.now, Duration::from_secs(roll(60) as u64), &String::from_utf8_lossy(&data));
            server.board([0; 4]);
            let mut out = Vec::new();
            for n in 1..6 {
                server.open(w.now, at(n, 10), notice(n as u64, &format!("Room {n}")));
                server.ways.keys().copied().collect::<Vec<_>>().into_iter().for_each(|pass| server.relay(w.now, at(n, 10), pass, b"hello", &mut out));
            }
            server.sweep(w.now + Duration::from_secs(1000));
            assert!(server.lobbies.is_empty() && server.names.is_empty() && server.ways.is_empty() && server.knocks.is_empty(), "{}", String::from_utf8_lossy(&data));
        }
    }

    #[test]
    fn junk_does_nothing() {
        let mut w = World::new(Limits::default());
        w.open(at(1, 10), notice(5, "Bob"));
        let good = [Ask::Open(notice(6, "Al")), Ask::Knock { nonce: 1, version: "1.0".into(), name: "Bob".into(), password: String::new(), near: None }];
        let mut seed = 9u64;
        for n in 0..203_000usize {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let locked = n >= 200_000;
            let mut data = if locked { w.sealed(at(1, 10), &good[n % 2]) } else { good[n % 2].encode() };
            for shift in [0, 16, 32] {
                let place = (seed >> shift) as usize % data.len();
                data[place] = (seed >> (shift + 8)) as u8;
            }
            data.truncate(if n % 3 == 0 { (seed >> 40) as usize % data.len() } else { data.len() });
            w.now += Duration::from_millis(100);
            if locked {
                w.raw(at(1, 10), &data);
            } else if let Some(ask) = Ask::decode(&data) {
                w.act(at(1, 10), ask);
            }
            if n % 500 == 0 {
                w.server.sweep(w.now);
            }
        }
        assert!(w.server.count().lobbies <= 8);
    }
}
