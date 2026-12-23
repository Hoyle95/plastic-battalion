use sim::{Act, Order};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::ops::RangeInclusive;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel, sync_channel};
use std::time::{Duration, Instant};

pub const PORT: u16 = 24680;
const DELAYS: RangeInclusive<u32> = 2..=8;
const HELLO: &[u8; 8] = b"PLASTIC7";
const LARGEST: usize = 1 << 18;
const MOST_ORDERS: usize = 64;
const AHEAD: usize = 64;
const PINGS: usize = 6;
const SLACK: u128 = 35;
const PATIENCE: Duration = Duration::from_secs(8);
const LATE: Duration = Duration::from_millis(700);
const GONE: Duration = Duration::from_secs(20);
const ASK: Duration = Duration::from_secs(30);
const REMIND: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    pub seed: u64,
    pub plastic: i32,
    pub most: u32,
}

impl Match {
    fn fair(&self) -> bool {
        (0..=20000).contains(&self.plastic) && (10..=sim::CAP as u32).contains(&self.most)
    }
}

#[derive(Default)]
pub struct Turn {
    pub tick: u32,
    pub check: Option<(u32, u64)>,
    pub orders: Vec<Order>,
}

fn number(out: &mut Vec<u8>, mut v: u32) {
    while v > 127 {
        out.push(v as u8 | 128);
        v >>= 7;
    }
    out.push(v as u8);
}

fn signed(out: &mut Vec<u8>, v: i32) {
    number(out, (v << 1 ^ v >> 31) as u32);
}

pub fn encode(turn: &Turn) -> Vec<u8> {
    let mut out = vec![0; 4];
    number(&mut out, turn.tick);
    number(&mut out, turn.orders.len() as u32 * 2 + turn.check.is_some() as u32);
    if let Some((at, sum)) = turn.check {
        number(&mut out, at);
        out.extend(sum.to_le_bytes());
    }
    for order in &turn.orders {
        let (kind, x, z, what) = match order.act {
            Act::Halt => (0, 0, 0, 0),
            Act::March { x, z } => (1, x, z, 0),
            Act::Hunt { x, z } => (2, x, z, 0),
            Act::Build { make, x, z } => (3, x, z, make as u16),
            Act::Train { site, pick } => (4, pick as i32, 0, site),
            Act::Cancel { site } => (5, 0, 0, site),
            Act::Rally { site, x, z } => (6, x, z, site),
            Act::Gather { pile } => (7, 0, 0, pile),
            Act::Work { site } => (8, 0, 0, site),
            Act::Upgrade { site } => (9, 0, 0, site),
            Act::Duty { what } => (10, 0, 0, what as u16),
        };
        out.push(kind);
        signed(&mut out, x);
        signed(&mut out, z);
        number(&mut out, what as u32);
        let mut units = order.units.clone();
        units.sort_unstable();
        units.dedup();
        number(&mut out, units.len() as u32);
        let mut next = 0;
        for u in units {
            number(&mut out, u as u32 - next);
            next = u as u32 + 1;
        }
    }
    let size = out.len() as u32 - 4;
    out[..4].copy_from_slice(&size.to_le_bytes());
    out
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    fn number(&mut self) -> Option<u32> {
        let mut v = 0u64;
        for shift in (0..35).step_by(7) {
            let [byte] = self.take()?;
            v |= ((byte & 127) as u64) << shift;
            if byte < 128 {
                return v.try_into().ok();
            }
        }
        None
    }

    fn signed(&mut self) -> Option<i32> {
        self.number().map(|v| (v >> 1) as i32 ^ -((v & 1) as i32))
    }
}

pub fn decode(data: &[u8], army: u8) -> Option<Turn> {
    let mut r = Reader(data);
    let tick = r.number()?;
    let head = r.number()?;
    let count = head as usize / 2;
    let check = if head & 1 == 1 { Some((r.number()?, u64::from_le_bytes(r.take()?))) } else { None };
    if count > MOST_ORDERS {
        return None;
    }
    let mut orders = Vec::with_capacity(count);
    for _ in 0..count {
        let [kind] = r.take()?;
        let (x, z) = (r.signed()?, r.signed()?);
        let what = u16::try_from(r.number()?).ok()?;
        let act = match kind {
            0 => Act::Halt,
            1 => Act::March { x, z },
            2 => Act::Hunt { x, z },
            3 => Act::Build { make: u8::try_from(what).ok()?, x, z },
            4 => Act::Train { site: what, pick: u8::try_from(x).ok()? },
            5 => Act::Cancel { site: what },
            6 => Act::Rally { site: what, x, z },
            7 => Act::Gather { pile: what },
            8 => Act::Work { site: what },
            9 => Act::Upgrade { site: what },
            10 => Act::Duty { what: u8::try_from(what).ok()? },
            _ => return None,
        };
        let size = r.number()? as usize;
        if size > sim::MAX_UNITS {
            return None;
        }
        let mut units = Vec::with_capacity(size);
        let mut next = 0;
        for _ in 0..size {
            let u = r.number()?.checked_add(next)?;
            units.push(u16::try_from(u).ok()?);
            next = u + 1;
        }
        orders.push(Order { army, units, act });
    }
    r.0.is_empty().then_some(Turn { tick, check, orders })
}

enum Message {
    Turn(Turn),
    Pause(bool),
}

pub struct Link {
    pub side: u8,
    delay: u32,
    heard: Instant,
    send: Sender<Vec<u8>>,
    receive: Receiver<Message>,
    votes: [bool; 2],
    told: Instant,
    mine: VecDeque<Turn>,
    theirs: VecDeque<Turn>,
    sums: VecDeque<(u32, u64)>,
    checks: Vec<(u32, u64)>,
    pub trouble: Option<&'static str>,
}

fn start(stream: TcpStream, side: u8, delay: u32) -> std::io::Result<Link> {
    stream.set_read_timeout(None)?;
    let (send, outgoing) = channel::<Vec<u8>>();
    let (deliver, receive) = sync_channel(AHEAD);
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
        let mut size = [0; 4];
        let mut data = Vec::new();
        while reader.read_exact(&mut size).is_ok() {
            let size = u32::from_le_bytes(size) as usize;
            if size > LARGEST {
                break;
            }
            data.resize(size, 0);
            if reader.read_exact(&mut data).is_err() {
                break;
            }
            let message = match data[..] {
                [vote] => Some(Message::Pause(vote == 1)),
                _ => decode(&data, 1 - side).map(Message::Turn),
            };
            let Some(message) = message else { break };
            if deliver.send(message).is_err() {
                break;
            }
        }
        let _ = reader.shutdown(std::net::Shutdown::Both);
    });
    let empty = || (0..delay).map(|tick| Turn { tick, ..Default::default() }).collect();
    Ok(Link { side, delay, heard: Instant::now(), send, receive, votes: [false; 2], told: Instant::now(), mine: empty(), theirs: empty(), sums: VecDeque::new(), checks: Vec::new(), trouble: None })
}

impl Link {
    pub fn plan(&mut self, tick: u32, mut orders: Vec<Order>, check: Option<(u32, u64)>) {
        orders.truncate(MOST_ORDERS);
        if let Some(sum) = check {
            self.sums.push_back(sum);
            if self.sums.len() > 64 {
                self.sums.pop_front();
            }
        }
        let turn = Turn { tick: tick + self.delay, check, orders };
        if self.send.send(encode(&turn)).is_err() {
            self.trouble = Some("Your friend has left the battle");
        }
        self.mine.push_back(turn);
    }

    pub fn late(&self) -> bool {
        !self.paused() && self.theirs.is_empty() && self.heard.elapsed() > LATE
    }

    pub fn votes(&self) -> [bool; 2] {
        self.votes
    }

    pub fn paused(&self) -> bool {
        self.votes == [true; 2] && self.trouble.is_none()
    }

    pub fn vote(&mut self) {
        self.votes = if self.paused() { [false; 2] } else { [!self.votes[0], self.votes[1]] };
        self.tell();
    }

    fn tell(&mut self) {
        self.told = Instant::now();
        let _ = self.send.send(vec![1, 0, 0, 0, self.votes[0] as u8]);
    }

    pub fn listen(&mut self) {
        loop {
            match self.receive.try_recv() {
                Ok(message) => {
                    self.heard = Instant::now();
                    match message {
                        Message::Turn(turn) => {
                            self.checks.extend(turn.check);
                            self.theirs.push_back(turn);
                        }
                        Message::Pause(false) if self.paused() => {
                            self.votes = [false; 2];
                            self.tell();
                        }
                        Message::Pause(vote) => self.votes[1] = vote,
                    }
                }
                Err(TryRecvError::Empty) => {
                    if self.theirs.is_empty() && self.heard.elapsed() > GONE {
                        self.trouble = Some("Your friend's game stopped answering, so the battle has ended");
                    }
                    break;
                }
                Err(TryRecvError::Disconnected) => {
                    if self.theirs.is_empty() {
                        self.trouble = Some("Your friend has left the battle");
                    }
                    break;
                }
            }
        }
        if self.paused() && self.told.elapsed() > REMIND {
            self.tell();
        } else if self.votes == [true, false] && self.told.elapsed() > ASK {
            self.vote();
        }
    }

    pub fn orders(&mut self, tick: u32) -> Option<Vec<Order>> {
        self.listen();
        if self.paused() {
            return None;
        }
        let sums = &self.sums;
        let mut differ = false;
        self.checks.retain(|(at, sum)| match sums.iter().find(|s| s.0 == *at) {
            Some(own) => {
                differ |= own.1 != *sum;
                false
            }
            None => true,
        });
        if differ || self.checks.len() > AHEAD {
            self.trouble = Some("The two games stopped matching, so the battle has ended");
        }
        if self.theirs.front()?.tick != tick || self.mine.front()?.tick != tick {
            self.trouble = Some("The two games lost step, so the battle has ended");
            return None;
        }
        let (mine, theirs) = (self.mine.pop_front()?, self.theirs.pop_front()?);
        let (mut first, second) = if self.side == 0 { (mine.orders, theirs.orders) } else { (theirs.orders, mine.orders) };
        first.extend(second);
        Some(first)
    }
}

fn greeting(version: &str, game: Match) -> Vec<u8> {
    let mut out = HELLO.to_vec();
    let mut name = [0; 24];
    let size = version.len().min(24);
    name[..size].copy_from_slice(&version.as_bytes()[..size]);
    out.extend(name);
    out.extend(game.seed.to_le_bytes());
    out.extend(game.plastic.to_le_bytes());
    out.extend(game.most.to_le_bytes());
    out
}

fn pace(stream: &mut TcpStream, host: bool) -> std::io::Result<u32> {
    let mut byte = [0];
    if !host {
        for _ in 0..PINGS {
            stream.read_exact(&mut byte)?;
            stream.write_all(&byte)?;
        }
        stream.read_exact(&mut byte)?;
        return Ok(byte[0] as u32);
    }
    let mut slowest = 0;
    for _ in 0..PINGS {
        let sent = Instant::now();
        stream.write_all(&byte)?;
        stream.read_exact(&mut byte)?;
        slowest = slowest.max(sent.elapsed().as_millis());
    }
    let delay = delay(slowest);
    stream.write_all(&[delay as u8])?;
    Ok(delay)
}

fn delay(there_and_back: u128) -> u32 {
    let ticks = (there_and_back / 2 + SLACK).div_ceil(1000 / sim::TICKS_PER_SECOND as u128);
    (ticks as u32 + 1).clamp(*DELAYS.start(), *DELAYS.end())
}

fn meet(stream: &mut TcpStream, version: &str, game: Match) -> Result<Match, String> {
    let lost = |_| "The connection was lost".to_string();
    stream.set_nonblocking(false).map_err(lost)?;
    stream.set_nodelay(true).map_err(lost)?;
    stream.set_read_timeout(Some(PATIENCE)).map_err(lost)?;
    stream.write_all(&greeting(version, game)).map_err(lost)?;
    let mut theirs = [0; 48];
    stream.read_exact(&mut theirs).map_err(lost)?;
    if theirs[..8] != HELLO[..] {
        return Err("That isn't a Plastic Battalion game".into());
    }
    if theirs[8..32] != greeting(version, game)[8..32] {
        return Err("You both need the same version of the game".into());
    }
    let seed = u64::from_le_bytes(theirs[32..40].try_into().unwrap());
    let plastic = i32::from_le_bytes(theirs[40..44].try_into().unwrap());
    let most = u32::from_le_bytes(theirs[44..].try_into().unwrap());
    Ok(Match { seed, plastic, most })
}

pub struct Host {
    listener: TcpListener,
    pub game: Match,
    greet: Option<Receiver<Option<Link>>>,
}

impl Host {
    pub fn new(game: Match, private: bool) -> Result<Host, String> {
        let listener = TcpListener::bind((if private { "127.0.0.1" } else { "0.0.0.0" }, PORT)).map_err(|e| format!("Could not host: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        Ok(Host { listener, game, greet: None })
    }

    pub fn poll(&mut self, version: &'static str) -> Option<(Link, Match)> {
        if let Some(greet) = &self.greet {
            match greet.try_recv() {
                Ok(Some(link)) => return Some((link, self.game)),
                Err(TryRecvError::Empty) => return None,
                _ => self.greet = None,
            }
        }
        if let Ok((mut stream, _)) = self.listener.accept() {
            let (tell, greet) = channel();
            let game = self.game;
            std::thread::spawn(move || {
                let link = meet(&mut stream, version, game).ok().and_then(|_| pace(&mut stream, true).ok()).and_then(|delay| start(stream, 0, delay).ok());
                let _ = tell.send(link);
            });
            self.greet = Some(greet);
        }
        None
    }
}

pub fn join(address: &str, version: &'static str) -> Receiver<Result<(Link, Match), String>> {
    let (tell, answer) = channel();
    let address = address.trim().to_string();
    std::thread::spawn(move || {
        let attempt = || {
            let full = if address.contains(':') { address.clone() } else { format!("{address}:{PORT}") };
            let to: SocketAddr = full.to_socket_addrs().ok().and_then(|mut a| a.next()).ok_or("That address doesn't look right")?;
            let mut stream = TcpStream::connect_timeout(&to, PATIENCE).map_err(|_| "No game found at that address")?;
            let game = meet(&mut stream, version, Match { seed: 0, plastic: 0, most: 0 })?;
            if !game.fair() {
                return Err("That game can't be joined".to_string());
            }
            let delay = pace(&mut stream, false).map_err(|_| "The connection was lost")?;
            if !DELAYS.contains(&delay) {
                return Err("That game can't be joined".to_string());
            }
            let link = start(stream, 1, delay).map_err(|_| "The connection was lost")?;
            Ok((link, game))
        };
        let _ = tell.send(attempt());
    });
    answer
}

pub fn own_address() -> String {
    let find = || {
        let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
        socket.connect(("192.0.2.1", 9)).ok()?;
        Some(socket.local_addr().ok()?.ip().to_string())
    };
    find().unwrap_or("this computer's address".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Turn {
        let orders = vec![
            Order { army: 1, units: vec![1, 2, 700], act: Act::March { x: -5000, z: 77 } },
            Order { army: 1, units: vec![], act: Act::Halt },
            Order { army: 1, units: vec![], act: Act::Build { make: 2, x: -9, z: 8 } },
            Order { army: 1, units: vec![], act: Act::Train { site: 4, pick: 2 } },
            Order { army: 1, units: vec![], act: Act::Upgrade { site: 3 } },
            Order { army: 1, units: vec![5], act: Act::Duty { what: 2 } },
            Order { army: 1, units: vec![], act: Act::Cancel { site: 5 } },
            Order { army: 1, units: vec![], act: Act::Rally { site: 6, x: 1, z: -2 } },
            Order { army: 1, units: vec![3], act: Act::Gather { pile: 7 } },
            Order { army: 1, units: vec![3, 4], act: Act::Work { site: 8 } },
        ];
        Turn { tick: 9, check: Some((6, 0xDEAD_BEEF_0123)), orders }
    }

    #[test]
    fn turns_survive_the_trip() {
        let data = encode(&sample());
        let turn = decode(&data[4..], 1).unwrap();
        assert_eq!((turn.tick, turn.check, turn.orders.len()), (9, Some((6, 0xDEAD_BEEF_0123)), 10));
        assert_eq!(encode(&turn), data);
    }

    fn pair() -> (Link, Link) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let guest = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        (start(listener.accept().unwrap().0, 0, 3).unwrap(), start(guest, 1, 3).unwrap())
    }

    fn wait(link: &mut Link, tick: u32) -> Option<Vec<Order>> {
        for _ in 0..200 {
            if let Some(orders) = link.orders(tick) {
                return Some(orders);
            }
            if link.trouble.is_some() {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    fn play(wrong: bool) -> (Link, Link) {
        let (mut a, mut b) = pair();
        for tick in 0..30 {
            let check = (tick % 10 == 5).then_some((tick - 5, tick as u64));
            let other = check.map(|(t, s)| (t, s + (wrong && tick == 15) as u64));
            let order = |army| vec![Order { army, units: vec![tick as u16], act: Act::Halt }];
            a.plan(tick, order(0), check);
            b.plan(tick, order(1), other);
            let (one, two) = (wait(&mut a, tick), wait(&mut b, tick));
            if a.trouble.is_some() || b.trouble.is_some() {
                break;
            }
            let armies = |o: Option<Vec<Order>>| o.unwrap().iter().map(|o| (o.army, o.units.clone())).collect::<Vec<_>>();
            let one = armies(one);
            assert_eq!(one, armies(two));
            assert_eq!(one.len(), if tick < 3 { 0 } else { 2 });
        }
        (a, b)
    }

    #[test]
    fn both_sides_get_the_same_orders() {
        let (a, b) = play(false);
        assert!(a.trouble.is_none() && b.trouble.is_none());
    }

    #[test]
    fn a_mismatch_is_noticed() {
        let (a, b) = play(true);
        assert!(a.trouble.or(b.trouble).unwrap().contains("stopped matching"));
    }

    #[test]
    fn leaving_is_noticed() {
        let (mut a, b) = play(false);
        drop(b);
        for tick in 30..40 {
            a.plan(tick, Vec::new(), None);
            wait(&mut a, tick);
        }
        assert!(a.trouble.unwrap().contains("left"));
    }

    #[test]
    fn a_silent_friend_is_not_waited_for_forever() {
        let (mut a, _b) = pair();
        assert!((0..3).all(|tick| a.orders(tick).is_none() || !a.late()));
        a.heard -= LATE * 2;
        assert!(a.late() && a.orders(3).is_none() && a.trouble.is_none());
        a.heard -= GONE;
        assert!(a.orders(3).is_none() && a.trouble.unwrap().contains("stopped answering"));
    }

    fn settle(a: &mut Link, b: &mut Link) {
        for _ in 0..4 {
            std::thread::sleep(Duration::from_millis(20));
            a.listen();
            b.listen();
        }
    }

    #[test]
    fn both_have_to_agree_to_a_pause() {
        let (mut a, mut b) = pair();
        a.vote();
        settle(&mut a, &mut b);
        assert!(!a.paused() && !b.paused() && b.votes() == [false, true]);
        assert!(a.orders(0).is_some() && b.orders(0).is_some());
        b.vote();
        settle(&mut a, &mut b);
        assert!(a.paused() && b.paused() && a.orders(1).is_none() && b.orders(1).is_none());
        a.heard -= LATE * 2;
        assert!(!a.late());
        b.vote();
        settle(&mut a, &mut b);
        assert!(a.votes() == [false; 2] && b.votes() == [false; 2]);
        assert!(a.orders(1).is_some() && b.orders(1).is_some());
    }

    #[test]
    fn a_pause_nobody_answers_is_dropped() {
        let (mut a, mut b) = pair();
        a.vote();
        settle(&mut a, &mut b);
        a.told -= ASK * 2;
        settle(&mut a, &mut b);
        assert!(a.votes() == [false; 2] && b.votes() == [false; 2]);
    }

    #[test]
    fn a_frozen_friend_is_noticed_in_a_pause() {
        let (mut a, mut b) = pair();
        a.vote();
        b.vote();
        settle(&mut a, &mut b);
        assert!(a.paused());
        a.theirs.clear();
        a.heard -= GONE * 2;
        a.listen();
        assert!(!a.paused() && a.trouble.is_some());
    }

    #[test]
    fn slow_connections_get_more_time() {
        assert_eq!([0, 20, 100, 300, 5000].map(delay), [2, 2, 3, 5, 8]);
    }

    #[test]
    fn a_big_order_is_small_to_send() {
        let order = |units: Vec<u16>| Turn { tick: 90000, check: None, orders: vec![Order { army: 0, units, act: Act::March { x: -120000, z: 90000 } }] };
        assert!(encode(&order((3000..3500).collect())).len() < 530);
        assert!(encode(&Turn { tick: 90000, ..Default::default() }).len() < 10);
        let mixed = encode(&order(vec![9, 2, 16383, 2]));
        assert_eq!(decode(&mixed[4..], 0).unwrap().orders[0].units, [2, 9, 16383]);
    }

    #[test]
    fn broken_turns_are_refused() {
        let data = encode(&sample());
        for size in 0..data.len() - 4 {
            assert!(decode(&data[4..4 + size], 1).is_none());
        }
        let mut random = 7u32;
        for _ in 0..20000 {
            let junk: Vec<u8> = (0..random % 90).map(|i| {
                random = random.wrapping_mul(1664525).wrapping_add(1013904223 + i);
                (random >> 24) as u8
            }).collect();
            decode(&junk, 0);
            random = random.wrapping_add(1);
        }
    }

    #[test]
    fn the_army_is_never_taken_from_the_message() {
        let data = encode(&sample());
        assert!(decode(&data[4..], 0).unwrap().orders.iter().all(|o| o.army == 0));
    }

    #[test]
    fn the_match_reaches_the_guest_and_odd_ones_are_refused() {
        for (game, fair) in [(Match { seed: 9, plastic: 1000, most: 200 }, true), (Match { seed: 9, plastic: -5, most: 200 }, false), (Match { seed: 9, plastic: 400, most: 90000 }, false)] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let answer = join(&listener.local_addr().unwrap().to_string(), "1");
            let mut stream = listener.accept().unwrap().0;
            meet(&mut stream, "1", game).unwrap();
            if fair {
                assert_eq!(pace(&mut stream, true).unwrap(), 2);
            }
            match answer.recv().unwrap() {
                Ok((_, got)) => assert!(fair && got == game),
                Err(e) => assert!(!fair && e.contains("can't be joined")),
            }
        }
    }
}
