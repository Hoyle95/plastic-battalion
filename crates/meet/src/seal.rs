use crate::talk::{Ask, MARK, OUTDATED, Tell};
use snow::{Builder, HandshakeState, StatelessTransportState};
use std::collections::VecDeque;

const PATTERN: &str = "Noise_NK_25519_ChaChaPoly_BLAKE2s";
const SERVICE: &[u8] = b"Plastic Battalion service 2";
const GAME: &[u8] = b"Plastic Battalion game 2";
const CALLS: usize = 6;
const WINDOW: u64 = 64;
const COOKIE: u8 = b'C';
const SEALED: u8 = b'S';

pub const EXTRA: usize = 48;
pub const TAG: usize = 16;

pub type Public = [u8; 32];

pub struct Key {
    secret: Public,
    pub public: Public,
}

fn builder<'a>(purpose: &'a [u8]) -> Builder<'a> {
    Builder::new(PATTERN.parse().unwrap()).prologue(purpose).unwrap()
}

impl Key {
    pub fn fresh() -> Key {
        let pair = builder(GAME).generate_keypair().unwrap();
        Key { secret: pair.private.try_into().unwrap(), public: pair.public.try_into().unwrap() }
    }

    pub fn write(&self) -> String {
        format!("{} {}\n", hex(&self.secret), hex(&self.public))
    }

    pub fn read(text: &str) -> Option<Key> {
        let (secret, public) = text.trim().split_once(' ')?;
        let key = Key { secret: unhex(secret)?, public: unhex(public)? };
        let (_, hello) = call(&key.public, b"")?;
        answer(&key, &hello, b"").map(|_| key)
    }
}

pub fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(text: &str) -> Option<Public> {
    let mut out = [0; 32];
    if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

pub struct Seal {
    state: StatelessTransportState,
    sent: u64,
    next: u64,
    seen: u64,
}

impl Seal {
    fn new(state: HandshakeState) -> Option<Seal> {
        Some(Seal { state: state.into_stateless_transport_mode().ok()?, sent: 0, next: 0, seen: 0 })
    }

    pub fn close(&mut self, data: &[u8]) -> Vec<u8> {
        let mut out = vec![0; 8 + data.len() + TAG];
        out[..8].copy_from_slice(&self.sent.to_le_bytes());
        self.state.write_message(self.sent, data, &mut out[8..]).unwrap();
        self.sent += 1;
        out
    }

    pub fn open(&mut self, data: &[u8]) -> Option<(Vec<u8>, bool)> {
        let (number, body) = data.split_first_chunk::<8>()?;
        let number = u64::from_le_bytes(*number);
        let after = number.checked_add(1).filter(|n| *n < u64::MAX)?;
        let age = self.next.checked_sub(after);
        if age.is_some_and(|a| a >= WINDOW || self.seen >> a & 1 == 1) {
            return None;
        }
        let mut out = vec![0; body.len()];
        let size = self.state.read_message(number, body, &mut out).ok()?;
        out.truncate(size);
        match age {
            Some(age) => self.seen |= 1 << age,
            None => {
                let ahead = after - self.next;
                self.seen = if ahead >= WINDOW { 1 } else { self.seen << ahead | 1 };
                self.next = after;
            }
        }
        Some((out, age.is_none()))
    }
}

fn begin(purpose: &[u8], theirs: &Public, data: &[u8]) -> Option<(HandshakeState, Vec<u8>)> {
    let mut state = builder(purpose).remote_public_key(theirs).ok()?.build_initiator().ok()?;
    let mut out = vec![0; EXTRA + data.len()];
    let size = state.write_message(data, &mut out).ok()?;
    out.truncate(size);
    Some((state, out))
}

fn hear(purpose: &[u8], key: &Key, hello: &[u8]) -> Option<(HandshakeState, Vec<u8>)> {
    let mut state = builder(purpose).local_private_key(&key.secret).ok()?.build_responder().ok()?;
    let mut said = vec![0; hello.len()];
    let size = state.read_message(hello, &mut said).ok()?;
    said.truncate(size);
    Some((state, said))
}

fn finish(mut state: HandshakeState, data: &[u8]) -> Option<(Seal, Vec<u8>)> {
    let mut out = vec![0; EXTRA + data.len()];
    let size = state.write_message(data, &mut out).ok()?;
    out.truncate(size);
    Some((Seal::new(state)?, out))
}

pub fn call(theirs: &Public, data: &[u8]) -> Option<(Calling, Vec<u8>)> {
    begin(GAME, theirs, data).map(|(state, out)| (Calling(state), out))
}

pub struct Calling(HandshakeState);

impl Calling {
    pub fn hear(&mut self, reply: &[u8]) -> Option<Vec<u8>> {
        let mut said = vec![0; reply.len()];
        let size = self.0.read_message(reply, &mut said).ok()?;
        said.truncate(size);
        Some(said)
    }

    pub fn seal(self) -> Option<Seal> {
        Seal::new(self.0)
    }
}

pub fn listen(key: &Key, hello: &[u8]) -> Option<(Listening, Vec<u8>)> {
    hear(GAME, key, hello).map(|(state, said)| (Listening(state), said))
}

pub struct Listening(HandshakeState);

impl Listening {
    pub fn answer(self, data: &[u8]) -> Option<(Seal, Vec<u8>)> {
        finish(self.0, data)
    }
}

fn answer(key: &Key, hello: &[u8], data: &[u8]) -> Option<(Seal, Vec<u8>)> {
    listen(key, hello)?.0.answer(data)
}

struct Asked {
    id: [u8; 8],
    calling: Option<Calling>,
    seal: Option<Seal>,
}

pub struct Desk {
    key: Public,
    cookie: u64,
    asked: VecDeque<Asked>,
}

impl Desk {
    pub fn new(key: Public) -> Desk {
        Desk { key, cookie: 0, asked: VecDeque::new() }
    }

    pub fn ask(&mut self, ask: &Ask) -> Vec<u8> {
        let Some((state, hello)) = begin(SERVICE, &self.key, &ask.encode()) else { return Vec::new() };
        let mut out = MARK.to_vec();
        out.extend(self.cookie.to_le_bytes());
        out.extend(&hello);
        self.asked.push_back(Asked { id: hello[..8].try_into().unwrap(), calling: Some(Calling(state)), seal: None });
        if self.asked.len() > CALLS {
            self.asked.pop_front();
        }
        out
    }

    pub fn hear(&mut self, data: &[u8]) -> Option<Tell> {
        if data == OUTDATED {
            return Some(Tell::Outdated);
        }
        let (kind, body) = data.strip_prefix(MARK)?.split_first()?;
        let (id, body) = body.split_first_chunk::<8>()?;
        if *kind == COOKIE && body.is_empty() {
            let cookie = u64::from_le_bytes(*id);
            let new = cookie != self.cookie;
            self.cookie = cookie;
            return new.then_some(Tell::Cookie(cookie));
        }
        let (reply, body) = body.split_at_checked(EXTRA).filter(|_| *kind == SEALED)?;
        let asked = self.asked.iter_mut().find(|a| a.id == *id)?;
        if let Some(mut calling) = asked.calling.take() {
            if calling.hear(reply).is_none() {
                asked.calling = Some(calling);
                return None;
            }
            asked.seal = calling.seal();
        }
        let (plain, _) = asked.seal.as_mut()?.open(body)?;
        Tell::decode(&plain).filter(|t| !matches!(t, Tell::Cookie(_) | Tell::Outdated))
    }
}

pub fn cookie(cookie: u64) -> Vec<u8> {
    let mut out = MARK.to_vec();
    out.push(COOKIE);
    out.extend(cookie.to_le_bytes());
    out
}

pub struct Channel {
    head: Vec<u8>,
    seal: Seal,
}

impl Channel {
    pub fn open(key: &Key, hello: &[u8]) -> Option<(Channel, Ask)> {
        let (state, said) = hear(SERVICE, key, hello)?;
        let ask = Ask::decode(&said)?;
        let (seal, reply) = finish(state, b"")?;
        let mut head = MARK.to_vec();
        head.push(SEALED);
        head.extend(&hello[..8]);
        head.extend(reply);
        Some((Channel { head, seal }, ask))
    }

    pub fn say(&mut self, tell: &Tell) -> Vec<u8> {
        let mut out = self.head.clone();
        out.extend(self.seal.close(&tell.encode()));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (Seal, Seal) {
        let key = Key::fresh();
        let (mut calling, hello) = call(&key.public, b"hello").unwrap();
        let (listening, said) = listen(&key, &hello).unwrap();
        let (theirs, reply) = listening.answer(b"welcome").unwrap();
        assert_eq!((said, calling.hear(&reply).unwrap()), (b"hello".to_vec(), b"welcome".to_vec()));
        (calling.seal().unwrap(), theirs)
    }

    #[test]
    fn only_the_two_of_them_can_read_it() {
        let (mut a, mut b) = pair();
        let sent = a.close(b"attack at dawn");
        assert!(!sent.windows(6).any(|w| w == b"attack"));
        assert!(pair().1.open(&sent).is_none() && a.open(&sent).is_none());
        for n in 0..sent.len() {
            let mut bad = sent.clone();
            bad[n] ^= 1;
            assert!(b.open(&bad).is_none() && b.open(&sent[..n]).is_none());
        }
        assert_eq!(b.open(&sent), Some((b"attack at dawn".to_vec(), true)));
        let back = b.close(b"no");
        assert_eq!(a.open(&back), Some((b"no".to_vec(), true)));
    }

    #[test]
    fn nothing_is_heard_twice_and_order_does_not_matter() {
        let (mut a, mut b) = pair();
        let sent: Vec<_> = (0..200u8).map(|n| a.close(&[n])).collect();
        for (n, fresh) in [(3, true), (0, false), (2, false), (60, true), (10, false), (1, false), (199, true), (136, false)] {
            assert_eq!(b.open(&sent[n]), Some((vec![n as u8], fresh)), "{n}");
            assert!(b.open(&sent[n]).is_none());
        }
        assert!(b.open(&sent[135]).is_none() && b.open(&sent[60]).is_none());
    }

    #[test]
    fn a_false_host_is_not_believed() {
        let (real, fake) = (Key::fresh(), Key::fresh());
        let (mut calling, hello) = call(&real.public, b"hi").unwrap();
        assert!(listen(&fake, &hello).is_none());
        let other = call(&fake.public, b"hi").unwrap().1;
        let reply = answer(&fake, &other, b"trust me").unwrap().1;
        assert!(calling.hear(&reply).is_none());
        let good = answer(&real, &hello, b"it's me").unwrap().1;
        assert_eq!(calling.hear(&good).as_deref(), Some(&b"it's me"[..]));
    }

    #[test]
    fn keys_are_kept_as_text() {
        let key = Key::fresh();
        let again = Key::read(&key.write()).unwrap();
        assert!(again.public == key.public && again.secret == key.secret && unhex(&hex(&key.public)) == Some(key.public));
        let mixed = format!("{} {}", hex(&key.secret), hex(&Key::fresh().public));
        assert!(Key::read(&mixed).is_none() && Key::read("").is_none() && Key::read("a b").is_none() && unhex(&"é".repeat(32)).is_none());
    }
}
