use crate::colors::COLORS;
use crate::table::{Ask, FRIEND, HOST, LOBBY, LONGEST_CHAT, LONGEST_NAME, MOST, PLACES, PLASTIC, SPECTATORS, Seat, TEAMS, Table, Watcher, tidy};
use sim::{ARMIES, Act, Order};

pub const MOST_ORDERS: usize = 64;

#[derive(Clone, Default)]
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

fn turn_out(out: &mut Vec<u8>, turn: &Turn) {
    number(out, turn.tick);
    number(out, turn.orders.len() as u32 * 2 + turn.check.is_some() as u32);
    if let Some((at, sum)) = turn.check {
        number(out, at);
        out.extend(sum.to_le_bytes());
    }
    for order in &turn.orders {
        let (kind, x, z, what) = match order.act {
            Act::Halt => (0, 0, 0, 0),
            Act::March { x, z } => (1, x, z, 0),
            Act::Hunt { x, z } => (2, x, z, 0),
            Act::Build { make, turn, x, z } => (3, x, z, make as u16 | (turn as u16) << 8),
            Act::Train { site, pick } => (4, pick as i32, 0, site),
            Act::Cancel { site } => (5, 0, 0, site),
            Act::Rally { site, x, z } => (6, x, z, site),
            Act::Gather { pile } => (7, 0, 0, pile),
            Act::Work { site } => (8, 0, 0, site),
            Act::Upgrade { site } => (9, 0, 0, site),
            Act::Duty { what } => (10, 0, 0, what as u16),
            Act::Leave => (11, 0, 0, 0),
            Act::Burn { target } => (12, 0, 0, target),
            Act::Enter { site } => (13, 0, 0, site),
            Act::Out { site } => (14, 0, 0, site),
            Act::Aid { unit } => (17, 0, 0, unit),
            Act::Aim { site, target } => (18, target as i32, 0, site),
            Act::Strike { target } => (15, 0, 0, target),
            Act::Call { what, x, z } => (16, x, z, what as u16),
        };
        out.push(kind);
        signed(out, x);
        signed(out, z);
        number(out, what as u32);
        let mut units = order.units.clone();
        units.sort_unstable();
        units.dedup();
        number(out, units.len() as u32);
        let mut next = 0;
        for u in units {
            number(out, u as u32 - next);
            next = u as u32 + 1;
        }
    }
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

fn turn_in(r: &mut Reader, army: u8) -> Option<Turn> {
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
            3 => Act::Build { make: what as u8, turn: (what >> 8) as u8, x, z },
            4 => Act::Train { site: what, pick: u8::try_from(x).ok()? },
            5 => Act::Cancel { site: what },
            6 => Act::Rally { site: what, x, z },
            7 => Act::Gather { pile: what },
            8 => Act::Work { site: what },
            9 => Act::Upgrade { site: what },
            10 => Act::Duty { what: u8::try_from(what).ok()? },
            12 => Act::Burn { target: what },
            13 => Act::Enter { site: what },
            14 => Act::Out { site: what },
            17 => Act::Aid { unit: what },
            18 => Act::Aim { site: what, target: u16::try_from(x).ok()? },
            15 => Act::Strike { target: what },
            16 => Act::Call { what: u8::try_from(what).ok()?, x, z },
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
    Some(Turn { tick, check, orders })
}

pub enum Message {
    Turn(u8, Turn),
    Gone(u8, u8),
    Vote(u8),
    Votes(u32, bool),
    Table(Table, u8),
    Start(u64, u8, Table),
    Ask(Ask),
    Chat(u8, u8, String),
    Ping(u32),
    Pong(u32),
    Sorry(u8),
    Check(u32, u64),
    Pings(Vec<(u8, u16)>),
}

fn text_out(out: &mut Vec<u8>, text: &str) {
    number(out, text.len() as u32);
    out.extend(text.as_bytes());
}

fn text_in(r: &mut Reader, most: usize) -> Option<String> {
    let size = r.number()? as usize;
    if size > most * 4 || size > r.0.len() {
        return None;
    }
    let (text, rest) = r.0.split_at(size);
    r.0 = rest;
    let text = std::str::from_utf8(text).ok()?;
    Some(text.chars().filter(|c| !c.is_control()).take(most).collect())
}

fn table_out(out: &mut Vec<u8>, table: &Table) {
    for s in &table.seats {
        out.extend([s.who, s.joined as u8 | (s.ready as u8) << 1, s.id, s.color, s.team, s.spot]);
        text_out(out, &s.name);
    }
    for w in &table.watchers {
        out.push(w.is_some() as u8);
        if let Some(w) = w {
            out.push(w.id);
            text_out(out, &w.name);
        }
    }
    out.extend((table.plastic as u16).to_le_bytes());
    out.extend((table.most as u16).to_le_bytes());
}

fn table_in(r: &mut Reader) -> Option<Table> {
    let mut table = Table::new("");
    let (mut seen, mut spots) = (0u32, 0u32);
    for s in &mut table.seats {
        let [who, flags, id, color, team, spot] = r.take()?;
        if who > FRIEND || color as usize >= COLORS || team as usize >= TEAMS.len() || spot as usize >= ARMIES {
            return None;
        }
        seen |= 1 << color;
        spots |= 1 << spot;
        *s = Seat { who, joined: flags & 1 == 1, ready: flags & 2 == 2, id, name: tidy(&text_in(r, LONGEST_NAME)?), color, team, spot };
    }
    for w in &mut table.watchers {
        if r.take()? == [1] {
            let [id] = r.take()?;
            *w = Some(Watcher { id, name: tidy(&text_in(r, LONGEST_NAME)?) });
        }
    }
    let (plastic, most) = (u16::from_le_bytes(r.take()?) as i32, u16::from_le_bytes(r.take()?) as usize);
    let fair = [seen, spots].map(u32::count_ones) == [ARMIES as u32; 2] && PLASTIC.contains(&plastic) && MOST.contains(&most);
    (fair && table.people() <= LOBBY && table.place(HOST).is_some()).then_some(Table { plastic, most, ..table })
}

pub fn encode(message: &Message) -> Vec<u8> {
    let mut out = vec![0; 4];
    match message {
        Message::Turn(seat, turn) => {
            out.extend([1, *seat]);
            turn_out(&mut out, turn);
        }
        Message::Gone(place, why) => out.extend([2, *place, *why]),
        Message::Vote(what) => out.extend([3, *what]),
        Message::Votes(who, paused) => {
            out.push(4);
            out.extend(who.to_le_bytes());
            out.push(*paused as u8);
        }
        Message::Table(table, seat) => {
            out.extend([5, *seat]);
            table_out(&mut out, table);
        }
        Message::Start(seed, delay, table) => {
            out.extend([6, *delay]);
            out.extend(seed.to_le_bytes());
            table_out(&mut out, table);
        }
        Message::Ask(ask) => match ask {
            Ask::Color(color) => out.extend([7, 0, *color]),
            Ask::Team(team) => out.extend([7, 1, *team]),
            Ask::Ready(ready) => out.extend([7, 2, *ready as u8]),
            Ask::Watch => out.extend([7, 4]),
            Ask::Name(name) => {
                out.extend([7, 3]);
                text_out(&mut out, name);
            }
        },
        Message::Chat(seat, channel, text) => {
            out.extend([8, *seat, *channel]);
            text_out(&mut out, text);
        }
        Message::Ping(stamp) => {
            out.push(9);
            out.extend(stamp.to_le_bytes());
        }
        Message::Pong(stamp) => {
            out.push(10);
            out.extend(stamp.to_le_bytes());
        }
        Message::Sorry(why) => out.extend([11, *why]),
        Message::Check(tick, sum) => {
            out.push(12);
            out.extend(tick.to_le_bytes());
            out.extend(sum.to_le_bytes());
        }
        Message::Pings(all) => {
            out.extend([13, all.len() as u8]);
            all.iter().for_each(|(id, ping)| out.extend([*id, *ping as u8, (*ping >> 8) as u8]));
        }
    }
    let size = out.len() as u32 - 4;
    out[..4].copy_from_slice(&size.to_le_bytes());
    out
}

pub fn decode(data: &[u8]) -> Option<Message> {
    let mut r = Reader(data);
    let seat = |r: &mut Reader| r.take().map(|[s]| s).filter(|s| (*s as usize) < ARMIES);
    let place = |r: &mut Reader| r.take().map(|[p]| p).filter(|p| (*p as usize) < PLACES);
    let [kind] = r.take()?;
    let message = match kind {
        1 => {
            let seat = seat(&mut r)?;
            Message::Turn(seat, turn_in(&mut r, seat)?)
        }
        2 => Message::Gone(place(&mut r)?, r.take::<1>()?[0]),
        3 => Message::Vote(r.take::<1>()?[0]),
        4 => {
            let who = u32::from_le_bytes(r.take()?);
            Message::Votes(who, r.take()? == [1])
        }
        5 => {
            let place = place(&mut r)?;
            Message::Table(table_in(&mut r)?, place)
        }
        6 => {
            let [delay] = r.take()?;
            let seed = u64::from_le_bytes(r.take()?);
            Message::Start(seed, delay, table_in(&mut r)?)
        }
        7 => Message::Ask(match r.take()? {
            [0] => Ask::Color(r.take::<1>()?[0]),
            [1] => Ask::Team(r.take().map(|[t]| t).filter(|t| (*t as usize) < TEAMS.len())?),
            [2] => Ask::Ready(r.take()? == [1]),
            [4] => Ask::Watch,
            [3] => Ask::Name(text_in(&mut r, LONGEST_NAME)?),
            _ => return None,
        }),
        8 => {
            let place = place(&mut r)?;
            let channel = r.take().map(|[c]| c).filter(|c| *c <= SPECTATORS)?;
            Message::Chat(place, channel, text_in(&mut r, LONGEST_CHAT)?)
        }
        9 => Message::Ping(u32::from_le_bytes(r.take()?)),
        10 => Message::Pong(u32::from_le_bytes(r.take()?)),
        11 => Message::Sorry(r.take::<1>()?[0]),
        12 => Message::Check(u32::from_le_bytes(r.take()?), u64::from_le_bytes(r.take()?)),
        13 => {
            let [count] = r.take()?;
            let one = |_| r.take().map(|[id, low, high]| (id, u16::from_le_bytes([low, high])));
            Message::Pings((count as usize <= LOBBY).then(|| (0..count).map(one).collect::<Option<_>>())??)
        }
        _ => return None,
    };
    r.0.is_empty().then_some(message)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::table::TEAM;

    pub struct Dice(pub u64);

    impl Dice {
        pub fn roll(&mut self, most: usize) -> usize {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 33) as usize % most
        }
    }

    pub fn wild_table(dice: &mut Dice) -> Table {
        let names = ["", "Sam", "WWWWWWWWWWWWWWWW", "{nick}", "<b>\"&"];
        let mut table = Table::new(names[dice.roll(5)]);
        for id in 1..=dice.roll(LOBBY + 1) as u8 {
            table.welcome(id, names[dice.roll(5)]);
        }
        for _ in 0..dice.roll(20) {
            match dice.roll(7) {
                0 => table.seat(dice.roll(ARMIES), dice.roll(5) as u8),
                1 | 2 => table.sit(dice.roll(LOBBY) as u8, dice.roll(ARMIES)),
                3 => _ = table.watch(dice.roll(ARMIES)),
                4 => table.join_team(dice.roll(ARMIES), dice.roll(TEAMS.len()) as u8),
                5 => table.trade(dice.roll(ARMIES), dice.roll(ARMIES)),
                _ => table.paint(dice.roll(ARMIES), dice.roll(COLORS) as u8),
            }
        }
        table
    }

    pub fn wild(dice: &mut Dice) -> Option<Message> {
        let byte = dice.roll(256) as u8;
        let place = dice.roll(PLACES) as u8;
        let message = match dice.roll(16) {
            0 => Message::Turn(dice.roll(ARMIES) as u8, Turn { tick: dice.roll(12) as u32, check: Some((dice.roll(9) as u32, 1)), orders: sample().orders }),
            1 => Message::Gone(place, dice.roll(6) as u8),
            2 | 3 => Message::Vote(dice.roll(4) as u8),
            4 => Message::Votes(dice.0 as u32, dice.roll(2) == 0),
            5 | 6 => Message::Table(wild_table(dice), place),
            7 => Message::Start(dice.0, dice.roll(12) as u8, wild_table(dice)),
            8 => Message::Ask([Ask::Color(byte), Ask::Team(byte % 27), Ask::Ready(true), Ask::Watch, Ask::Name("x".repeat(byte as usize))][dice.roll(5)].clone()),
            9 | 10 => Message::Chat(place, dice.roll(3) as u8, "w".repeat(dice.roll(200))),
            11 => Message::Ping(dice.0 as u32),
            12 => Message::Pong(dice.0 as u32),
            13 => Message::Sorry(byte),
            14 => Message::Check(dice.roll(90) as u32, dice.0),
            _ => Message::Pings((0..dice.roll(LOBBY + 1)).map(|n| (n as u8, dice.0 as u16)).collect()),
        };
        let mut data = encode(&message)[4..].to_vec();
        if dice.roll(3) == 0 {
            let at = dice.roll(data.len());
            data[at] = byte;
        }
        decode(&data)
    }

    fn sample() -> Turn {
        let orders = vec![
            Order { army: 1, units: vec![1, 2, 700], act: Act::March { x: -5000, z: 77 } },
            Order { army: 1, units: vec![], act: Act::Halt },
            Order { army: 1, units: vec![], act: Act::Build { make: 2, turn: 3, x: -9, z: 8 } },
            Order { army: 1, units: vec![], act: Act::Train { site: 4, pick: 2 } },
            Order { army: 1, units: vec![], act: Act::Upgrade { site: 3 } },
            Order { army: 1, units: vec![5], act: Act::Duty { what: 2 } },
            Order { army: 1, units: vec![], act: Act::Cancel { site: 5 } },
            Order { army: 1, units: vec![], act: Act::Rally { site: 6, x: 1, z: -2 } },
            Order { army: 1, units: vec![3], act: Act::Gather { pile: 7 } },
            Order { army: 1, units: vec![3, 4], act: Act::Work { site: 8 } },
            Order { army: 1, units: vec![4], act: Act::Burn { target: 9 | sim::SITE } },
            Order { army: 1, units: vec![2, 6], act: Act::Enter { site: 7 } },
            Order { army: 1, units: vec![], act: Act::Out { site: 7 } },
            Order { army: 1, units: vec![3], act: Act::Aid { unit: 900 } },
            Order { army: 1, units: vec![], act: Act::Aim { site: 7, target: sim::SITE | 3 } },
            Order { army: 1, units: vec![2, 6], act: Act::Strike { target: 3 | sim::SITE } },
        ];
        Turn { tick: 9, check: Some((6, 0xDEAD_BEEF_0123)), orders }
    }

    fn body(turn: &Turn) -> Vec<u8> {
        encode(&Message::Turn(1, turn.clone()))[4..].to_vec()
    }

    fn turn(data: &[u8]) -> Option<Turn> {
        match decode(data)? {
            Message::Turn(1, turn) => Some(turn),
            _ => None,
        }
    }

    #[test]
    fn turns_survive_the_trip() {
        let data = body(&sample());
        let turn = turn(&data).unwrap();
        assert_eq!((turn.tick, turn.check, turn.orders.len()), (9, Some((6, 0xDEAD_BEEF_0123)), 16));
        assert!(turn.orders.iter().all(|o| o.army == 1));
        assert_eq!(body(&turn), data);
    }

    #[test]
    fn a_big_order_is_small_to_send() {
        let order = |units: Vec<u16>| Turn { tick: 90000, check: None, orders: vec![Order { army: 1, units, act: Act::March { x: -120000, z: 90000 } }] };
        assert!(body(&order((3000..3500).collect())).len() < 530);
        assert!(body(&Turn { tick: 90000, ..Default::default() }).len() < 10);
        let mixed = body(&order(vec![9, 2, 16383, 2]));
        assert_eq!(turn(&mixed).unwrap().orders[0].units, [2, 9, 16383]);
    }

    fn room() -> Table {
        let mut table = Table::new("");
        table.seat(1, FRIEND);
        table.welcome(7, "Zo\u{eb}");
        table.welcome(9, "Jo");
        table.sit(7, 1);
        table.watch(0);
        table.trade(1, 0);
        table.seats[1].ready = true;
        table.seat(3, 3);
        table.paint(0, 9);
        (table.plastic, table.most) = (10000, 10);
        table
    }

    #[test]
    fn the_lobby_survives_the_trip() {
        let data = encode(&Message::Table(room(), 1));
        assert!(matches!(decode(&data[4..]), Some(Message::Table(t, 1)) if t == room()));
        let data = encode(&Message::Start(7, 3, room()));
        assert!(matches!(decode(&data[4..]), Some(Message::Start(7, 3, t)) if t == room()));
        for ask in (0..TEAMS.len() as u8).map(Ask::Team).chain([Ask::Color(11), Ask::Ready(true), Ask::Ready(false), Ask::Watch, Ask::Name("Sam".into())]) {
            let data = encode(&Message::Ask(ask.clone()));
            assert!(matches!(decode(&data[4..]), Some(Message::Ask(a)) if a == ask));
        }
        let data = encode(&Message::Chat(2, TEAM, "hello\nyou".into()));
        assert!(matches!(decode(&data[4..]), Some(Message::Chat(2, TEAM, t)) if t == "helloyou"));
        assert!(decode(&encode(&Message::Chat(2, 3, "hello".into()))[4..]).is_none());
    }

    #[test]
    fn checks_and_departures_survive_the_trip() {
        assert!(matches!(decode(&encode(&Message::Check(80, 1 << 60))[4..]), Some(Message::Check(80, s)) if s == 1 << 60));
        assert!(matches!(decode(&encode(&Message::Gone(6, 3))[4..]), Some(Message::Gone(6, 3))));
        assert!(decode(&encode(&Message::Gone(PLACES as u8, 3))[4..]).is_none());
        assert!(decode(&encode(&Message::Ask(Ask::Team(TEAMS.len() as u8)))[4..]).is_none());
        let pings: Vec<(u8, u16)> = (0..LOBBY as u8).map(|n| (n * 16, n as u16 * 4000)).collect();
        let data = encode(&Message::Pings(pings.clone()));
        assert!(matches!(decode(&data[4..]), Some(Message::Pings(p)) if p == pings));
        assert!(decode(&data[4..data.len() - 1]).is_none());
        assert!(decode(&encode(&Message::Pings(vec![(1, 1); LOBBY + 1]))[4..]).is_none());
    }

    #[test]
    fn nobody_can_send_an_army_away() {
        let turn = Turn { orders: vec![Order { army: 1, units: vec![], act: Act::Leave }], ..Default::default() };
        assert!(decode(&body(&turn)).is_none());
    }

    #[test]
    fn whatever_happens_in_a_lobby_it_can_be_sent() {
        let mut random = 5u64;
        let mut pick = |most: usize| {
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (random >> 33) as usize % most
        };
        let names = ["", "Sam", "WWWWWWWWWWWWWWWW", "世界世界世界世界世界世界世界世界", "x\u{202e}y"];
        let mut table = Table::new("");
        for n in 0..60_000 {
            let place = pick(PLACES);
            let ask = match pick(5) {
                0 => Ask::Color(pick(256) as u8),
                1 => Ask::Team(pick(256) as u8),
                2 => Ask::Ready(pick(2) == 0),
                3 => Ask::Name(names[pick(names.len())].into()),
                _ => Ask::Watch,
            };
            match pick(10) {
                0 | 1 => _ = (1..=LOBBY as u8 + 4).find(|id| table.place(*id).is_none()).and_then(|id| table.welcome(id, names[pick(names.len())])),
                2 => table.open(place),
                3 => table.seat(pick(ARMIES), pick(5) as u8),
                4 => table.sit(pick(20) as u8, pick(ARMIES)),
                5 => table.trade(pick(ARMIES), pick(ARMIES)),
                6 => table.limit(pick(20000) as i32 - 5000, pick(2000)),
                _ if table.id(place).is_some() => table.ask(place, ask),
                _ => {}
            }
            let Some(Message::Table(got, 1)) = decode(&encode(&Message::Table(table.clone(), 1))[4..]) else { panic!("step {n}: {table:?}") };
            assert_eq!(got, table);
            let ids: Vec<u8> = (0..PLACES).filter_map(|p| table.id(p)).collect();
            assert!((1..ids.len()).all(|i| !ids[..i].contains(&ids[i])) && ids.contains(&HOST) && ids.len() <= LOBBY, "step {n}: {table:?}");
            let mut spots = table.start().spot;
            spots.sort_unstable();
            assert_eq!(spots, [0, 1, 2, 3], "step {n}: {table:?}");
        }
    }

    #[test]
    fn broken_messages_are_refused() {
        for data in [body(&sample()), encode(&Message::Table(room(), 1))[4..].to_vec(), encode(&Message::Start(7, 3, room()))[4..].to_vec()] {
            for size in 0..data.len() {
                assert!(decode(&data[..size]).is_none());
            }
        }
        let mut random = 7u32;
        for _ in 0..40000 {
            let mut junk: Vec<u8> = (0..random % 90 + 1).map(|i| {
                random = random.wrapping_mul(1664525).wrapping_add(1013904223 + i);
                (random >> 24) as u8
            }).collect();
            junk[0] %= 13;
            decode(&junk);
            random = random.wrapping_add(1);
        }
    }
}
