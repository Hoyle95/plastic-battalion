use crate::net::{self, DIFFERS, Door, FULL, Line, REMOVED, STARTED};
use crate::table::{Ask, FRIEND, LONGEST_CHAT, Table};
use crate::wire::{MOST_ORDERS, Message, Turn};
use sim::{ARMIES, Act, Order};
use std::collections::VecDeque;
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

const DELAYS: RangeInclusive<u32> = 2..=8;
const SLACK: u32 = 35;
const EACH: usize = 64;
const AHEAD: usize = 64;
const LINES: usize = 60;
const LATE: Duration = Duration::from_millis(700);
const ASK: Duration = Duration::from_secs(30);

const WITHDRAW: u8 = 0;
const WANT: u8 = 1;
const END: u8 = 2;

#[derive(Clone, PartialEq, Debug)]
pub struct Said {
    pub color: Option<u8>,
    pub name: String,
    pub text: String,
}

struct Queue {
    turns: VecDeque<Turn>,
    next: u32,
    left: bool,
}

struct Play {
    delay: u32,
    queues: [Option<Queue>; ARMIES],
    sums: VecDeque<(u32, u64)>,
    checks: Vec<(u8, u32, u64)>,
    votes: [bool; ARMIES],
    paused: bool,
    asked: Instant,
    moved: Instant,
}

impl Play {
    fn new(delay: u32, table: &Table) -> Play {
        let queues = std::array::from_fn(|n| {
            let turns = (0..delay).map(|tick| Turn { tick, ..Default::default() }).collect();
            table.person(n).then_some(Queue { turns, next: delay, left: false })
        });
        Play { delay, queues, sums: VecDeque::new(), checks: Vec::new(), votes: [false; ARMIES], paused: false, asked: Instant::now(), moved: Instant::now() }
    }

    fn take(&mut self, seat: u8, turn: Turn, checked: bool) -> bool {
        let Some(q) = self.queues[seat as usize].as_mut().filter(|q| !q.left && q.next == turn.tick && q.turns.len() < AHEAD) else { return false };
        if checked && let Some((at, sum)) = turn.check {
            self.checks.push((seat, at, sum));
        }
        q.next += 1;
        q.turns.push_back(turn);
        true
    }

    fn leave(&mut self, seat: u8) {
        self.votes[seat as usize] = false;
        self.checks.retain(|c| c.0 != seat);
        if let Some(q) = self.queues[seat as usize].as_mut().filter(|q| !q.left) {
            q.left = true;
            q.turns.push_back(Turn { tick: q.next, check: None, orders: vec![Order { army: seat, units: Vec::new(), act: Act::Leave }] });
        }
    }
}

pub struct Link {
    pub side: u8,
    version: &'static str,
    door: Option<Door>,
    lines: Vec<(u8, Line)>,
    pub table: Table,
    pub chat: VecDeque<Said>,
    pub heard: usize,
    pub news: Vec<String>,
    pub trouble: Option<String>,
    play: Option<Play>,
    ready: Option<u64>,
}

fn delay(there_and_back: u32) -> u32 {
    let ticks = (there_and_back / 2).saturating_add(SLACK).div_ceil(1000 / sim::TICKS_PER_SECOND);
    (ticks + 1).clamp(*DELAYS.start(), *DELAYS.end())
}

impl Link {
    pub fn host(door: Door, table: &Table, version: &'static str) -> Link {
        Link { door: Some(door), ..Self::empty(0, table, version) }
    }

    pub fn guest(line: Line, table: Table, seat: u8, version: &'static str) -> Link {
        Link { lines: vec![(0, line)], ..Self::empty(seat, &table, version) }
    }

    fn empty(side: u8, table: &Table, version: &'static str) -> Link {
        Link { side, version, door: None, lines: Vec::new(), table: table.clone(), chat: VecDeque::new(), heard: 0, news: Vec::new(), trouble: None, play: None, ready: None }
    }

    pub fn hosting(&self) -> bool {
        self.side == 0
    }

    pub fn door(&self) -> Option<&Door> {
        self.door.as_ref()
    }

    #[cfg(test)]
    pub fn relayed(&self) -> bool {
        self.lines.iter().any(|l| l.1.relayed())
    }

    pub fn show(&self, server: &str, name: &str, password: &str, listed: bool) {
        if let Some(door) = &self.door {
            let places = self.table.seats.iter().filter(|s| s.who == FRIEND).count();
            door.show(server, self.version, name, password, listed, self.table.people(), places);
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

    fn hear_chat(&mut self, seat: u8, text: String) {
        let n = seat as usize;
        let text = text.trim().to_string();
        if !text.is_empty() && self.table.person(n) {
            self.note(Said { color: Some(self.table.seats[n].color), name: self.table.title(n), text });
        }
    }

    fn adopt(&mut self, table: Table) {
        for n in 1..ARMIES {
            let (before, after) = (self.table.person(n), table.person(n));
            if before != after {
                let text = if after { format!("{} joined", table.title(n)) } else { format!("{} left", self.table.title(n)) };
                self.note(Said { color: None, name: String::new(), text });
            }
        }
        self.table = table;
    }

    pub fn say(&mut self, text: &str) {
        let text: String = text.trim().chars().take(LONGEST_CHAT).collect();
        if text.is_empty() {
            return;
        }
        self.tell(&Message::Chat(self.side, text.clone()));
        if self.hosting() {
            self.hear_chat(0, text);
        }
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
            self.lines.retain(|(seat, line)| {
                let stays = table.person(*seat as usize);
                if !stays {
                    line.send(&Message::Sorry(REMOVED));
                }
                stays
            });
            if *table != self.table {
                self.share(table);
            }
        } else {
            table.clone_from(&self.table);
        }
        self.ready.take()
    }

    fn share(&mut self, table: &Table) {
        self.adopt(table.clone());
        for (seat, line) in &self.lines {
            line.send(&Message::Table(self.table.clone(), *seat));
        }
    }

    fn welcome(&mut self, table: &mut Table) {
        let Some(door) = &mut self.door else { return };
        let (name, playing) = (table.title(0), self.play.is_some());
        if !playing {
            let places = table.seats.iter().filter(|s| s.who == FRIEND).count();
            door.answer(self.version, &name, table.people(), places);
        }
        if playing {
            door.hush();
        }
        let Some((line, guest)) = door.knock(self.version, &name) else { return };
        match table.free().filter(|_| !playing) {
            None => line.send(&Message::Sorry(if playing { STARTED } else { FULL })),
            Some(n) => {
                table.welcome(n, &guest);
                self.lines.push((n as u8, line));
            }
        }
    }

    pub fn begin(&mut self, seed: u64) {
        let mut trips: Vec<u32> = self.lines.iter().map(|l| l.1.trip().min(5000)).collect();
        trips.sort_unstable_by(|a, b| b.cmp(a));
        let delay = delay(trips.iter().take(2).sum());
        self.tell(&Message::Start(seed, delay as u8, self.table.clone()));
        self.play = Some(Play::new(delay, &self.table));
        self.news.clear();
    }

    pub fn regroup(&mut self) {
        self.play = None;
        let mut table = self.table.clone();
        table.unready();
        self.share(&table);
    }

    fn lost(&mut self, seat: u8, why: Option<u8>, table: &mut Table) {
        let name = table.title(seat as usize);
        if let Some(n) = self.lines.iter().position(|l| l.0 == seat) {
            let (_, line) = self.lines.remove(n);
            why.iter().for_each(|w| line.send(&Message::Sorry(*w)));
        }
        table.open(seat as usize);
        if let Some(play) = &mut self.play {
            play.leave(seat);
            self.news.push(format!("{name} has left. A computer has taken over their army"));
            self.adopt(table.clone());
            self.tell(&Message::Gone(seat));
            self.count();
        }
    }

    pub fn listen(&mut self) {
        let mut table = self.table.clone();
        if self.hosting() {
            self.welcome(&mut table);
        }
        self.listen_with(&mut table);
    }

    fn listen_with(&mut self, table: &mut Table) {
        let seats: Vec<u8> = self.lines.iter().map(|l| l.0).collect();
        for seat in seats {
            for _ in 0..EACH {
                let Some((_, line)) = self.lines.iter_mut().find(|l| l.0 == seat) else { break };
                match line.next() {
                    Ok(None) => break,
                    Ok(Some(message)) if self.side == 0 => self.serve(seat, message, table),
                    Ok(Some(message)) => {
                        let playing = self.play.is_some();
                        self.follow(message);
                        if self.trouble.is_some() || playing != self.play.is_some() {
                            break;
                        }
                    }
                    Err(()) if self.side == 0 => {
                        self.lost(seat, None, table);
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
        if self.hosting() && self.play.as_ref().is_some_and(|p| p.votes.contains(&true) && p.asked.elapsed() > ASK) {
            self.play.iter_mut().for_each(|p| p.votes = [false; ARMIES]);
            self.count();
        }
    }

    fn serve(&mut self, seat: u8, message: Message, table: &mut Table) {
        match message {
            Message::Ask(ask) if self.play.is_none() => table.ask(seat as usize, ask),
            Message::Chat(_, text) => {
                self.tell(&Message::Chat(seat, text.clone()));
                self.hear_chat(seat, text);
            }
            Message::Vote(what) => self.vote_from(seat, what),
            Message::Turn(_, mut turn) => {
                let Some(play) = &mut self.play else { return };
                turn.orders.iter_mut().for_each(|o| o.army = seat);
                if !play.take(seat, turn.clone(), true) {
                    return self.lost(seat, None, table);
                }
                turn.check = None;
                for (_, line) in self.lines.iter().filter(|l| l.0 != seat) {
                    line.send(&Message::Turn(seat, turn.clone()));
                }
            }
            _ => {}
        }
    }

    fn follow(&mut self, message: Message) {
        match message {
            Message::Table(table, seat) if seat > 0 && table.person(seat as usize) => {
                self.play = None;
                self.side = seat;
                self.adopt(table);
            }
            Message::Start(seed, delay, table) if self.play.is_none() && table.person(self.side as usize) && DELAYS.contains(&(delay as u32)) => {
                self.play = Some(Play::new(delay as u32, &table));
                self.table = table;
                self.news.clear();
                self.ready = Some(seed);
            }
            Message::Chat(seat, text) => self.hear_chat(seat, text),
            Message::Sorry(why) => self.trouble = Some(net::sorry(why).into()),
            Message::Turn(seat, turn) => {
                let own = seat == self.side;
                if let Some(play) = &mut self.play
                    && (own || !play.take(seat, turn, seat == 0))
                {
                    self.trouble = Some("The games lost step, so the battle has ended".into());
                }
            }
            Message::Gone(seat) if seat > 0 && seat != self.side => {
                if let Some(play) = &mut self.play {
                    play.leave(seat);
                    self.news.push(format!("{} has left. A computer has taken over their army", self.table.title(seat as usize)));
                    let mut table = self.table.clone();
                    table.open(seat as usize);
                    self.adopt(table);
                }
            }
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
        let people = self.lines.len() + 1;
        let Some(play) = &mut self.play else { return };
        if play.votes.iter().filter(|v| **v).count() * 2 > people {
            (play.paused, play.votes) = (true, [false; ARMIES]);
        }
        if people == 1 {
            (play.paused, play.votes) = (false, [false; ARMIES]);
        }
        play.moved = Instant::now();
        let who = play.votes.iter().enumerate().fold(0, |all, (n, v)| all | (*v as u8) << n);
        let message = Message::Votes(who, play.paused);
        self.tell(&message);
    }

    pub fn vote(&mut self) {
        let Some(play) = &self.play else { return };
        let what = if play.paused { END } else if play.votes[self.side as usize] { WITHDRAW } else { WANT };
        if self.hosting() { self.vote_from(0, what) } else { self.tell(&Message::Vote(what)) }
    }

    pub fn paused(&self) -> bool {
        self.trouble.is_none() && self.play.as_ref().is_some_and(|p| p.paused)
    }

    pub fn wants(&self) -> bool {
        self.play.as_ref().is_some_and(|p| p.votes[self.side as usize])
    }

    pub fn asking(&self) -> Option<String> {
        let votes = self.play.as_ref()?.votes;
        (0..ARMIES).find(|n| votes[*n] && *n != self.side as usize).map(|n| self.table.title(n))
    }

    pub fn late(&self) -> Option<String> {
        let play = self.play.as_ref().filter(|p| !p.paused && p.moved.elapsed() > LATE)?;
        let behind = |n: &usize| play.queues[*n].as_ref().is_some_and(|q| !q.left && q.turns.is_empty());
        let names: Vec<_> = (0..ARMIES).filter(behind).map(|n| self.table.title(n)).collect();
        (!names.is_empty()).then(|| names.join(" and "))
    }

    pub fn plan(&mut self, tick: u32, mut orders: Vec<Order>, check: Option<(u32, u64)>) {
        let Some(play) = &mut self.play else { return };
        orders.truncate(MOST_ORDERS);
        if let Some(sum) = check {
            play.sums.push_back(sum);
            if play.sums.len() > AHEAD {
                play.sums.pop_front();
            }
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
            wrong |= 1 << play.checks[0].0;
        }
        if wrong == 0 {
            return;
        }
        if !self.hosting() {
            self.trouble = Some(net::sorry(DIFFERS).into());
            return;
        }
        let mut table = self.table.clone();
        for seat in (1..ARMIES as u8).filter(|s| wrong >> s & 1 == 1) {
            self.lost(seat, Some(DIFFERS), &mut table);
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
            if alone {
                self.trouble = Some("The host has left the battle".into());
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

    type Room = Vec<(Link, Table)>;

    fn pump(room: &mut Room) {
        for _ in 0..6 {
            std::thread::sleep(Duration::from_millis(8));
            for (link, table) in room.iter_mut() {
                if link.playing() { link.listen() } else { link.lobby(table); }
            }
        }
    }

    fn come(room: &mut Room, name: &str) -> Result<(), String> {
        let to = net::tests::call(&format!("127.0.0.1:{}", room[0].0.door.as_ref().unwrap().port()));
        arrive(room, name, to)
    }

    fn arrive(room: &mut Room, name: &str, to: net::Call) -> Result<(), String> {
        let name = name.to_string();
        let guest = std::thread::spawn(move || net::enter(&to, "1.0", &name));
        while !guest.is_finished() {
            pump(room);
        }
        let (line, table, seat) = guest.join().unwrap()?;
        room.push((Link::guest(line, table.clone(), seat, "1.0"), table));
        pump(room);
        Ok(())
    }

    fn gather(guests: usize) -> Room {
        let mut table = Table::new();
        (1..=guests).for_each(|n| table.seat(n, FRIEND));
        let door = Door::at(0, 1, true).unwrap();
        let mut room = vec![(Link::host(door, &table, "1.0"), table)];
        for n in 0..guests {
            come(&mut room, ["Sam", "Alex", "Kit"][n]).unwrap();
        }
        room
    }

    fn fight(guests: usize) -> Room {
        let mut room = gather(guests);
        room[0].0.begin(9);
        for (link, table) in &mut room[1..] {
            let seed = (0..200).find_map(|_| {
                std::thread::sleep(Duration::from_millis(5));
                link.lobby(table)
            });
            assert_eq!(seed, Some(9));
        }
        room
    }

    fn step(room: &mut Room, ticks: std::ops::Range<u32>, wrong: Option<usize>) -> Vec<Vec<(u32, u8)>> {
        let mut heard: Vec<Vec<(u32, u8)>> = vec![Vec::new(); room.len()];
        let mut done: Vec<u32> = vec![ticks.start; room.len()];
        let mut planned = done.clone();
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(3) && done.iter().zip(room.iter()).any(|(d, r)| *d < ticks.end && r.0.trouble.is_none()) {
            for (n, (link, _)) in room.iter_mut().enumerate() {
                let tick = done[n];
                if tick >= ticks.end || link.trouble.is_some() {
                    link.listen();
                    continue;
                }
                if planned[n] == tick {
                    let check = (tick % 10 == 5).then_some((tick - 5, tick as u64 + (wrong == Some(n)) as u64));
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
        assert_eq!(come(&mut room, "Late").unwrap_err(), net::sorry(FULL));
        room[1].0.ask(Ask::Name("Samantha".into()));
        room[1].0.ask(Ask::Team(3));
        room[2].0.ask(Ask::Ready(true));
        room[1].0.say("  hello ");
        pump(&mut room);
        room[0].0.say("hi");
        pump(&mut room);
        for (link, table) in &room {
            assert_eq!(*table, room[0].1);
            assert_eq!((table.title(1).as_str(), table.seats[1].team, table.seats[2].ready), ("Samantha", 3, true));
            let said: Vec<_> = link.chat.iter().filter(|s| s.color.is_some()).map(|s| s.text.as_str()).collect();
            assert_eq!(said, ["hello", "hi"]);
        }
        room[0].1.open(1);
        pump(&mut room);
        assert_eq!(room[1].0.trouble.as_deref(), Some(net::sorry(REMOVED)));
        assert!(!room[2].1.person(1) && room[2].0.chat.back().unwrap().text == "Samantha left");
        room.remove(1);
        come(&mut room, "New").unwrap();
        assert_eq!(room[2].0.side, 1);
        room.remove(0);
        pump(&mut room);
        assert!(room.iter().all(|r| r.0.trouble.as_deref() == Some("The host has left")));
    }

    #[test]
    fn friends_meet_by_name_even_behind_a_wall() {
        for wall in [false, true] {
            let middle = net::tests::middle();
            middle.wall.store(wall, std::sync::atomic::Ordering::Relaxed);
            let mut table = Table::new();
            (1..3).for_each(|n| table.seat(n, FRIEND));
            let mut room = vec![(Link::host(Door::at(0, 1, true).unwrap(), &table, "1.0"), table)];
            room[0].0.show(&middle.at, "Friday", "secret", true);
            let since = Instant::now();
            while room[0].0.door().unwrap().online() != Some(net::Online::Up) {
                assert!(since.elapsed() < Duration::from_secs(5));
                pump(&mut room);
            }
            let call = |password: &str| net::Call { to: " friday ".into(), password: password.into(), server: middle.at.clone() };
            assert!(arrive(&mut room, "Sam", call("wrong")).unwrap_err().contains("password"));
            arrive(&mut room, "Sam", call("secret")).unwrap();
            arrive(&mut room, "Alex", call("secret")).unwrap();
            assert!(room.iter().all(|r| r.0.relayed() == wall));
            room[0].0.begin(9);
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
    fn everyone_gets_the_same_orders() {
        for guests in 1..=3 {
            let mut room = fight(guests);
            let heard = step(&mut room, 0..40, None);
            assert!(room.iter().all(|r| r.0.trouble.is_none()));
            assert!(heard.iter().all(|h| *h == heard[0]) && heard[0].len() == (guests + 1) * 38);
        }
    }

    #[test]
    fn a_computer_takes_over_at_the_same_moment() {
        let mut room = fight(2);
        step(&mut room, 0..20, None);
        room.remove(1);
        let heard = step(&mut room, 20..60, None);
        assert!(room.iter().all(|r| r.0.trouble.is_none() && r.0.news.len() == 1 && r.0.news[0].contains("Sam")));
        assert_eq!(heard[0], heard[1]);
        assert_eq!(heard[0].iter().filter(|h| h.1 == 129).count(), 1);
        room.remove(1);
        step(&mut room, 60..90, None);
        assert!(!room[0].0.shared() && room[0].0.trouble.is_none());
    }

    #[test]
    fn a_game_that_differs_is_dropped() {
        let mut room = fight(2);
        step(&mut room, 0..40, Some(2));
        assert_eq!(room.iter().map(|r| r.0.trouble.is_some()).collect::<Vec<_>>(), [false, false, true]);
        assert!(room[0].0.table.person(1) && !room[0].0.table.person(2));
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
        assert_eq!((room[2].0.asking().as_deref(), room[1].0.wants(), room[1].0.asking()), (Some("Sam"), true, None));
        room[2].0.vote();
        pump(&mut room);
        assert!(room.iter_mut().all(|r| r.0.paused() && r.0.orders(0).is_none()));
        room[0].0.vote();
        pump(&mut room);
        assert!(room.iter_mut().all(|r| !r.0.paused() && r.0.asking().is_none() && r.0.orders(0).is_some()));
        room[0].0.vote();
        room[0].0.play.as_mut().unwrap().asked -= ASK * 2;
        pump(&mut room);
        assert!(room.iter().all(|r| !r.0.wants() && r.0.asking().is_none()));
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
        room[0].0.begin(10);
        assert!(room[0].0.playing());
        pump(&mut room);
        let heard = step(&mut room, 0..20, None);
        assert!(heard.iter().all(|h| *h == heard[0]) && !heard[0].is_empty());
    }

    #[test]
    fn slow_connections_get_more_time() {
        assert_eq!([0, 20, 100, 300, 5000].map(delay), [2, 2, 3, 5, 8]);
    }
}
