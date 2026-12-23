use std::collections::VecDeque;
use std::time::{Duration, Instant};

const ROOM: usize = 1100;
const FLIGHT: usize = ROOM * 24;
const AGAIN: usize = 8;
const FULLEST: usize = 1 << 20;
const PATIENT: Duration = Duration::from_millis(20);
const SLOWEST: Duration = Duration::from_millis(1000);
const HELD: usize = 32;
const HEAD: usize = 9;
const FIN: u8 = 1;

pub struct Stream {
    out: VecDeque<u8>,
    base: u32,
    sent: u32,
    got: u32,
    held: Vec<(u32, Vec<u8>, bool)>,
    owed: Option<Instant>,
    last: Instant,
    tries: u32,
    trip: Duration,
    probe: Option<(u32, Instant)>,
    closing: bool,
    pub closed: bool,
    pub broken: bool,
}

impl Stream {
    pub fn new(now: Instant) -> Stream {
        let trip = Duration::from_millis(100);
        Stream { out: VecDeque::new(), base: 0, sent: 0, got: 0, held: Vec::new(), owed: None, last: now, tries: 0, trip, probe: None, closing: false, closed: false, broken: false }
    }

    pub fn write(&mut self, data: &[u8]) {
        if self.closing || self.broken {
            return;
        }
        self.out.extend(data);
        self.broken = self.out.len() > FULLEST;
    }

    pub fn close(&mut self) {
        self.closing = true;
    }

    pub fn quiet(&self) -> bool {
        self.out.is_empty()
    }

    fn end(&self) -> u32 {
        self.base.wrapping_add(self.out.len() as u32)
    }

    fn piece(&self, from: u32) -> Vec<u8> {
        let skip = from.wrapping_sub(self.base) as usize;
        let size = (self.out.len() - skip).min(ROOM);
        let last = self.closing && skip + size == self.out.len();
        let mut data = Vec::with_capacity(HEAD + size);
        data.push(if last { FIN } else { 0 });
        data.extend(from.to_le_bytes());
        data.extend(self.got.to_le_bytes());
        data.extend(self.out.range(skip..skip + size));
        data
    }

    fn pause(&self) -> Duration {
        ((self.trip * 5 / 4 + PATIENT * 2) * (1 << self.tries.min(4))).min(SLOWEST)
    }

    pub fn packets(&mut self, now: Instant, send: &mut impl FnMut(&[u8])) {
        let fresh = self.end() != self.sent;
        let late = !self.out.is_empty() && now - self.last > self.pause();
        let small = self.out.len() <= ROOM;
        if fresh || late {
            let mut from = if small || late { self.base } else { self.sent };
            let first = from == self.base;
            let most = if late && !small { AGAIN } else { usize::MAX };
            let mut count = 0;
            while from != self.end() && count < most && from.wrapping_sub(self.base) < FLIGHT as u32 {
                let data = self.piece(from);
                from = from.wrapping_add((data.len() - HEAD) as u32);
                send(&data);
                count += 1;
            }
            if count > 0 {
                self.tries = if late { self.tries + 1 } else { self.tries };
                self.probe = if late { None } else { self.probe.or(Some((from, now))) };
                self.sent = from;
                self.last = if first { now } else { self.last };
                self.owed = None;
                return;
            }
        }
        if self.owed.is_some_and(|o| now - o >= PATIENT) {
            self.owed = None;
            send(&self.piece(self.end()));
        }
    }

    pub fn farewell(&self, send: &mut impl FnMut(&[u8])) {
        send(&self.piece(if self.out.len() <= ROOM { self.base } else { self.end() }));
    }

    pub fn read(&mut self, now: Instant, data: &[u8], room: bool) -> Option<Vec<u8>> {
        let (head, body) = data.split_first_chunk::<HEAD>()?;
        let from = u32::from_le_bytes(head[1..5].try_into().unwrap());
        let ack = u32::from_le_bytes(head[5..9].try_into().unwrap());
        let old = self.base.wrapping_sub(ack) < FULLEST as u32 * 2;
        let taken = if old { 0 } else { ack.wrapping_sub(self.base) as usize };
        if taken > self.out.len() {
            return None;
        }
        if taken > 0 {
            self.out.drain(..taken);
            if self.sent.wrapping_sub(self.base) < taken as u32 {
                self.sent = ack;
            }
            self.base = ack;
            (self.tries, self.last) = (0, now);
            if let Some((_, since)) = self.probe.filter(|p| ack.wrapping_sub(p.0) < 1 << 31) {
                self.trip = (self.trip * 3 + (now - since)) / 4;
                self.probe = None;
            }
        }
        if !body.is_empty() {
            self.owed = self.owed.or(Some(now));
        }
        if !room {
            return None;
        }
        let (fin, early) = (head[0] & FIN == FIN, from.wrapping_sub(self.got));
        if early > 0 && early < FLIGHT as u32 {
            if self.held.len() < HELD && !self.held.iter().any(|h| h.0 == from && h.1.len() >= body.len()) {
                self.held.push((from, body.to_vec(), fin));
            }
            return None;
        }
        let mut new = Vec::new();
        self.add(from, body, fin, &mut new);
        while let Some(n) = self.held.iter().position(|h| self.got.wrapping_sub(h.0) < 1 << 31) {
            let (from, body, fin) = self.held.swap_remove(n);
            self.add(from, &body, fin, &mut new);
        }
        (!new.is_empty()).then_some(new)
    }

    fn add(&mut self, from: u32, body: &[u8], fin: bool, new: &mut Vec<u8>) {
        let known = self.got.wrapping_sub(from) as usize;
        if let Some(more) = body.get(known..) {
            self.got = self.got.wrapping_add(more.len() as u32);
            self.closed |= fin;
            new.extend(more);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Wire {
        seed: u32,
        lose: u32,
        slow: u64,
        flying: Vec<(Instant, usize, Vec<u8>)>,
        carried: usize,
    }

    impl Wire {
        fn chance(&mut self) -> u32 {
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (self.seed >> 16) % 100
        }

        fn run(&mut self, ends: &mut [Stream; 2], now: Instant, heard: &mut [Vec<u8>; 2]) {
            for (n, end) in ends.iter_mut().enumerate() {
                let mut sent = Vec::new();
                end.packets(now, &mut |d| sent.push(d.to_vec()));
                for data in sent {
                    self.carried += data.len();
                    for _ in 0..1 + (self.chance() < 5) as usize {
                        let wait = self.slow + self.chance() as u64 * self.slow / 100;
                        if self.chance() >= self.lose {
                            self.flying.push((now + Duration::from_millis(wait), 1 - n, data.clone()));
                        }
                    }
                }
            }
            let mut later = Vec::new();
            for (at, to, data) in self.flying.drain(..) {
                if at > now {
                    later.push((at, to, data));
                } else if let Some(new) = ends[to].read(now, &data, true) {
                    heard[to].extend(new);
                }
            }
            self.flying = later;
        }
    }

    fn talk(lose: u32, slow: u64, big: usize) -> (usize, u64) {
        let start = Instant::now();
        let mut ends = [Stream::new(start), Stream::new(start)];
        ends.iter_mut().for_each(|e| (e.base, e.sent, e.got) = (u32::MAX - 500, u32::MAX - 500, u32::MAX - 500));
        let mut wire = Wire { seed: 5, lose, slow, flying: Vec::new(), carried: 0 };
        let (mut said, mut heard) = ([Vec::new(), Vec::new()], [Vec::new(), Vec::new()]);
        let (mut worst, mut waiting) = (0, 0);
        for ms in (0..60_000u64).step_by(5) {
            let now = start + Duration::from_millis(ms);
            if ms % 50 == 0 && ms < 40_000 {
                for n in 0..2 {
                    let size = if ms == 5000 { big } else { 12 };
                    let data: Vec<u8> = (0..size).map(|i| (ms as usize / 50 + i + n) as u8).collect();
                    ends[n].write(&data);
                    said[n].extend(data);
                }
            }
            wire.run(&mut ends, now, &mut heard);
            waiting = if heard[1].len() + 12 * (slow as usize * 2 / 50 + 1) < said[0].len() { waiting + 5 } else { 0 };
            worst = worst.max(waiting);
        }
        assert!(heard[1] == said[0] && heard[0] == said[1], "{} of {}", heard[1].len(), said[0].len());
        assert!(ends.iter().all(|e| e.quiet() && !e.broken));
        (wire.carried, worst)
    }

    #[test]
    fn everything_arrives_in_order() {
        assert!(talk(0, 20, 12).1 <= 50);
        for lose in [2, 10, 30] {
            for slow in [1, 40, 150] {
                talk(lose, slow, 12);
            }
        }
        talk(10, 60, 200_000);
        assert!(talk(5, 40, 12).1 < 400);
    }

    #[test]
    fn a_quiet_battle_needs_very_little() {
        let (bytes, _) = talk(0, 50, 12);
        assert!(bytes / 2 / 40 < 2500, "{} bytes a second", bytes / 2 / 40);
    }

    #[test]
    fn closing_waits_for_the_last_words() {
        let start = Instant::now();
        let mut ends = [Stream::new(start), Stream::new(start)];
        let mut wire = Wire { seed: 3, lose: 40, slow: 20, flying: Vec::new(), carried: 0 };
        let mut heard = [Vec::new(), Vec::new()];
        ends[0].write(&[7; 5000]);
        ends[0].close();
        ends[0].write(b"ignored");
        for ms in (0..20_000).step_by(5) {
            wire.run(&mut ends, start + Duration::from_millis(ms), &mut heard);
            assert!(!ends[1].closed || heard[1].len() == 5000);
        }
        assert!(ends[1].closed && ends[0].quiet() && heard[1] == [7; 5000]);
    }

    #[test]
    fn junk_is_harmless() {
        let now = Instant::now();
        let mut end = Stream::new(now);
        end.write(b"hello");
        let mut seed = 1u64;
        for _ in 0..100_000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let data: Vec<u8> = seed.to_le_bytes().into_iter().cycle().take((seed >> 50) as usize % 40).collect();
            end.read(now, &data, true);
        }
        assert!(end.out.len() <= 5);
        end.write(&vec![0; FULLEST]);
        assert!(end.broken);
    }
}
