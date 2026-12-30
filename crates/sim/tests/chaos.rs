use sim::{ARMIES, Act, HALF_X, HALF_Z, ONE, Obstacle, Order, SITE, Skill, Start, World};

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }

    fn place(&mut self, half: i32, near: i32) -> i32 {
        match self.roll(12) {
            0 => [i32::MIN, i32::MAX, i32::MIN + 1, 0][self.roll(4)],
            1 => (self.roll(2) as i32 * 2 - 1) * (half * ONE - self.roll(3) as i32),
            2..=7 => near + (self.roll(80) as i32 - 40) * ONE,
            _ => (self.roll(half as usize * 2) as i32 - half) * ONE,
        }
    }

    fn number(&mut self, most: usize) -> u16 {
        if self.roll(15) == 0 { [0, u16::MAX, SITE, SITE - 1, most as u16][self.roll(5)] } else { self.roll(most + 2) as u16 }
    }

    fn target(&mut self, world: &World) -> u16 {
        if self.roll(2) == 0 { self.number(world.len()) } else { self.number(world.board().sites.len()) | SITE }
    }

    fn order(&mut self, world: &World) -> Order {
        let army = self.roll(ARMIES) as u8;
        let own: Vec<u16> = (0..world.len() as u16).filter(|&u| world.army(u as usize) == army).collect();
        let units = match self.roll(6) {
            0 => Vec::new(),
            1 => own,
            2 => (0..self.roll(20)).map(|_| self.number(world.len())).collect(),
            _ => own.into_iter().filter(|_| self.roll(3) == 0).collect(),
        };
        let homes: Vec<[i32; 2]> = world.board().sites.iter().filter(|s| s.army == army).map(|s| s.at).collect();
        let near = if homes.is_empty() { [0; 2] } else { homes[self.roll(homes.len())] };
        let (x, z) = (self.place(HALF_X, near[0]), self.place(HALF_Z, near[1]));
        let site = self.number(world.board().sites.len());
        let act = match self.roll(21) {
            0 => Act::Halt,
            1 => Act::March { x, z },
            2 => Act::Hunt { x, z },
            3..=5 => Act::Build { make: self.roll(9) as u8, turn: self.roll(5) as u8, x, z },
            6..=8 => Act::Train { site, pick: self.roll(9) as u8 },
            9 => Act::Cancel { site },
            10 => Act::Rally { site, x, z },
            11 => Act::Gather { pile: self.number(12) },
            12 => Act::Work { site },
            13 => Act::Upgrade { site },
            14 => Act::Duty { what: self.roll(3) as u8 },
            15 => Act::Burn { target: self.target(world) },
            16 => [Act::Enter { site }, Act::Out { site }][self.roll(2)],
            17 => Act::Call { what: self.roll(3) as u8, x, z },
            18 => Act::Aid { unit: self.number(world.len()) },
            19 => Act::Aim { site, target: self.target(world) },
            _ => Act::Strike { target: self.target(world) },
        };
        let act = if self.roll(4000) == 0 { Act::Leave } else { act };
        Order { army, units, act }
    }
}

fn begin(dice: &mut Dice, seed: u64) -> World {
    let book = |x: i32, z: i32| Obstacle::Rect { x: x * ONE, z: z * ONE, half_x: 11 * ONE, half_z: 8 * ONE, cos: ONE, sin: 0 };
    let piles: Vec<[i32; 2]> = [[-126, -6], [-84, 62], [-20, 50], [126, 6], [84, -62], [20, -50]].iter().map(|p| p.map(|v| v * ONE)).collect();
    let skills = [Skill::Person, Skill::Person, Skill::Hard, Skill::Easy, Skill::Empty];
    let start = Start {
        ai: std::array::from_fn(|n| if n < 2 && seed % 8 > 0 { Skill::Person } else { skills[dice.roll(5)] }),
        team: std::array::from_fn(|n| if n < 2 { n as u8 } else { dice.roll(ARMIES) as u8 }),
        spot: [[0, 1, 2, 3], [3, 1, 0, 2]][dice.roll(2)],
        plastic: [0, 400, 10000][dice.roll(3)],
        most: [10, 500, 1000][dice.roll(3)],
        trucks: dice.roll(4),
        soldiers: dice.roll(30),
        fog: dice.roll(2) == 0,
    };
    let mut world = World::with_bases(&[book(-40, -20), book(40, 20)], &piles, [-118 * ONE, 34 * ONE], seed, start);
    if dice.roll(2) == 0 {
        world.gift(100_000);
    }
    if dice.roll(2) == 0 {
        world.ration(30 + dice.roll(30));
    }
    world
}

fn riot(seed: u64, ticks: usize) {
    let (mut a, mut b) = (begin(&mut Dice(seed), seed), begin(&mut Dice(seed), seed));
    let mut dice = Dice(seed ^ 0xABCD_EF01);
    for tick in 0..ticks {
        let count = if dice.roll(40) == 0 { 30 } else { dice.roll(3) };
        let orders: Vec<Order> = (0..count).map(|_| dice.order(&a)).collect();
        a.step(&orders);
        b.step(&orders);
        assert!(tick % 50 > 0 || a.checksum() == b.checksum(), "seed {seed}, tick {tick}");
        for (i, p) in a.positions().iter().enumerate().filter(|(i, _)| a.alive(*i)) {
            assert!(p[0].abs() <= HALF_X * ONE && p[1].abs() <= HALF_Z * ONE, "seed {seed}, tick {tick}, {i} at {p:?}");
        }
        assert!(a.board().plastic.iter().all(|p| *p >= 0), "seed {seed}, tick {tick}, {:?}", a.board().plastic);
    }
}

fn riots(seeds: std::ops::Range<u64>, ticks: usize) {
    let next = std::sync::atomic::AtomicU64::new(seeds.start);
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                loop {
                    let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if n >= seeds.end {
                        return;
                    }
                    riot(n * 7919 + 1, ticks);
                }
            });
        }
    });
}

#[test]
fn an_army_never_runs_out_of_soldiers_to_make() {
    let start = Start { ai: [Skill::Person; ARMIES], team: [0, 1, 2, 3], spot: [0, 1, 2, 3], plastic: 0, most: 500, trucks: 1, soldiers: 24, fog: false };
    let mut world = World::with_bases(&[], &[[-126 * ONE, -6 * ONE]], [-118 * ONE, 34 * ONE], 5, start);
    world.gift(1_000_000);
    world.ration(26);
    let site = world.board().sites.iter().position(|s| s.army == 0).unwrap() as u16;
    let train = Order { army: 0, units: Vec::new(), act: Act::Train { site, pick: 0 } };
    world.step(&[train.clone(), train.clone(), train.clone()]);
    (0..2000).for_each(|_| world.step(&[]));
    let count = world.board().count[0];
    assert_eq!((count, world.board().sites[site as usize].queue), (26, 2), "whoever has no room yet waits in the queue");
    let foe = world.board().sites.iter().find(|s| s.army == 1).unwrap().at;
    let all: Vec<u16> = (0..world.len() as u16).filter(|&u| world.army(u as usize) == 0).collect();
    world.step(&[Order { army: 0, units: all, act: Act::Hunt { x: foe[0], z: foe[1] } }]);
    for _ in 0..12_000 {
        world.step(&[]);
        if world.board().sites[site as usize].queue == 0 {
            break;
        }
    }
    let used = (0..world.len()).filter(|&u| world.army(u) == 0).count();
    assert_eq!((world.board().sites[site as usize].queue, used), (0, 26), "the fallen make room");
}

#[test]
fn wild_orders_never_break_a_battle() {
    riots(0..24, 1500);
}

#[test]
#[ignore]
fn wild_orders_never_break_a_battle_for_long() {
    let from = std::env::var("FROM").ok().and_then(|v| v.parse().ok()).unwrap_or(100);
    riots(from..from + 200, 6000);
}
