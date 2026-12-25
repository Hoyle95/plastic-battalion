use crate::net::{self, DIFFERS, Door, FULL, Line, REMOVED, SLOW, STARTED};
use crate::table::{Ask, EVERYONE, HOST, LOBBY, LONGEST_CHAT, PLACES, SPECTATORS, TEAM, Table};
use crate::wire::{MOST_ORDERS, Message, Turn};
use sim::{ARMIES, Act, Order};
use std::collections::VecDeque;
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

const CALM: Duration = Duration::from_millis(100);
const DELAYS: RangeInclusive<u32> = 2..=8;
const SLACK: u32 = 35;
const CROWD: usize = 8000;
const EACH: usize = 64;
const STEADY: usize = 2;
const AHEAD: usize = 64;
const PINGS: Duration = Duration::from_secs(1);
const LINES: usize = 60;
const LATE: Duration = Duration::from_millis(700);
const STUCK: Duration = Duration::from_secs(30);
const ASK: Duration = Duration::from_secs(30);

const WITHDRAW: u8 = 0;
const WANT: u8 = 1;
const END: u8 = 2;
const LEFT: u8 = u8::MAX;
const BUFFER: usize = AHEAD * 60;
const CLOSE: usize = 6;

#[derive(Clone, PartialEq, Debug)]
pub struct Said {
    pub at: Instant,
    pub channel: u8,
    pub host: bool,
    pub color: Option<u8>,
    pub name: String,
    pub text: String,
}

struct Queue {
    turns: VecDeque<Turn>,
    next: u32,
    left: bool,
    spare: usize,
}

impl Queue {
    fn room(&self) -> usize {
        (self.spare + STEADY).min(MOST_ORDERS)
    }
}

struct Play {
    delay: u32,
    queues: [Option<Queue>; ARMIES],
    sums: VecDeque<(u32, u64)>,
    checks: Vec<(u8, u32, u64)>,
    votes: [bool; PLACES],
    most: usize,
    paused: bool,
    done: bool,
    asked: Instant,
    moved: Instant,
}

impl Play {
    fn new(delay: u32, table: &Table, watching: bool) -> Play {
        let queues = std::array::from_fn(|n| {
            let turns = (0..delay).map(|tick| Turn { tick, ..Default::default() }).collect();
            table.person(n).then_some(Queue { turns, next: delay, left: false, spare: MOST_ORDERS })
        });
        Play { delay, queues, sums: VecDeque::new(), checks: Vec::new(), votes: [false; PLACES], most: if watching { BUFFER } else { AHEAD }, paused: false, done: false, asked: Instant::now(), moved: Instant::now() }
    }

    fn take(&mut self, seat: u8, turn: Turn, checked: bool) -> bool {
        let most = self.most;
        let Some(q) = self.queues.get_mut(seat as usize).and_then(|q| q.as_mut()).filter(|q| !q.left && q.next == turn.tick && q.turns.len() < most && turn.orders.len() <= q.room()) else { return false };
        if checked && let Some((at, sum)) = turn.check {
            self.checks.push((seat, at, sum));
        }
        q.next += 1;
        q.spare = q.room() - turn.orders.len();
        q.turns.push_back(turn);
        true
    }

    fn leave(&mut self, seat: u8) {
        self.votes[seat as usize] = false;
        self.checks.retain(|c| c.0 != seat);
        if let Some(q) = self.queues.get_mut(seat as usize).and_then(|q| q.as_mut()).filter(|q| !q.left) {
            q.left = true;
            q.turns.push_back(Turn { tick: q.next, check: None, orders: vec![Order { army: seat, units: Vec::new(), act: Act::Leave }] });
        }
    }
}

pub struct Link {
    pub side: u8,
    host: bool,
    last: u8,
    version: &'static str,
    door: Option<Door>,
    lines: Vec<(u8, Line)>,
    pub table: Table,
    pub chat: VecDeque<Said>,
    pub heard: usize,
    pub news: Vec<String>,
    booted: Vec<u8>,
    pub pings: Vec<(u8, u16)>,
    pub out: [bool; ARMIES],
    pinged: Instant,
    pub trouble: Option<String>,
    play: Option<Play>,
    ready: Option<u64>,
    sent: Instant,
}

fn crowd(orders: &[Order]) -> usize {
    orders.iter().map(|o| o.units.len()).sum()
}

fn delay(there_and_back: u32) -> u32 {
    let ticks = (there_and_back / 2).saturating_add(SLACK).div_ceil(1000 / sim::TICKS_PER_SECOND);
    (ticks + 1).clamp(*DELAYS.start(), *DELAYS.end())
}

impl Link {
    pub fn host(door: Door, table: &Table, version: &'static str) -> Link {
        Link { door: Some(door), host: true, ..Self::empty(table.host() as u8, table, version) }
    }

    pub fn guest(line: Line, table: Table, seat: u8, version: &'static str) -> Link {
        Link { lines: vec![(0, line)], ..Self::empty(seat, &table, version) }
    }

    fn empty(side: u8, table: &Table, version: &'static str) -> Link {
        Link { side, host: false, last: HOST, version, door: None, lines: Vec::new(), table: table.clone(), chat: VecDeque::new(), heard: 0, news: Vec::new(), booted: Vec::new(), pings: Vec::new(), out: [false; ARMIES], pinged: Instant::now(), trouble: None, play: None, ready: None, sent: Instant::now() }
    }

    pub fn hosting(&self) -> bool {
        self.host
    }

    pub fn watching(&self) -> bool {
        self.side as usize >= ARMIES
    }

    pub fn door(&self) -> Option<&Door> {
        self.door.as_ref()
    }

    #[cfg(test)]
    pub fn relayed(&self) -> bool {
        self.lines.iter().any(|l| l.1.relayed())
    }

    pub fn show(&self, server: &str, name: &str, password: &str) {
        if let Some(door) = &self.door {
            door.show(server, self.version, name, password, self.table.people(), LOBBY);
        }
    }

    pub fn shared(&self) -> bool {
        !self.lines.is_empty()
    }

    pub fn playing(&self) -> bool {
        self.play.is_some()
    }

    fn tell(&self, message: &Message) {
        self.lines.iter().for_each(|(_, l)| l.send(message));
    }

    fn note(&mut self, said: Said) {
        self.chat.push_back(said);
        self.heard += 1;
        if self.chat.len() > LINES {
            self.chat.pop_front();
        }
    }

    pub fn spectates(&self, place: usize) -> bool {
        place >= ARMIES || self.play.is_some() && self.out[place]
    }

    fn mates(&self, a: usize, b: usize) -> bool {
        let sides = self.table.sides();
        a != b && !self.spectates(a) && !self.spectates(b) && sides[a] == sides[b]
    }

    pub fn channels(&self) -> &'static [u8] {
        let own = self.side as usize;
        match self.play {
            None => &[EVERYONE],
            _ if self.spectates(own) => &[SPECTATORS],
            _ if (0..ARMIES).any(|n| self.table.person(n) && self.mates(own, n)) => &[TEAM, EVERYONE],
            _ => &[EVERYONE],
        }
    }

    fn hears(&self, place: usize, from: usize, channel: u8) -> bool {
        place == from || match channel {
            TEAM => self.mates(place, from),
            SPECTATORS => self.spectates(place),
            _ => true,
        }
    }

    fn pass(&mut self, from: usize, channel: u8, text: String) {
        let channel = match self.play {
            None => EVERYONE,
            _ if self.spectates(from) => SPECTATORS,
            _ => channel,
        };
        for (id, line) in &self.lines {
            if channel == EVERYONE || self.table.place(*id).is_some_and(|p| self.hears(p, from, channel)) {
                line.send(&Message::Chat(from as u8, channel, text.clone()));
            }
        }
        if self.hears(self.side as usize, from, channel) {
            self.hear_chat(from as u8, channel, text);
        }
    }

    fn hear_chat(&mut self, seat: u8, channel: u8, text: String) {
        let n = seat as usize;
        let text = text.trim().to_string();
        if !text.is_empty() && self.table.id(n).is_some() {
            self.note(Said { host: self.table.id(n) == Some(HOST), color: self.table.seats.get(n).filter(|_| !self.spectates(n)).map(|s| s.color), name: self.table.title(n), text, channel, at: Instant::now() });
        }
    }

    fn adopt(&mut self, table: Table) {
        let old = &self.table;
        let new = (0..PLACES).filter_map(|p| Some((table.id(p)?, p)));
        let news = new.filter_map(|(id, p)| match old.place(id) {
            None => Some(format!("{} joined", table.title(p))),
            Some(was) if was < ARMIES && p >= ARMIES => Some(format!("{} is watching", table.title(p))),
            Some(was) if was >= ARMIES && p < ARMIES => Some(format!("{} is playing", table.title(p))),
            _ => None,
        });
        let gone = (0..PLACES).filter_map(|p| Some((old.id(p).filter(|id| table.place(*id).is_none())?, p)));
        let gone = gone.map(|(id, p)| format!("{} {}", old.title(p), if self.booted.contains(&id) { "booted by host" } else { "left" }));
        let news: Vec<String> = news.chain(gone).collect();
        self.booted.clear();
        news.into_iter().for_each(|text| self.note(Said { host: false, color: None, name: String::new(), text, channel: EVERYONE, at: Instant::now() }));
        self.table = table;
    }

    pub fn say(&mut self, channel: u8, text: &str) {
        let text: String = text.trim().chars().take(LONGEST_CHAT).collect();
        if text.is_empty() {
            return;
        }
        if self.hosting() { self.pass(self.side as usize, channel, text) } else { self.tell(&Message::Chat(self.side, channel, text)) }
    }

    pub fn ask(&mut self, ask: Ask) {
        self.tell(&Message::Ask(ask));
    }

    pub fn lobby(&mut self, table: &mut Table) -> Option<u64> {
        if self.hosting() {
            self.welcome(table);
        }
        self.listen_with(table);
        if self.hosting() {
            let (stay, go): (Vec<_>, Vec<_>) = std::mem::take(&mut self.lines).into_iter().partition(|l| table.place(l.0).is_some());
            self.lines = stay;
            for (id, line) in go {
                line.send(&Message::Sorry(REMOVED));
                line.bar();
                if let Some(place) = self.table.place(id) {
                    self.booted.push(id);
                    self.tell(&Message::Gone(place as u8, REMOVED));
                }
            }
            self.side = table.host() as u8;
            if *table != self.table {
                let same = Table { plastic: table.plastic, most: table.most, ..self.table.clone() } == *table;
                if !same || self.sent.elapsed() >= CALM {
                    self.share(table);
                }
            }
        } else {
            table.clone_from(&self.table);
        }
        self.ready.take()
    }

    fn share(&mut self, table: &Table) {
        self.sent = Instant::now();
        self.adopt(table.clone());
        for (id, line) in &self.lines {
            if let Some(place) = self.table.place(*id) {
                line.send(&Message::Table(self.table.clone(), place as u8));
            }
        }
    }

    fn welcome(&mut self, table: &mut Table) {
        let Some(door) = &mut self.door else { return };
        let (name, playing) = (table.title(table.host()), self.play.is_some());
        if !playing {
            door.answer(self.version, &name, table.people(), LOBBY);
        }
        if playing {
            door.hush(table.people());
        }
        let Some((line, guest)) = door.knock(self.version, &name) else { return };
        if playing {
            return line.send(&Message::Sorry(STARTED));
        }
        if line.crowded() {
            return line.send(&Message::Sorry(FULL));
        }
        let id = (1..u8::MAX).map(|n| (self.last as u16 + n as u16 - 1) as u8 % (u8::MAX - 1) + 1).find(|id| table.place(*id).is_none() && self.lines.iter().all(|l| l.0 != *id));
        match id.filter(|id| table.welcome(*id, &guest).is_some()) {
            None => line.send(&Message::Sorry(FULL)),
            Some(id) => {
                self.last = id;
                self.lines.push((id, line));
            }
        }
    }

    pub fn begin(&mut self, seed: u64, table: &Table) {
        self.table.clone_from(table);
        let mut trips: Vec<u32> = self.lines.iter().filter(|l| self.table.place(l.0).is_some_and(|p| p < ARMIES)).map(|l| l.1.trip().min(5000)).collect();
        trips.sort_unstable_by(|a, b| b.cmp(a));
        let delay = delay(trips.iter().take(2).sum());
        self.tell(&Message::Start(seed, delay as u8, self.table.clone()));
        self.play = Some(Play::new(delay, &self.table, self.watching()));
        self.out = [false; ARMIES];
        self.news.clear();
    }

    pub fn finish(&mut self) {
        if let (Some(play), Some(door)) = (&mut self.play, &self.door)
            && !std::mem::replace(&mut play.done, true)
        {
            door.finish();
        }
    }

    pub fn regroup(&mut self) {
        self.finish();
        self.play = None;
        let mut table = self.table.clone();
        table.unready();
        self.share(&table);
    }

    fn depart(&mut self, place: u8, why: u8) {
        let spectated = self.spectates(place as usize);
        let Some(play) = &mut self.play else { return };
        let name = self.table.title(place as usize);
        let how = match why {
            REMOVED => "booted by host",
            DIFFERS => "was dropped, because their game stopped matching the others",
            SLOW => "was dropped, because their game stopped answering",
            _ => "has left",
        };
        let after = if !spectated { ". A computer has taken over their army" } else { "" };
        play.leave(place);
        crate::log::note(&format!("Place {place} {how}{after}"));
        self.news.push(format!("{name} {how}{after}"));
        let mut table = self.table.clone();
        table.open(place as usize);
        self.adopt(table);
    }

    fn lost(&mut self, id: u8, why: u8, table: &mut Table) {
        if let Some(n) = self.lines.iter().position(|l| l.0 == id) {
            let (_, line) = self.lines.remove(n);
            if why != LEFT {
                line.send(&Message::Sorry(why));
            }
            if why == REMOVED {
                line.bar();
            }
        }
        let Some(place) = table.place(id) else { return };
        crate::log::note(&format!("Place {place} is empty now, reason {why}"));
        table.open(place);
        if self.play.is_some() {
            self.depart(place as u8, why);
            self.tell(&Message::Gone(place as u8, why));
            self.count();
        }
    }

    pub fn remove(&mut self, place: usize) {
        if let Some(id) = self.table.id(place).filter(|id| self.host && *id != HOST) {
            let mut table = self.table.clone();
            self.lost(id, REMOVED, &mut table);
        }
    }

    pub fn listen(&mut self) {
        if self.play.is_none() {
            return;
        }
        let mut table = self.table.clone();
        if self.hosting() {
            self.welcome(&mut table);
        }
        self.listen_with(&mut table);
    }

    fn listen_with(&mut self, table: &mut Table) {
        let ids: Vec<u8> = self.lines.iter().map(|l| l.0).collect();
        for id in ids {
            for _ in 0..EACH {
                let Some((_, line)) = self.lines.iter_mut().find(|l| l.0 == id) else { break };
                match line.next() {
                    Ok(None) => break,
                    Ok(Some(message)) if self.host => self.serve(id, message, table),
                    Ok(Some(message)) => {
                        let playing = self.play.is_some();
                        self.follow(message);
                        if self.trouble.is_some() || playing != self.play.is_some() {
                            break;
                        }
                    }
                    Err(()) if self.host => {
                        self.lost(id, LEFT, table);
                        break;
                    }
                    Err(()) => {
                        self.lines.clear();
                        self.play.iter_mut().for_each(|p| p.paused = false);
                        if self.play.is_none() && self.trouble.is_none() {
                            self.trouble = Some("The host has left".into());
                        }
                        break;
                    }
                }
            }
        }
        self.lines.iter_mut().for_each(|l| l.1.beat());
        if self.host && self.pinged.elapsed() > PINGS {
            self.pinged = Instant::now();
            self.pings = self.lines.iter().filter_map(|(id, l)| Some((*id, l.ping()?))).take(LOBBY).collect();
            self.tell(&Message::Pings(self.pings.clone()));
        }
        if self.hosting() && self.play.as_ref().is_some_and(|p| p.votes.contains(&true) && p.asked.elapsed() > ASK) {
            self.play.iter_mut().for_each(|p| p.votes = [false; PLACES]);
            self.count();
        }
    }

    fn serve(&mut self, id: u8, message: Message, table: &mut Table) {
        let Some(place) = table.place(id) else { return };
        let turn = matches!(message, Message::Turn(..));
        if !turn && !self.lines.iter_mut().find(|l| l.0 == id).is_some_and(|l| l.1.welcome()) {
            return;
        }
        match message {
            Message::Ask(ask) if self.play.is_none() => table.ask(place, ask),
            Message::Chat(_, channel, text) => self.pass(place, channel, text),
            Message::Vote(what) if !self.spectates(place) => self.vote_from(place as u8, what),
            Message::Turn(_, mut turn) if place < ARMIES => {
                let Some(play) = &mut self.play else { return };
                turn.orders.iter_mut().for_each(|o| o.army = place as u8);
                if crowd(&turn.orders) > CROWD || !play.take(place as u8, turn.clone(), true) {
                    return self.lost(id, LEFT, table);
                }
                turn.check = None;
                for (_, line) in self.lines.iter().filter(|l| l.0 != id) {
                    line.send(&Message::Turn(place as u8, turn.clone()));
                }
            }
            _ => {}
        }
    }

    fn follow(&mut self, message: Message) {
        match message {
            Message::Table(table, place) if table.id(place as usize).is_some_and(|id| id != HOST) => {
                self.play = None;
                self.side = place;
                self.adopt(table);
            }
            Message::Start(seed, delay, table) if self.play.is_none() && table.id(self.side as usize).is_some_and(|id| id != HOST) && DELAYS.contains(&(delay as u32)) => {
                self.play = Some(Play::new(delay as u32, &table, self.watching()));
                self.out = [false; ARMIES];
                self.table = table;
                self.news.clear();
                self.ready = Some(seed);
            }
            Message::Chat(seat, channel, text) => self.hear_chat(seat, channel, text),
            Message::Sorry(why) => self.trouble = Some(net::sorry(why).into()),
            Message::Turn(seat, turn) => {
                let (own, host) = (seat == self.side, seat as usize == self.table.host());
                if let Some(play) = &mut self.play
                    && (own || !play.take(seat, turn, host))
                {
                    self.trouble = Some("The games lost step, so the battle has ended".into());
                }
            }
            Message::Check(at, sum) => {
                if let Some(play) = &mut self.play {
                    play.checks.push((0, at, sum));
                }
            }
            Message::Gone(place, REMOVED) if self.play.is_none() => self.booted.extend(self.table.id(place as usize)),
            Message::Gone(place, why) if place != self.side && place as usize != self.table.host() => self.depart(place, why),
            Message::Pings(pings) => self.pings = pings,
            Message::Votes(who, paused) => {
                if let Some(play) = &mut self.play {
                    play.votes = std::array::from_fn(|n| who >> n & 1 == 1);
                    play.paused = paused;
                    play.moved = Instant::now();
                }
            }
            _ => self.trouble = Some("The host sent something this game doesn't understand".into()),
        }
    }

    fn vote_from(&mut self, seat: u8, what: u8) {
        let Some(play) = &mut self.play else { return };
        match what {
            END if play.paused => play.paused = false,
            WANT if !play.paused => {
                play.votes[seat as usize] = true;
                play.asked = Instant::now();
            }
            WITHDRAW => play.votes[seat as usize] = false,
            _ => return,
        }
        self.count();
    }

    fn count(&mut self) {
        let people = (0..ARMIES).filter(|n| self.table.person(*n) && !self.spectates(*n)).count() + (self.host && self.spectates(self.side as usize)) as usize;
        let alone = self.lines.is_empty();
        let Some(play) = &mut self.play else { return };
        if play.votes.iter().filter(|v| **v).count() * 2 > people {
            (play.paused, play.votes) = (true, [false; PLACES]);
        }
        if alone {
            (play.paused, play.votes) = (false, [false; PLACES]);
        }
        play.moved = Instant::now();
        let who = play.votes.iter().enumerate().fold(0, |all, (n, v)| all | (*v as u32) << n);
        let message = Message::Votes(who, play.paused);
        self.tell(&message);
    }

    pub fn vote(&mut self) {
        let Some(play) = &self.play else { return };
        let what = if play.paused { END } else if play.votes[self.side as usize] { WITHDRAW } else { WANT };
        if self.hosting() { self.vote_from(self.side, what) } else { self.tell(&Message::Vote(what)) }
    }

    pub fn paused(&self) -> bool {
        self.trouble.is_none() && self.play.as_ref().is_some_and(|p| p.paused)
    }

    pub fn wants(&self) -> bool {
        self.play.as_ref().is_some_and(|p| p.votes[self.side as usize])
    }

    pub fn asking(&self) -> Option<String> {
        let votes = self.play.as_ref()?.votes;
        (0..PLACES).find(|n| votes[*n] && *n != self.side as usize).map(|n| self.table.title(n))
    }

    pub fn late(&self) -> Option<String> {
        let play = self.play.as_ref().filter(|p| !p.paused && p.moved.elapsed() > LATE)?;
        let behind = |n: &usize| play.queues[*n].as_ref().is_some_and(|q| !q.left && q.turns.is_empty());
        let names: Vec<_> = (0..ARMIES).filter(behind).map(|n| self.table.title(n)).collect();
        (!names.is_empty()).then(|| names.join(" and "))
    }

    pub fn hurry(&self) -> f32 {
        let queues = self.play.iter().filter(|_| self.watching()).flat_map(|p| p.queues.iter().flatten().filter(|q| !q.left));
        let behind = queues.map(|q| q.turns.len()).min().unwrap_or(0);
        if behind > AHEAD { 4.0 } else if behind > CLOSE * 2 { 1.5 } else { 1.0 }
    }

    pub fn plan(&mut self, tick: u32, mut orders: Vec<Order>, check: Option<(u32, u64)>) {
        let Some(play) = &mut self.play else { return };
        orders.truncate(play.queues.get(self.side as usize).and_then(|q| q.as_ref()).map_or(0, |q| q.room()));
        while crowd(&orders) > CROWD {
            orders.pop();
        }
        if let Some(sum) = check {
            play.sums.push_back(sum);
            if play.sums.len() > AHEAD {
                play.sums.pop_front();
            }
        }
        if self.side as usize >= ARMIES {
            if let Some((at, sum)) = check.filter(|_| self.host) {
                self.tell(&Message::Check(at, sum));
            }
            return;
        }
        let turn = Turn { tick: tick + play.delay, check, orders };
        play.take(self.side, turn.clone(), false);
        self.tell(&Message::Turn(self.side, turn));
    }

    fn compare(&mut self) {
        let Some(play) = &mut self.play else { return };
        let (sums, mut wrong) = (&play.sums, 0u8);
        play.checks.retain(|(seat, at, sum)| match sums.iter().find(|s| s.0 == *at) {
            Some(own) => {
                wrong |= ((own.1 != *sum) as u8) << seat;
                false
            }
            None => true,
        });
        if play.checks.len() > AHEAD * 4 {
            let sent = |seat: u8| play.checks.iter().filter(|c| c.0 == seat).count();
            wrong |= 1 << (0..ARMIES as u8).max_by_key(|s| sent(*s)).unwrap_or(0);
        }
        if wrong == 0 {
            return;
        }
        if !self.hosting() {
            self.trouble = Some(net::sorry(DIFFERS).into());
            return;
        }
        let mut table = self.table.clone();
        for id in (0..ARMIES).filter(|s| wrong >> s & 1 == 1).filter_map(|s| self.table.id(s)).collect::<Vec<_>>() {
            self.lost(id, DIFFERS, &mut table);
        }
    }

    pub fn orders(&mut self, tick: u32) -> Option<Vec<Order>> {
        self.listen();
        self.compare();
        if self.paused() || self.trouble.is_some() {
            return None;
        }
        let alone = !self.hosting() && self.lines.is_empty();
        let play = self.play.as_mut()?;
        let waiting = |q: &Queue| q.turns.front().map_or(!q.left, |t| t.tick != tick);
        if play.queues.iter().flatten().any(waiting) {
            let late = play.queues.iter().enumerate().filter_map(|(n, q)| Some((n, q.as_ref().filter(|q| waiting(q))?.next)));
            let last = late.min_by_key(|l| l.1).filter(|l| self.host && l.0 != self.side as usize && play.moved.elapsed() > STUCK);
            if alone {
                self.trouble = Some("The host has left the battle".into());
            } else if let Some(id) = last.and_then(|l| self.table.id(l.0)) {
                self.lost(id, SLOW, &mut self.table.clone());
            }
            return None;
        }
        play.moved = Instant::now();
        Some(play.queues.iter_mut().flatten().filter_map(|q| q.turns.pop_front()).flat_map(|t| t.orders).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::{FRIEND, NORMAL};

    type Room = Vec<(Link, Table)>;

    fn pump(room: &mut Room) {
        for _ in 0..6 {
            std::thread::sleep(Duration::from_millis(8));
            for (link, table) in room.iter_mut() {
                if link.playing() { link.listen() } else { link.lobby(table); }
            }
        }
    }

    fn until(room: &mut Room, done: impl Fn(&mut Room) -> bool) {
        let since = Instant::now();
        while !done(room) {
            assert!(since.elapsed() < Duration::from_secs(5), "it never happened");
            pump(room);
        }
    }

    fn come(room: &mut Room, name: &str) -> Result<(), String> {
        let to = net::tests::call(&format!("127.0.0.1:{}", room[0].0.door.as_ref().unwrap().port()));
        arrive(room, name, to)
    }

    fn arrive(room: &mut Room, name: &str, to: net::Call) -> Result<(), String> {
        let name = name.to_string();
        let guest = crate::log::side("guest", move || net::enter(&to, "1.0", &name));
        while !guest.is_finished() {
            pump(room);
        }
        let (line, table, seat) = guest.join().unwrap()?;
        room.push((Link::guest(line, table.clone(), seat, "1.0"), table));
        pump(room);
        Ok(())
    }

    fn put(room: &mut Room, name: &str, seat: usize) {
        let table = &mut room[0].1;
        let place = (0..PLACES).find(|p| table.name(*p) == name).unwrap();
        let id = table.id(place).unwrap();
        table.sit(id, seat);
        pump(room);
    }

    fn gather(guests: usize) -> Room {
        let mut table = Table::new("");
        (1..=guests).for_each(|n| table.seat(n, FRIEND));
        let door = Door::at(0, 1, true).unwrap();
        let mut room = vec![(Link::host(door, &table, "1.0"), table)];
        for n in 0..guests {
            let name = ["Sam", "Alex", "Kit"][n];
            come(&mut room, name).unwrap();
            put(&mut room, name, n + 1);
        }
        room
    }

    fn fight(guests: usize) -> Room {
        let mut room = gather(guests);
        let table = room[0].1.clone();
        room[0].0.begin(9, &table);
        let (host, guests) = room.split_at_mut(1);
        for (link, table) in guests {
            let seed = (0..200).find_map(|_| {
                std::thread::sleep(Duration::from_millis(5));
                host[0].0.listen();
                link.lobby(table)
            });
            assert_eq!(seed, Some(9));
        }
        room
    }

    #[test]
    fn a_second_battle_waits_for_the_first_to_be_put_away() {
        let mut room = fight(1);
        room[0].0.regroup();
        let table = room[0].0.table.clone();
        room[0].0.begin(11, &table);
        std::thread::sleep(Duration::from_millis(60));
        let (guest, table) = &mut room[1];
        (0..3).for_each(|_| guest.listen());
        assert!(!guest.playing());
        assert_eq!(guest.lobby(table), Some(11));
        assert!(guest.playing());
    }

    fn step(room: &mut Room, ticks: std::ops::Range<u32>, wrong: Option<usize>) -> Vec<Vec<(u32, u8)>> {
        let mut heard: Vec<Vec<(u32, u8)>> = vec![Vec::new(); room.len()];
        let mut done: Vec<u32> = vec![ticks.start; room.len()];
        let mut planned = done.clone();
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(15) && done.iter().zip(room.iter()).any(|(d, r)| *d < ticks.end && r.0.trouble.is_none()) {
            for (n, (link, _)) in room.iter_mut().enumerate() {
                let tick = done[n];
                if tick >= ticks.end || link.trouble.is_some() {
                    link.listen();
                    continue;
                }
                if planned[n] == tick {
                    let check = (tick % 10 == 5).then(|| (tick - 5, tick as u64 + (wrong == Some(n)) as u64));
                    link.plan(tick, vec![Order { army: link.side, units: vec![tick as u16], act: Act::Halt }], check);
                    planned[n] += 1;
                }
                if let Some(orders) = link.orders(tick) {
                    heard[n].extend(orders.iter().map(|o| (tick, o.army | (matches!(o.act, Act::Leave) as u8) << 7)));
                    done[n] += 1;
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        heard
    }

    #[test]
    fn friends_meet_in_the_lobby() {
        let mut room = gather(2);
        assert_eq!((room[1].0.side, room[2].0.side), (1, 2));
        assert_eq!(room[0].1.people(), 3);
        room[1].0.ask(Ask::Name("Samantha".into()));
        room[1].0.ask(Ask::Team(3));
        room[2].0.ask(Ask::Ready(true));
        room[1].0.say(EVERYONE, "  hello ");
        let heard = |room: &mut Room, text: &str| room.iter().all(|(link, table)| *table == room[0].1 && link.chat.iter().any(|s| s.text == text));
        until(&mut room, |room| heard(room, "hello"));
        room[0].0.say(EVERYONE, "hi");
        until(&mut room, |room| heard(room, "hi") && room[0].1.title(1) == "Samantha" && room[0].1.seats[2].ready);
        for (link, table) in &room {
            assert_eq!(*table, room[0].1);
            assert_eq!((table.title(1).as_str(), table.seats[1].team, table.seats[2].ready), ("Samantha", 3, true));
            let said: Vec<_> = link.chat.iter().filter(|s| s.color.is_some()).map(|s| s.text.as_str()).collect();
            assert_eq!(said, ["hello", "hi"]);
            assert!(link.chat.iter().any(|s| s.text == "Alex is playing"));
        }
        room[0].1.open(1);
        until(&mut room, |room| room[1].0.trouble.is_some() && !room[2].1.person(1) && [0, 2].iter().all(|n| room[*n].0.chat.back().unwrap().text.ends_with("by host")));
        assert_eq!(room[1].0.trouble.as_deref(), Some(net::sorry(REMOVED)));
        assert!(!room[2].1.person(1) && [0, 2].iter().all(|n: &usize| room[*n].0.chat.back().unwrap().text == "Samantha booted by host"));
        room.remove(1);
        come(&mut room, "New").unwrap();
        assert_eq!(room[2].0.side as usize, ARMIES);
        put(&mut room, "New", 1);
        until(&mut room, |room| room[2].0.side == 1);
        room.remove(0);
        until(&mut room, |room| room.iter().all(|r| r.0.trouble.is_some()));
        assert!(room.iter().all(|r| r.0.trouble.as_deref() == Some("The host has left")));
    }

    #[test]
    fn friends_meet_by_name_even_behind_a_wall() {
        for wall in [false, true] {
            let middle = net::tests::middle();
            middle.wall.store(wall, std::sync::atomic::Ordering::Relaxed);
            let mut table = Table::new("");
            (1..3).for_each(|n| table.seat(n, FRIEND));
            let mut room = vec![(Link::host(Door::at(0, 1, true).unwrap(), &table, "1.0"), table)];
            room[0].0.show(&middle.at, "Friday", "secret");
            let since = Instant::now();
            while room[0].0.door().unwrap().online() != Some(net::Online::Up) {
                assert!(since.elapsed() < Duration::from_secs(5));
                pump(&mut room);
            }
            let call = |password: &str| net::Call { to: " friday ".into(), far: true, password: password.into(), server: middle.at.clone() };
            assert!(arrive(&mut room, "Sam", call("wrong")).unwrap_err().contains("password"));
            arrive(&mut room, "Sam", call("secret")).unwrap();
            put(&mut room, "Sam", 1);
            arrive(&mut room, "Alex", call("secret")).unwrap();
            put(&mut room, "Alex", 2);
            assert!(room.iter().all(|r| r.0.relayed() == wall));
            let table = room[0].1.clone();
        room[0].0.begin(9, &table);
            for (link, table) in &mut room[1..] {
                assert!((0..200).any(|_| {
                    std::thread::sleep(Duration::from_millis(5));
                    link.lobby(table).is_some()
                }));
            }
            let heard = step(&mut room, 0..40, None);
            assert!(room.iter().all(|r| r.0.trouble.is_none()) && heard.iter().all(|h| *h == heard[0]) && heard[0].len() == 3 * 38);
            assert_eq!(arrive(&mut room, "Late", call("secret")).unwrap_err(), net::sorry(STARTED));
        }
    }

    #[test]
    fn chat_reaches_only_who_it_should() {
        let mut room = gather(3);
        come(&mut room, "Eve").unwrap();
        room[0].1.join_team(1, 2);
        room[0].1.join_team(2, 2);
        pump(&mut room);
        begin(&mut room);
        let own = |room: &Room, n: usize| room[n].0.channels().to_vec();
        assert_eq!([0, 1, 2, 3, 4].map(|n| own(&room, n)), [vec![EVERYONE], vec![TEAM, EVERYONE], vec![TEAM, EVERYONE], vec![EVERYONE], vec![SPECTATORS]]);
        let say = |room: &mut Room, from: usize, channel: u8, text: &str| {
            room[from].0.say(channel, text);
            pump(room);
            (0..room.len()).filter(|n| room[*n].0.chat.iter().any(|s| s.text == text && s.channel == channel)).collect::<Vec<_>>()
        };
        assert_eq!(say(&mut room, 1, TEAM, "flank them"), [1, 2]);
        assert_eq!(say(&mut room, 1, EVERYONE, "good luck"), [0, 1, 2, 3, 4]);
        assert_eq!(say(&mut room, 4, SPECTATORS, "what a mess"), [4]);
        assert_eq!(say(&mut room, 3, TEAM, "nobody there"), [3]);
        room.iter_mut().for_each(|r| r.0.out = [true, false, false, true]);
        assert_eq!([0, 3].map(|n| own(&room, n)), [vec![SPECTATORS], vec![SPECTATORS]]);
        assert_eq!(say(&mut room, 0, SPECTATORS, "I lost too"), [0, 3, 4]);
        room[3].0.say(EVERYONE, "they are at the mug");
        room[4].0.say(TEAM, "so are these");
        pump(&mut room);
        let heard = |n: usize, text: &str| room[n].0.chat.iter().any(|s| s.text == text);
        assert!([0, 3, 4].iter().all(|n| heard(*n, "they are at the mug") && heard(*n, "so are these")));
        assert!([1, 2].iter().all(|n| !heard(*n, "they are at the mug") && !heard(*n, "so are these")));
    }

    #[test]
    fn everyone_sees_everyones_ping() {
        let mut room = gather(2);
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(8) && room.iter().any(|r| r.0.pings.len() < 2) {
            pump(&mut room);
        }
        for (link, table) in &room {
            let ids: Vec<u8> = link.pings.iter().map(|p| p.0).collect();
            assert!(ids.len() == 2 && ids.iter().all(|id| *id != HOST && table.place(*id).is_some()));
            assert!(link.trouble.is_none() && link.pings.iter().all(|p| p.1 < 2000));
        }
        room[1].0.ask(Ask::Team(26));
        pump(&mut room);
        assert!(room[1].0.trouble.is_none() && room[0].1.seats[1].team == 26);
    }

    #[test]
    fn everyone_gets_the_same_orders() {
        for guests in 1..=3 {
            let mut room = fight(guests);
            let heard = step(&mut room, 0..40, None);
            assert!(room.iter().all(|r| r.0.trouble.is_none()));
            let long = heard.iter().max_by_key(|h| h.len()).unwrap();
            assert!(heard.iter().all(|h| long.starts_with(h)), "different orders: {heard:?}");
            assert!(heard.iter().all(|h| h.len() == (guests + 1) * 38), "out of time: {:?}", heard.iter().map(|h| h.len()).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_computer_takes_over_at_the_same_moment() {
        let mut room = fight(2);
        step(&mut room, 0..20, None);
        room.remove(1);
        let heard = step(&mut room, 20..60, None);
        assert!(room.iter().all(|r| r.0.trouble.is_none() && r.0.news.len() == 1 && r.0.news[0].contains("Sam has left")));
        assert_eq!(heard[0], heard[1]);
        assert_eq!(heard[0].iter().filter(|h| h.1 == 129).count(), 1);
        room.remove(1);
        step(&mut room, 60..90, None);
        assert!(!room[0].0.shared() && room[0].0.trouble.is_none());
    }

    #[test]
    fn a_flood_from_one_friend_does_not_reach_the_others() {
        let mut room = gather(2);
        for _ in 0..500 {
            room[1].0.say(EVERYONE, "hello");
            let ready = !room[1].0.table.seats[1].ready;
            room[1].0.ask(Ask::Ready(ready));
        }
        (0..5).for_each(|_| pump(&mut room));
        assert!((5..60).contains(&room[2].0.heard), "{}", room[2].0.heard);
        assert!(room.iter().all(|r| r.0.trouble.is_none()));
    }

    #[test]
    fn a_turn_that_is_far_too_big_is_refused() {
        let mut room = fight(2);
        let units = || Order { army: 1, units: (0..3000).collect(), act: Act::Halt };
        let own = room[1].0.play.as_ref().unwrap().delay;
        room[1].0.plan(0, (0..5).map(|_| units()).collect(), None);
        assert_eq!(room[1].0.play.as_ref().unwrap().queues[1].as_ref().unwrap().turns.back().unwrap().orders.len(), 2);
        pump(&mut room);
        assert!(room[0].0.table.person(1));
        room[1].0.tell(&Message::Turn(1, Turn { tick: own + 1, check: None, orders: (0..5).map(|_| units()).collect() }));
        pump(&mut room);
        assert!(!room[0].0.table.person(1) && room[0].0.table.person(2) && room[2].0.trouble.is_none());
    }

    #[test]
    fn a_game_that_differs_is_dropped() {
        let mut room = fight(2);
        step(&mut room, 0..40, Some(2));
        assert_eq!(room.iter().map(|r| r.0.trouble.is_some()).collect::<Vec<_>>(), [false, false, true]);
        assert!(room[0].0.table.person(1) && !room[0].0.table.person(2));
        assert!(room[..2].iter().all(|r| r.0.news[0].contains("Alex was dropped")));
    }

    #[test]
    fn the_host_leaving_ends_it() {
        let mut room = fight(1);
        step(&mut room, 0..20, None);
        room.remove(0);
        step(&mut room, 20..40, None);
        assert!(room[0].0.trouble.as_deref().unwrap().contains("host has left"));
    }

    #[test]
    fn a_silent_friend_is_not_waited_for_forever() {
        let mut room = fight(1);
        for tick in 0..2 {
            assert!(room[0].0.orders(tick).is_some());
        }
        assert!(room[0].0.orders(2).is_none() && room[0].0.late().is_none());
        room[0].0.play.as_mut().unwrap().moved -= LATE * 2;
        assert_eq!(room[0].0.late().as_deref(), Some("Player 1 and Sam"));
        room[0].0.lines[0].1.heard -= net::GONE * 2;
        std::thread::sleep(Duration::from_millis(20));
        room[0].0.listen();
        room[0].0.lines.iter_mut().for_each(|l| l.1.heard -= net::GONE * 2);
        room[0].0.listen();
        assert!(!room[0].0.shared() && room[0].0.news.len() == 1);
    }

    #[test]
    fn a_pause_needs_more_than_half() {
        let mut room = fight(2);
        room[1].0.vote();
        pump(&mut room);
        assert!(room.iter().all(|r| !r.0.paused()));
        until(&mut room, |room| (room[2].0.asking().as_deref(), room[1].0.wants(), room[1].0.asking()) == (Some("Sam"), true, None));
        room[2].0.vote();
        until(&mut room, |room| room.iter().all(|r| r.0.paused()));
        assert!(room.iter_mut().all(|r| r.0.orders(0).is_none()));
        room[0].0.vote();
        pump(&mut room);
        until(&mut room, |room| room.iter_mut().all(|r| !r.0.paused() && r.0.asking().is_none()));
        assert!(room.iter_mut().all(|r| r.0.orders(0).is_some()));
        room[0].0.vote();
        room[0].0.play.as_mut().unwrap().asked -= ASK * 2;
        until(&mut room, |room| room.iter().all(|r| !r.0.wants() && r.0.asking().is_none()));
    }

    #[test]
    fn someone_who_is_out_has_no_vote() {
        let mut room = fight(2);
        room.iter_mut().for_each(|r| r.0.out = [false, false, true, false]);
        room[2].0.vote();
        pump(&mut room);
        assert!(room.iter().all(|r| !r.0.paused() && r.0.asking().is_none()));
        room[1].0.vote();
        until(&mut room, |room| room[0].0.asking().as_deref() == Some("Sam"));
        room[0].0.vote();
        until(&mut room, |room| room.iter().all(|r| r.0.paused()));
    }

    #[test]
    fn friends_go_back_to_the_lobby_together() {
        let mut room = fight(2);
        step(&mut room, 0..20, None);
        assert_eq!(come(&mut room, "Late").unwrap_err(), net::sorry(STARTED));
        room.remove(1);
        pump(&mut room);
        room[0].0.regroup();
        room[0].1 = room[0].0.table.clone();
        pump(&mut room);
        assert!(!room[1].0.playing() && room[1].1.people() == 2 && room[1].0.side == 2);
        come(&mut room, "Again").unwrap();
        put(&mut room, "Again", 1);
        let table = room[0].1.clone();
        room[0].0.begin(10, &table);
        assert!(room[0].0.playing());
        pump(&mut room);
        let heard = step(&mut room, 0..20, None);
        assert!(heard.iter().all(|h| *h == heard[0]) && !heard[0].is_empty());
    }

    #[test]
    fn slow_connections_get_more_time() {
        assert_eq!([0, 20, 100, 300, 5000].map(delay), [2, 2, 3, 5, 8]);
    }

    fn begin(room: &mut Room) {
        pump(room);
        let table = room[0].1.clone();
        room[0].0.begin(9, &table);
        let (host, guests) = room.split_at_mut(1);
        for (link, table) in guests {
            assert!((0..200).any(|_| {
                std::thread::sleep(Duration::from_millis(5));
                host[0].0.listen();
                link.lobby(table).is_some()
            }));
        }
    }

    #[test]
    fn spectators_see_every_order_and_give_none() {
        let mut room = gather(1);
        come(&mut room, "Eve").unwrap();
        begin(&mut room);
        assert!(room[2].0.watching() && !room[1].0.watching());
        let heard = step(&mut room, 0..40, None);
        assert!(room.iter().all(|r| r.0.trouble.is_none()) && heard.iter().all(|h| *h == heard[0]) && heard[0].len() == 2 * 38);
        room[2].0.vote();
        pump(&mut room);
        assert!(room.iter().all(|r| r.0.asking().is_none() && !r.0.paused()));
        room[0].0.remove(ARMIES);
        pump(&mut room);
        assert_eq!(room[2].0.trouble.as_deref(), Some(net::sorry(REMOVED)));
        assert!(room[..2].iter().all(|r| r.0.news == ["Eve booted by host"]));
        room[0].0.remove(1);
        pump(&mut room);
        assert!(room[1].0.trouble.is_some() && room[0].0.news[1].contains("Sam booted by host. A computer"));
        assert!(!room[0].0.shared());
    }

    #[test]
    fn a_spectator_that_differs_stops() {
        let mut room = gather(1);
        come(&mut room, "Eve").unwrap();
        begin(&mut room);
        step(&mut room, 0..40, Some(2));
        assert_eq!(room.iter().map(|r| r.0.trouble.is_some()).collect::<Vec<_>>(), [false, false, true]);
    }

    #[test]
    fn the_host_can_watch() {
        let mut room = gather(2);
        room[0].1.watch(0);
        room[0].1.seat(0, NORMAL);
        begin(&mut room);
        assert!(room[0].0.watching() && room[0].0.hosting());
        let heard = step(&mut room, 0..40, None);
        assert!(room.iter().all(|r| r.0.trouble.is_none()) && heard.iter().all(|h| *h == heard[0]) && heard[0].len() == 2 * 38);
        room[0].0.vote();
        room[1].0.vote();
        pump(&mut room);
        assert!(room.iter().all(|r| r.0.paused()));
        room[2].0.vote();
        pump(&mut room);
        step(&mut room, 40..80, Some(2));
        assert_eq!(room.iter().map(|r| r.0.trouble.is_some()).collect::<Vec<_>>(), [false, false, true]);
    }

    #[test]
    fn computers_fight_while_everyone_watches() {
        let mut room = gather(0);
        come(&mut room, "Eve").unwrap();
        room[0].1.watch(0);
        room[0].1.seat(0, NORMAL);
        begin(&mut room);
        let heard = step(&mut room, 0..40, None);
        assert!(room.iter().all(|r| r.0.trouble.is_none() && r.0.watching()) && heard.iter().all(|h| h.is_empty()));
        room[0].0.vote();
        pump(&mut room);
        assert!(room.iter().all(|r| r.0.paused()));
    }

    #[test]
    fn chat_before_the_table_does_not_stop_someone_joining() {
        let mut door = Door::at(0, 1, true).unwrap();
        let to = net::tests::call(&format!("127.0.0.1:{}", door.port()));
        let guest = std::thread::spawn(move || net::enter(&to, "1.0", "Sam"));
        let line = loop {
            if let Some((line, _)) = door.knock("1.0", "") {
                break line;
            }
            assert!(!guest.is_finished());
            std::thread::sleep(Duration::from_millis(5));
        };
        let mut table = Table::new("");
        let seat = table.welcome(1, "Sam").unwrap();
        line.send(&Message::Chat(0, EVERYONE, "hello".into()));
        line.send(&Message::Votes(0, false));
        line.send(&Message::Table(table.clone(), seat as u8));
        let joined = guest.join().unwrap().unwrap();
        assert_eq!((joined.1, joined.2), (table, seat as u8));
    }

    #[test]
    fn false_checks_only_catch_whoever_sent_them() {
        let mut room = fight(2);
        let play = room[0].0.play.as_mut().unwrap();
        play.checks.push((1, 900, 1));
        play.checks.extend((0..AHEAD as u32 * 4).map(|n| (2, 1000 + n, 1)));
        room[0].0.compare();
        assert!(room[0].0.table.person(1) && !room[0].0.table.person(2));
    }

    #[test]
    fn nobody_can_bury_the_others_in_orders() {
        let mut room = fight(2);
        let many = |army: u8| vec![Order { army, units: vec![1], act: Act::Halt }; MOST_ORDERS];
        for tick in 0..40 {
            room[1].0.plan(tick, many(1), None);
        }
        pump(&mut room);
        assert!(room[0].0.table.person(1), "an honest game keeps to the limit by itself");
        for tick in 0..40 {
            let turn = Turn { tick: tick + room[2].0.play.as_ref().unwrap().delay, check: None, orders: many(2) };
            room[2].0.tell(&Message::Turn(2, turn));
        }
        until(&mut room, |room| !room[0].0.table.person(2));
        assert!(room[0].0.table.person(1));
    }

    #[test]
    fn someone_who_stops_playing_is_not_waited_for_forever() {
        let mut room = fight(2);
        room[1].0.plan(0, Vec::new(), None);
        pump(&mut room);
        for tick in 0.. {
            room[0].0.plan(tick, Vec::new(), None);
            if room[0].0.orders(tick).is_none() {
                assert!(room[0].0.table.person(1) && room[0].0.table.person(2));
                room[0].0.play.as_mut().unwrap().moved -= STUCK * 2;
                room[0].0.orders(tick);
                break;
            }
        }
        assert!(room[0].0.table.person(1) && !room[0].0.table.person(2), "only the one who is furthest behind goes");
    }

    #[test]
    fn rude_messages_never_break_a_lobby_or_a_battle() {
        use crate::wire::tests::{Dice, wild};
        for seed in 0..2 {
            let mut dice = Dice(seed);
            let mut room = gather(2);
            let mut tick = 0;
            for n in 0..1500 {
                let who = dice.roll(3);
                let message = wild(&mut dice);
                let link = &mut room[who].0;
                match message {
                    Some(message) if link.host => {
                        let mut table = link.table.clone();
                        if let Some(id) = link.lines.get(dice.roll(2)).map(|l| l.0) {
                            link.lines.iter_mut().for_each(|l| l.1.forgive());
                            link.serve(id, message, &mut table);
                        }
                        if !link.playing() {
                            link.table = table;
                        }
                    }
                    Some(message) => link.follow(message),
                    None => {}
                }
                if link.host && !link.playing() && dice.roll(30) == 0 {
                    let table = link.table.clone();
                    link.begin(5, &table);
                    tick = 0;
                } else if link.host && link.playing() && dice.roll(200) == 0 {
                    link.regroup();
                }
                link.out = std::array::from_fn(|_| dice.roll(8) == 0);
                link.vote();
                link.say(dice.roll(3) as u8, "hello");
                link.plan(tick, Vec::new(), Some((tick, 1)));
                link.orders(tick).into_iter().for_each(|_| tick += 1);
                let _ = (link.late(), link.asking(), link.wants(), link.paused(), link.channels(), link.hurry());
                link.trouble = None;
                assert!(link.chat.len() <= LINES && link.table.id(link.table.host()) == Some(HOST) && (link.side as usize) < PLACES, "seed {seed}, message {n}");
                link.news.clear();
                if room[0].0.lines.len() < 2 {
                    room = gather(2);
                    tick = 0;
                }
            }
        }
    }

    #[test]
    fn a_full_lobby_turns_people_away() {
        let mut room = gather(0);
        (1..LOBBY).for_each(|_| come(&mut room, "Eve").unwrap());
        assert_eq!(come(&mut room, "Late").unwrap_err(), net::sorry(FULL));
        room[0].1.open(ARMIES);
        room[0].0.door.as_ref().unwrap().bar(std::net::Ipv4Addr::LOCALHOST);
        assert_eq!(come(&mut room, "Eve").unwrap_err(), net::sorry(REMOVED));
    }
}
