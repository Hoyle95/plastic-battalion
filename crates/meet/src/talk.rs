use crate::{LONGEST_LOBBY, LONGEST_PASSWORD, LONGEST_VERSION, tidy};
use std::net::{Ipv4Addr, SocketAddrV4};

pub const MARK: &[u8; 4] = b"PBM1";
pub const RELAY: u8 = 0xD6;
pub const RELAY_HEAD: usize = 9;
pub const LARGEST: usize = 1200;

pub const UP: u8 = 0;
pub const TAKEN: u8 = 1;
pub const RUDE: u8 = 2;
pub const BUSY: u8 = 3;
pub const ABSENT: u8 = 4;
pub const LOCKED: u8 = 5;
pub const FULL: u8 = 6;
pub const STARTED: u8 = 7;
pub const OTHER: u8 = 8;
pub const TOO_MANY: u8 = 9;

#[derive(Clone, PartialEq, Debug)]
pub struct Notice {
    pub key: u64,
    pub games: u8,
    pub version: String,
    pub name: String,
    pub password: String,
    pub listed: bool,
    pub started: bool,
    pub people: u8,
    pub places: u8,
    pub near: Option<SocketAddrV4>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Open(Notice),
    Close(u64),
    List(String),
    Knock { nonce: u64, version: String, name: String, password: String, near: Option<SocketAddrV4> },
    Newest,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Listed {
    pub name: String,
    pub version: String,
    pub locked: bool,
    pub started: bool,
    pub people: u8,
    pub places: u8,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Tell {
    Cookie(u64),
    Opened(u64, u8),
    List(u8, Vec<Listed>),
    Meet { nonce: u64, pass: u64, to: SocketAddrV4, near: Option<SocketAddrV4> },
    Sorry(u64, u8),
    Guest { pass: u64, to: SocketAddrV4, near: Option<SocketAddrV4> },
    Newest(String),
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }

    fn long(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }

    fn text(&mut self, most: usize) -> Option<String> {
        let size = self.byte()? as usize;
        if size > self.0.len() || size > most * 4 {
            return None;
        }
        let (text, rest) = self.0.split_at(size);
        self.0 = rest;
        let text = std::str::from_utf8(text).ok()?;
        (text.chars().count() <= most && !text.chars().any(char::is_control)).then(|| text.to_string())
    }

    fn place(&mut self) -> Option<SocketAddrV4> {
        let ip = Ipv4Addr::from(self.take::<4>()?);
        Some(SocketAddrV4::new(ip, u16::from_le_bytes(self.take()?)))
    }

    fn near(&mut self) -> Option<Option<SocketAddrV4>> {
        self.place().map(|p| Some(p).filter(|p| p.port() > 0))
    }
}

fn text(out: &mut Vec<u8>, text: &str, most: usize) {
    let text: String = text.chars().take(most).collect();
    out.push(text.len() as u8);
    out.extend(text.as_bytes());
}

fn place(out: &mut Vec<u8>, at: SocketAddrV4) {
    out.extend(at.ip().octets());
    out.extend(at.port().to_le_bytes());
}

fn near(out: &mut Vec<u8>, at: Option<SocketAddrV4>) {
    place(out, at.unwrap_or(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)));
}

fn start(kind: u8) -> Vec<u8> {
    let mut out = MARK.to_vec();
    out.push(kind);
    out
}

impl Ask {
    pub fn encode(&self, cookie: u64) -> Vec<u8> {
        let kind = match self {
            Ask::Open(_) => 1,
            Ask::Close(_) => 2,
            Ask::List(_) => 3,
            Ask::Knock { .. } => 4,
            Ask::Newest => 5,
        };
        let mut out = start(kind);
        out.extend(cookie.to_le_bytes());
        match self {
            Ask::Open(n) => {
                out.extend(n.key.to_le_bytes());
                text(&mut out, &n.version, LONGEST_VERSION);
                text(&mut out, &n.name, LONGEST_LOBBY);
                text(&mut out, &n.password, LONGEST_PASSWORD);
                out.extend([n.listed as u8 | (n.started as u8) << 1 | n.games << 2, n.people, n.places]);
                near(&mut out, n.near);
            }
            Ask::Close(key) => out.extend(key.to_le_bytes()),
            Ask::List(version) => text(&mut out, version, LONGEST_VERSION),
            Ask::Knock { nonce, version, name, password, near: at } => {
                out.extend(nonce.to_le_bytes());
                text(&mut out, version, LONGEST_VERSION);
                text(&mut out, name, LONGEST_LOBBY);
                text(&mut out, password, LONGEST_PASSWORD);
                near(&mut out, *at);
            }
            Ask::Newest => {}
        }
        out
    }

    pub fn decode(data: &[u8]) -> Option<(Ask, u64)> {
        let mut r = Reader(data.strip_prefix(MARK)?);
        let kind = r.byte()?;
        let cookie = r.long()?;
        let ask = match kind {
            1 => {
                let key = r.long()?;
                let [version, name, password] = [r.text(LONGEST_VERSION)?, r.text(LONGEST_LOBBY)?, r.text(LONGEST_PASSWORD)?];
                let [flags, people, places] = r.take()?;
                Ask::Open(Notice { key, games: flags >> 2, version, name, password, listed: flags & 1 == 1, started: flags & 2 == 2, people, places, near: r.near()? })
            }
            2 => Ask::Close(r.long()?),
            3 => Ask::List(r.text(LONGEST_VERSION)?),
            4 => Ask::Knock { nonce: r.long()?, version: r.text(LONGEST_VERSION)?, name: r.text(LONGEST_LOBBY)?, password: r.text(LONGEST_PASSWORD)?, near: r.near()? },
            5 => Ask::Newest,
            _ => return None,
        };
        r.0.is_empty().then_some((ask, cookie))
    }
}

impl Tell {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Tell::Cookie(cookie) => {
                let mut out = start(65);
                out.extend(cookie.to_le_bytes());
                out
            }
            Tell::Opened(key, how) => {
                let mut out = start(66);
                out.extend(key.to_le_bytes());
                out.push(*how);
                out
            }
            Tell::List(page, lobbies) => {
                let mut out = start(71);
                out.extend([*page, lobbies.len() as u8]);
                for l in lobbies {
                    text(&mut out, &l.name, LONGEST_LOBBY);
                    text(&mut out, &l.version, LONGEST_VERSION);
                    out.extend([l.locked as u8 | (l.started as u8) << 1, l.people, l.places]);
                }
                out
            }
            Tell::Meet { nonce, pass, to, near: at } => {
                let mut out = start(68);
                out.extend(nonce.to_le_bytes());
                out.extend(pass.to_le_bytes());
                place(&mut out, *to);
                near(&mut out, *at);
                out
            }
            Tell::Sorry(nonce, why) => {
                let mut out = start(69);
                out.extend(nonce.to_le_bytes());
                out.push(*why);
                out
            }
            Tell::Guest { pass, to, near: at } => {
                let mut out = start(70);
                out.extend(pass.to_le_bytes());
                place(&mut out, *to);
                near(&mut out, *at);
                out
            }
            Tell::Newest(version) => {
                let mut out = start(72);
                text(&mut out, version, LONGEST_VERSION);
                out
            }
        }
    }

    pub fn decode(data: &[u8]) -> Option<Tell> {
        let mut r = Reader(data.strip_prefix(MARK)?);
        let tell = match r.byte()? {
            65 => Tell::Cookie(r.long()?),
            66 => Tell::Opened(r.long()?, r.byte()?),
            71 => {
                let [page, count] = r.take()?;
                let mut lobbies = Vec::new();
                for _ in 0..count {
                    let name = tidy(&r.text(LONGEST_LOBBY)?, LONGEST_LOBBY);
                    let version = r.text(LONGEST_VERSION)?;
                    let [flags, people, places] = r.take()?;
                    lobbies.push(Listed { name, version, locked: flags & 1 == 1, started: flags & 2 == 2, people, places });
                }
                Tell::List(page, lobbies)
            }
            68 => Tell::Meet { nonce: r.long()?, pass: r.long()?, to: r.place()?, near: r.near()? },
            69 => Tell::Sorry(r.long()?, r.byte()?),
            70 => Tell::Guest { pass: r.long()?, to: r.place()?, near: r.near()? },
            72 => Tell::Newest(r.text(LONGEST_VERSION)?),
            _ => return None,
        };
        r.0.is_empty().then_some(tell)
    }
}

pub fn wrap(pass: u64, inner: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(RELAY_HEAD + inner.len());
    out.push(RELAY);
    out.extend(pass.to_le_bytes());
    out.extend(inner);
    out
}

pub fn unwrap(data: &[u8]) -> Option<(u64, &[u8])> {
    let (pass, inner) = data.strip_prefix(&[RELAY])?.split_first_chunk::<8>()?;
    Some((u64::from_le_bytes(*pass), inner))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(n: u8) -> SocketAddrV4 {
        SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, n), 4000 + n as u16)
    }

    #[test]
    fn messages_survive_the_trip() {
        let notice = Notice { key: 7, games: 63, version: "1.0".into(), name: "Zoë's table".into(), password: "x".into(), listed: true, started: false, people: 1, places: 3, near: Some(at(1)) };
        let asks = [
            Ask::Open(notice.clone()),
            Ask::Open(Notice { near: None, listed: false, started: true, ..notice }),
            Ask::Close(9),
            Ask::List("1.0".into()),
            Ask::Knock { nonce: 3, version: "1.0".into(), name: "a".into(), password: String::new(), near: Some(at(2)) },
            Ask::Newest,
        ];
        let tells = [
            Tell::Cookie(5),
            Tell::Opened(7, TAKEN),
            Tell::List(2, vec![Listed { name: "Zoë".into(), version: "1.0+ab".into(), locked: true, started: true, people: 1, places: 4 }; 3]),
            Tell::Meet { nonce: 1, pass: 2, to: at(3), near: None },
            Tell::Sorry(4, LOCKED),
            Tell::Guest { pass: 8, to: at(4), near: Some(at(5)) },
            Tell::Newest("1.0-beta".into()),
        ];
        for ask in asks {
            let data = ask.encode(77);
            assert_eq!(Ask::decode(&data), Some((ask, 77)));
            (0..data.len()).for_each(|n| assert!(Ask::decode(&data[..n]).is_none()));
        }
        for tell in tells {
            let data = tell.encode();
            assert_eq!(Tell::decode(&data), Some(tell));
            (0..data.len()).for_each(|n| assert!(Tell::decode(&data[..n]).is_none()));
        }
        assert_eq!(unwrap(&wrap(6, b"hi")), Some((6, &b"hi"[..])));
    }
}
