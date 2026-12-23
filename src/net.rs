use sim::{Act, Order};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::Duration;

pub const PORT: u16 = 24680;
pub const DELAY: u32 = 3;
const HELLO: &[u8; 8] = b"PLASTIC5";
const LARGEST: usize = 1 << 20;
const MOST_ORDERS: usize = 64;
const PATIENCE: Duration = Duration::from_secs(8);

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

pub fn encode(turn: &Turn) -> Vec<u8> {
    let mut out = vec![0; 4];
    out.extend(turn.tick.to_le_bytes());
    let (at, sum) = turn.check.unwrap_or((u32::MAX, 0));
    out.extend(at.to_le_bytes());
    out.extend(sum.to_le_bytes());
    out.extend((turn.orders.len().min(MOST_ORDERS) as u16).to_le_bytes());
    for order in turn.orders.iter().take(MOST_ORDERS) {
        let (kind, x, z, what) = match order.act {
            Act::Halt => (0u8, 0, 0, 0),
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
        out.extend(x.to_le_bytes());
        out.extend(z.to_le_bytes());
        out.extend(what.to_le_bytes());
        out.extend((order.units.len() as u16).to_le_bytes());
        for u in &order.units {
            out.extend(u.to_le_bytes());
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
}

pub fn decode(data: &[u8], army: u8) -> Option<Turn> {
    let mut r = Reader(data);
    let tick = u32::from_le_bytes(r.take()?);
    let at = u32::from_le_bytes(r.take()?);
    let sum = u64::from_le_bytes(r.take()?);
    let count = u16::from_le_bytes(r.take()?) as usize;
    if count > MOST_ORDERS {
        return None;
    }
    let mut orders = Vec::with_capacity(count);
    for _ in 0..count {
        let [kind] = r.take()?;
        let x = i32::from_le_bytes(r.take()?);
        let z = i32::from_le_bytes(r.take()?);
        let what = u16::from_le_bytes(r.take()?);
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
        let size = u16::from_le_bytes(r.take()?) as usize;
        if size > sim::MAX_UNITS {
            return None;
        }
        let mut units = Vec::with_capacity(size);
        for _ in 0..size {
            units.push(u16::from_le_bytes(r.take()?));
        }
        orders.push(Order { army, units, act });
    }
    r.0.is_empty().then_some(Turn { tick, check: (at != u32::MAX).then_some((at, sum)), orders })
}

pub struct Link {
    pub side: u8,
    send: Sender<Vec<u8>>,
    receive: Receiver<Turn>,
    mine: VecDeque<Turn>,
    theirs: VecDeque<Turn>,
    sums: VecDeque<(u32, u64)>,
    checks: Vec<(u32, u64)>,
    pub trouble: Option<&'static str>,
}

fn start(stream: TcpStream, side: u8) -> std::io::Result<Link> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(None)?;
    let (send, outgoing) = channel::<Vec<u8>>();
    let (deliver, receive) = channel();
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
            let Some(turn) = decode(&data, 1 - side) else { break };
            if deliver.send(turn).is_err() {
                break;
            }
        }
        let _ = reader.shutdown(std::net::Shutdown::Both);
    });
    let empty = || (0..DELAY).map(|tick| Turn { tick, ..Default::default() }).collect();
    Ok(Link { side, send, receive, mine: empty(), theirs: empty(), sums: VecDeque::new(), checks: Vec::new(), trouble: None })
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
        let turn = Turn { tick: tick + DELAY, check, orders };
        if self.send.send(encode(&turn)).is_err() {
            self.trouble = Some("Your friend has left the battle");
        }
        self.mine.push_back(turn);
    }

    pub fn orders(&mut self, tick: u32) -> Option<Vec<Order>> {
        loop {
            match self.receive.try_recv() {
                Ok(turn) => {
                    self.checks.extend(turn.check);
                    self.theirs.push_back(turn);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if self.theirs.is_empty() {
                        self.trouble = Some("Your friend has left the battle");
                    }
                    break;
                }
            }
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
        if differ {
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

fn meet(stream: &mut TcpStream, version: &str, game: Match) -> Result<Match, String> {
    let lost = |_| "The connection was lost".to_string();
    stream.set_nonblocking(false).map_err(lost)?;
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
                let link = meet(&mut stream, version, game).ok().and_then(|_| start(stream, 0).ok());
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
            let link = start(stream, 1).map_err(|_| "The connection was lost")?;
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
        (start(listener.accept().unwrap().0, 0).unwrap(), start(guest, 1).unwrap())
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
            assert_eq!(one.len(), if tick < DELAY { 0 } else { 2 });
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
            match answer.recv().unwrap() {
                Ok((_, got)) => assert!(fair && got == game),
                Err(e) => assert!(!fair && e.contains("can't be joined")),
            }
        }
    }
}
