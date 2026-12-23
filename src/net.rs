use crate::table::{LONGEST_NAME, Table, tidy};
use crate::wire::{Message, decode, encode};
use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel, sync_channel};
use std::time::{Duration, Instant};

pub const PORT: u16 = 24680;
pub const GONE: Duration = Duration::from_secs(20);
const HELLO: &[u8; 8] = b"PLASTICA";
const CALL: &[u8; 8] = b"PLASTIC?";
const VERSION: usize = 24;
const NAME: usize = LONGEST_NAME * 4 + 1;
const CARD: usize = 8 + VERSION + NAME;
const REPLY: usize = CARD + 10;
const LARGEST: usize = 1 << 18;
const AHEAD: usize = 64;
const TRIPS: usize = 6;
const BEAT: Duration = Duration::from_secs(1);
const PATIENCE: Duration = Duration::from_secs(8);
const GREETS: usize = 4;
const FORGET: Duration = Duration::from_secs(4);
const MOST_FOUND: usize = 4;

pub const FULL: u8 = 0;
pub const STARTED: u8 = 1;
pub const REMOVED: u8 = 2;
pub const DIFFERS: u8 = 3;

pub fn sorry(why: u8) -> &'static str {
    match why {
        FULL => "That battle is full",
        STARTED => "That battle has already started",
        REMOVED => "The host has taken you out of the battle",
        DIFFERS => "Your game stopped matching the others, so your battle has ended",
        _ => "That game can't be joined",
    }
}

pub struct Line {
    send: Sender<Vec<u8>>,
    receive: Receiver<Message>,
    begun: Instant,
    pub heard: Instant,
    beat: Option<Instant>,
    trips: VecDeque<u32>,
}

impl Line {
    pub fn new(stream: TcpStream) -> std::io::Result<Line> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(None)?;
        stream.set_write_timeout(Some(GONE))?;
        let (send, outgoing) = channel::<Vec<u8>>();
        let (deliver, receive) = sync_channel(AHEAD);
        let begun = Instant::now();
        let mut writer = stream.try_clone()?;
        let mut reader = stream;
        std::thread::spawn(move || {
            while let Ok(data) = outgoing.recv() {
                if writer.write_all(&data).is_err() {
                    break;
                }
            }
            let _ = writer.shutdown(std::net::Shutdown::Both);
        });
        std::thread::spawn(move || {
            while let Some(message) = hear(&mut reader) {
                let message = match message {
                    Message::Pong(stamp) => Message::Pong((begun.elapsed().as_millis() as u32).wrapping_sub(stamp)),
                    other => other,
                };
                if deliver.send(message).is_err() {
                    break;
                }
            }
            let _ = reader.shutdown(std::net::Shutdown::Both);
        });
        Ok(Line { send, receive, begun, heard: Instant::now(), beat: None, trips: VecDeque::new() })
    }

    pub fn send(&self, message: &Message) {
        let _ = self.send.send(encode(message));
    }

    pub fn beat(&mut self) {
        if self.beat.is_none_or(|b| b.elapsed() > BEAT) {
            self.beat = Some(Instant::now());
            self.send(&Message::Ping(self.begun.elapsed().as_millis() as u32));
        }
    }

    pub fn next(&mut self) -> Result<Option<Message>, ()> {
        loop {
            match self.receive.try_recv() {
                Ok(Message::Pong(trip)) => {
                    self.trips.push_back(trip);
                    if self.trips.len() > TRIPS {
                        self.trips.pop_front();
                    }
                }
                Ok(message) => {
                    self.heard = Instant::now();
                    if let Message::Ping(stamp) = message {
                        self.send(&Message::Pong(stamp));
                        continue;
                    }
                    return Ok(Some(message));
                }
                Err(TryRecvError::Empty) if self.heard.elapsed() < GONE => return Ok(None),
                Err(_) => return Err(()),
            }
        }
    }

    pub fn trip(&self) -> u32 {
        self.trips.iter().copied().max().unwrap_or(0)
    }
}

fn hear(stream: &mut TcpStream) -> Option<Message> {
    let mut size = [0; 4];
    stream.read_exact(&mut size).ok()?;
    let size = u32::from_le_bytes(size) as usize;
    if size > LARGEST {
        return None;
    }
    let mut data = vec![0; size];
    stream.read_exact(&mut data).ok()?;
    decode(&data)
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

fn meet(stream: &mut TcpStream, version: &str, name: &str) -> Result<String, String> {
    let lost = |_| "The connection was lost".to_string();
    stream.set_nonblocking(false).map_err(lost)?;
    stream.set_nodelay(true).map_err(lost)?;
    stream.set_read_timeout(Some(PATIENCE)).map_err(lost)?;
    let own = card(version, name);
    stream.write_all(&own).map_err(lost)?;
    let mut theirs = [0; CARD];
    stream.read_exact(&mut theirs[..8]).map_err(lost)?;
    if theirs[..7] != HELLO[..7] {
        return Err("That isn't a Plastic Battalion game".into());
    }
    if theirs[..8] == HELLO[..] {
        stream.read_exact(&mut theirs[8..]).map_err(lost)?;
    }
    if theirs[..8 + VERSION] != own[..8 + VERSION] {
        return Err("You both need the same version of the game".into());
    }
    Ok(name_on(&theirs))
}

pub struct Door {
    listener: TcpListener,
    ear: Option<UdpSocket>,
    greets: Vec<(Instant, Receiver<Option<(Line, String)>>)>,
    stamp: u64,
}

impl Door {
    pub fn new(stamp: u64, private: bool) -> Result<Door, String> {
        Self::at(PORT, stamp, private)
    }

    pub fn at(port: u16, stamp: u64, private: bool) -> Result<Door, String> {
        let place = (if private { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED }, port);
        let listener = TcpListener::bind(place).map_err(|e| match e.kind() {
            ErrorKind::AddrInUse => "Another copy of the game is already hosting on this computer".to_string(),
            _ => format!("Could not host: {e}"),
        })?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let ear = UdpSocket::bind(place).ok().filter(|e| e.set_nonblocking(true).is_ok());
        Ok(Door { listener, ear, greets: Vec::new(), stamp })
    }

    #[cfg(test)]
    pub fn port(&self) -> u16 {
        self.listener.local_addr().unwrap().port()
    }

    pub fn knock(&mut self, version: &'static str, name: &str) -> Option<(Line, String)> {
        while self.greets.len() < GREETS
            && let Ok((mut stream, _)) = self.listener.accept()
        {
            let (tell, greet) = channel();
            let name = name.to_string();
            std::thread::spawn(move || {
                let met = meet(&mut stream, version, &name).ok().and_then(|name| Some((Line::new(stream).ok()?, name)));
                let _ = tell.send(met);
            });
            self.greets.push((Instant::now(), greet));
        }
        let mut found = None;
        self.greets.retain(|(since, greet)| match greet.try_recv() {
            _ if found.is_some() => true,
            Ok(met) => {
                found = met;
                false
            }
            Err(TryRecvError::Empty) => since.elapsed() < PATIENCE * 2,
            Err(_) => false,
        });
        found
    }

    pub fn answer(&self, version: &str, name: &str, people: usize, places: usize) {
        let Some(ear) = &self.ear else { return };
        let mut call = [0; REPLY + 2];
        for _ in 0..16 {
            match ear.recv_from(&mut call) {
                Ok((size, from)) if size == REPLY + 1 && call[..8] == CALL[..] => {
                    let mut reply = card(version, name);
                    reply.extend([people as u8, places as u8]);
                    reply.extend(self.stamp.to_le_bytes());
                    let _ = ear.send_to(&reply, from);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return,
                _ => {}
            }
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub address: String,
    pub name: String,
    pub people: u8,
    pub places: u8,
    pub same: bool,
    stamp: u64,
    seen: Instant,
}

pub struct Search {
    socket: Option<UdpSocket>,
    asked: Option<Instant>,
    pub found: Vec<Found>,
}

impl Search {
    pub fn new() -> Search {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok().filter(|s| s.set_nonblocking(true).is_ok());
        if let Some(s) = &socket {
            let _ = s.set_broadcast(true);
        }
        Search { socket, asked: None, found: Vec::new() }
    }

    pub fn look(&mut self, version: &str) {
        self.look_at(version, PORT);
    }

    fn look_at(&mut self, version: &str, port: u16) {
        let Some(socket) = &self.socket else { return };
        if self.asked.is_none_or(|a| a.elapsed() > BEAT) {
            self.asked = Some(Instant::now());
            let mut call = CALL.to_vec();
            call.resize(REPLY + 1, 0);
            let near = own_ip().map(|ip| Ipv4Addr::from(u32::from(ip) | 255));
            for to in [Some(Ipv4Addr::BROADCAST), near, Some(Ipv4Addr::LOCALHOST)].into_iter().flatten() {
                let _ = socket.send_to(&call, (to, port));
            }
        }
        let mut data = [0; REPLY + 1];
        for _ in 0..32 {
            match socket.recv_from(&mut data) {
                Ok((REPLY, from)) if data[..7] == HELLO[..7] => {
                    let stamp = u64::from_le_bytes(data[CARD + 2..REPLY].try_into().unwrap());
                    let own = card(version, "");
                    let new = Found {
                        address: from.ip().to_string(),
                        name: name_on(&data[..CARD]),
                        people: data[CARD],
                        places: data[CARD + 1],
                        same: data[..8 + VERSION] == own[..8 + VERSION],
                        stamp,
                        seen: Instant::now(),
                    };
                    if let Some(old) = self.found.iter_mut().find(|f| f.stamp == stamp) {
                        *old = Found { address: std::mem::take(&mut old.address), ..new };
                    } else if self.found.len() < MOST_FOUND {
                        self.found.push(new);
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                _ => {}
            }
        }
        self.found.retain(|f| f.seen.elapsed() < FORGET);
    }
}

pub type Joined = Result<(Line, Table, u8), String>;

pub fn join(address: &str, version: &'static str, name: &str) -> Receiver<Joined> {
    let (tell, answer) = channel();
    let (address, name) = (address.trim().to_string(), name.to_string());
    std::thread::spawn(move || {
        let _ = tell.send(enter(&address, version, &name));
    });
    answer
}

pub fn enter(address: &str, version: &str, name: &str) -> Joined {
    let full = if address.contains(':') { address.to_string() } else { format!("{address}:{PORT}") };
    let to: SocketAddr = full.to_socket_addrs().ok().and_then(|mut a| a.next()).ok_or("That address doesn't look right")?;
    let mut stream = TcpStream::connect_timeout(&to, PATIENCE).map_err(|_| "No game found at that address")?;
    meet(&mut stream, version, name)?;
    let line = Line::new(stream).map_err(|_| "The connection was lost")?;
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        match line.receive.recv_timeout(PATIENCE) {
            Ok(Message::Table(table, seat)) if seat > 0 && table.person(seat as usize) => return Ok((line, table, seat)),
            Ok(Message::Sorry(why)) => return Err(sorry(why).into()),
            Ok(Message::Ping(_)) => {}
            Ok(_) => return Err("That game can't be joined".into()),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
        }
    }
    Err("The connection was lost".into())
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
mod tests {
    use super::*;

    #[test]
    fn a_game_on_the_network_is_found() {
        let door = Door::at(0, 77, true).unwrap();
        let port = door.ear.as_ref().unwrap().local_addr().unwrap().port();
        let mut search = Search::new();
        for _ in 0..50 {
            search.look_at("1.0", port);
            door.answer("1.0", "Sam", 2, 4);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(search.found.len(), 1);
        let f = &search.found[0];
        assert_eq!((f.name.as_str(), f.address.as_str(), f.people, f.places, f.same), ("Sam", "127.0.0.1", 2, 4, true));
        search.look_at("1.1", port);
        search.asked = None;
        for _ in 0..20 {
            search.look_at("1.1", port);
            door.answer("1.0", "Sam", 2, 4);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!search.found[0].same);
        search.found[0].seen -= FORGET * 2;
        search.look_at("1.1", port);
        assert!(search.found.is_empty());
    }

    #[test]
    fn other_versions_are_told_why() {
        let mut door = Door::at(0, 1, true).unwrap();
        let to = format!("127.0.0.1:{}", door.port());
        let guest = std::thread::spawn(move || enter(&to, "1.1", "Sam").err());
        while !guest.is_finished() {
            assert!(door.knock("1.0", "Host").is_none());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(guest.join().unwrap().unwrap().contains("same version"));
    }

    #[test]
    fn names_fit_on_the_card() {
        for name in ["", "Sam", "\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}\u{4e16}\u{754c}"] {
            let card = card("0.7.0-pre-alpha", name);
            assert_eq!((card.len(), name_on(&card).as_str()), (CARD, name));
        }
    }
}
