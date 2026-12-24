use crate::link::Link;
use crate::colors::{Colors, USUAL, tints};
use crate::scene::Scene;
use kit::math::Vec3;
use sim::{ARMIES, Board, Event, FALLEN, MOUNTED, ONE, Order, Rules, Start, TICKS_PER_SECOND, UnitView, World};
use std::sync::mpsc::{Receiver, Sender, channel};

const TICK: f32 = 1.0 / TICKS_PER_SECOND as f32;
pub const SEED: u64 = 20261222;

#[derive(Clone, Copy)]
pub struct Setup {
    pub count: usize,
    pub rules: Rules,
    pub start: Start,
    pub watch: bool,
    pub waves: bool,
    pub colors: Colors,
    pub seed: u64,
}

impl Setup {
    pub fn new(count: usize, rules: Rules) -> Setup {
        Setup { count, rules, start: Start::default(), watch: false, waves: false, colors: USUAL, seed: SEED }
    }

    pub fn backdrop(seed: u64) -> Setup {
        Setup { waves: true, seed, ..Setup::new(1, Rules { roam: [true; 2], fight: true }) }
    }

    pub fn stage(self, scenes: &[Scene; 2]) -> &Scene {
        &scenes[(self.count == 0) as usize]
    }
}

struct Work {
    board: Board,
    events: Vec<Event>,
    space: Vec<UnitView>,
    orders: Vec<Order>,
}

struct Done {
    board: Board,
    events: Vec<Event>,
    units: Vec<UnitView>,
    orders: Vec<Order>,
    cost: f32,
    check: Option<(u32, u64)>,
}

pub struct Battle {
    send: Sender<Work>,
    receive: Receiver<Done>,
    orders: Vec<Order>,
    chosen: Vec<bool>,
    pub units: Vec<UnitView>,
    pub events: Vec<Event>,
    pub board: Board,
    pub based: bool,
    pub waves: bool,
    pub version: u64,
    pub cost: f32,
    clock: f32,
    pub link: Option<Link>,
    pub side: u8,
    pub watching: bool,
    pub beaten: bool,
    pub colors: Colors,
    pub tints: [Vec3; ARMIES],
    tick: u32,
    planned: u32,
    working: bool,
    check: Option<(u32, u64)>,
    spare: Option<(Vec<UnitView>, Vec<Order>, Vec<Event>, Board)>,
}

impl Battle {
    pub fn new(setup: Setup, scene: &Scene, version: u64, link: Option<Link>) -> Battle {
        let Setup { count, rules, start, watch, waves, colors, seed } = setup;
        let (send, work) = channel::<Work>();
        let (finish, receive) = channel::<Done>();
        let based = count == 0;
        let mut world = if waves { World::with_waves(&scene.obstacles, seed) } else if based { World::with_bases(&scene.obstacles, &scene.heaps, scene.home, seed, start) } else { World::new(count, &scene.obstacles, seed, rules) };
        if based && link.is_none() && std::env::args().any(|a| a == "--rich") {
            world.gift(20000);
        }
        let mut units = Vec::with_capacity(count);
        world.view(&mut units);
        let board = world.board().clone();
        std::thread::spawn(move || {
            let mut tick = 0;
            while let Ok(Work { space: mut units, mut orders, mut events, mut board }) = work.recv() {
                let start = std::time::Instant::now();
                world.step(&orders);
                world.view(&mut units);
                orders.clear();
                events.clear();
                board.clone_from(world.board());
                events.extend_from_slice(world.events());
                let check = (tick % 20 == 0).then(|| (tick, world.checksum()));
                tick += 1;
                let cost = start.elapsed().as_secs_f32() * 1000.0;
                if finish.send(Done { units, orders, events, cost, check, board }).is_err() {
                    break;
                }
            }
        });
        let watching = watch || link.as_ref().is_some_and(|l| l.watching());
        let side = if watching { start.armies().next().unwrap_or(0) } else { link.as_ref().map_or(0, |l| l.side) };
        let mut battle = Battle {
            send,
            receive,
            orders: Vec::with_capacity(8),
            chosen: vec![false; units.len()],
            units,
            board,
            based,
            waves,
            events: Vec::new(),
            version,
            cost: 0.0,
            clock: 0.0,
            link,
            side,
            watching,
            beaten: false,
            colors,
            tints: tints(colors),
            tick: 0,
            planned: 0,
            working: false,
            check: None,
            spare: Some((Vec::with_capacity(count), Vec::with_capacity(8), Vec::new(), Board::default())),
        };
        battle.dispatch();
        battle
    }

    pub fn skip(&mut self, seconds: u32) {
        for _ in 0..seconds * TICKS_PER_SECOND {
            self.clock = TICK;
            self.update(0.0);
        }
        self.events.clear();
    }

    pub fn order(&mut self, order: Order) {
        if !self.watching && !self.board.out[self.side as usize] {
            self.orders.push(order);
        }
    }

    pub fn spectate(&mut self) {
        (self.watching, self.beaten) = (true, true);
        self.orders.clear();
        self.chosen.fill(false);
        self.mark();
    }

    fn dispatch(&mut self) {
        let next = match &mut self.link {
            None => None,
            Some(link) => {
                if self.planned == self.tick {
                    link.plan(self.tick, std::mem::take(&mut self.orders), self.check.take());
                    self.planned += 1;
                }
                match link.orders(self.tick) {
                    Some(orders) => Some(orders),
                    None => return,
                }
            }
        };
        let Some((space, empty, events, board)) = self.spare.take() else { return };
        let orders = next.unwrap_or_else(|| std::mem::replace(&mut self.orders, empty));
        let _ = self.send.send(Work { space, orders, events, board });
        self.tick += 1;
        self.working = true;
    }

    pub fn shared(&self) -> bool {
        self.link.as_ref().is_some_and(|l| l.shared() || l.trouble.is_some())
    }

    pub fn paused(&self) -> bool {
        self.link.as_ref().is_some_and(|l| l.paused())
    }

    pub fn trouble(&self) -> Option<&str> {
        self.link.as_ref().and_then(|l| l.trouble.as_deref())
    }

    pub fn update(&mut self, dt: f32) {
        if let Some(link) = &mut self.link {
            link.out = self.board.out;
            link.listen();
            if self.board.over.is_some() {
                link.finish();
            }
        }
        if self.trouble().is_some() || self.paused() {
            return;
        }
        let hurry = self.link.as_ref().map_or(1.0, |l| l.hurry());
        self.clock = (self.clock + dt * hurry).min(TICK * 4.0);
        while self.clock >= TICK {
            if !self.working {
                self.dispatch();
                if !self.working {
                    self.clock = TICK;
                    return;
                }
            }
            let Ok(done) = self.receive.recv() else { return };
            self.working = false;
            self.clock -= TICK;
            self.events.extend_from_slice(&done.events);
            self.cost += (done.cost - self.cost) * 0.1;
            if done.check.is_some() {
                self.check = done.check;
            }
            let space = std::mem::replace(&mut self.units, done.units);
            let board = std::mem::replace(&mut self.board, done.board);
            self.spare = Some((space, done.orders, done.events, board));
            self.mark();
            self.dispatch();
        }
    }

    fn mark(&mut self) {
        self.chosen.resize(self.units.len(), false);
        for u in self.board.sites.iter().filter_map(|s| s.guard) {
            self.chosen[u as usize] = false;
        }
        for (u, chosen) in self.units.iter_mut().zip(&mut self.chosen) {
            *chosen &= u.figure != FALLEN;
            u.army = u.army & 127 | (*chosen as u8) << 7;
        }
        self.version += 1;
    }

    pub fn choose(&mut self, units: &[u16], add: bool) {
        if !add {
            self.chosen.fill(false);
        }
        for &u in units {
            self.chosen[u as usize] = true;
        }
        self.mark();
    }

    pub fn drop(&mut self, unit: u16) {
        self.chosen[unit as usize] = false;
        self.mark();
    }

    pub fn truck(&self, i: usize) -> bool {
        self.units[i].figure & 15 == crate::scene::TRUCK && self.units[i].figure != FALLEN
    }

    pub fn posted(&self, i: usize) -> bool {
        self.board.sites.iter().any(|s| s.guard == Some(i as u16))
    }

    pub fn lift(&self, i: usize) -> f32 {
        let [a, b] = self.units[i].lift.map(|l| (l & !MOUNTED) as f32 / ONE as f32);
        a + (b - a) * self.blend()
    }

    pub fn melting(&self, site: u16) -> usize {
        self.board.hoses.iter().filter(|h| h.prey == Some(site | sim::SITE) && self.units[h.unit as usize].army & 127 == self.side).count()
    }

    pub fn besieged(&self, site: &sim::Site) -> bool {
        let at = site.at.map(|v| v as f32 / sim::ONE as f32);
        let reach = sim::ALARM as f32 / sim::ONE as f32;
        self.units.iter().any(|u| u.figure != FALLEN && u.figure & 15 != 7 && self.foe(u.army) && (u.to[0] - at[0]).hypot(u.to[1] - at[1]) < reach)
    }

    pub fn winner(&self) -> Option<u8> {
        if self.based {
            return self.board.over;
        }
        if self.waves {
            return None;
        }
        (0..2).find(|&a| self.living(1 - a) == 0)
    }

    pub fn foe(&self, army: u8) -> bool {
        self.board.foes(army & 127, self.side)
    }

    pub fn won(&self) -> Option<bool> {
        let team = self.board.team[self.side as usize];
        match self.winner() {
            Some(winner) => Some(self.watching || winner == team),
            None if self.watching => None,
            None => (self.based && self.board.out[self.side as usize]).then_some(false),
        }
    }

    pub fn living(&self, army: u8) -> usize {
        self.units.iter().filter(|u| u.army & 127 == army && u.figure != FALLEN).count()
    }

    pub fn chosen(&self, unit: u16) -> bool {
        self.chosen[unit as usize]
    }

    pub fn count(&self) -> usize {
        self.chosen.iter().filter(|c| **c).count()
    }

    pub fn picked(&self) -> Vec<u16> {
        (0..self.chosen.len()).filter(|&i| self.chosen[i]).map(|i| i as u16).collect()
    }

    pub fn place(&self, i: usize) -> [f32; 2] {
        let (u, t) = (&self.units[i], self.blend());
        [u.from[0] + (u.to[0] - u.from[0]) * t, u.from[1] + (u.to[1] - u.from[1]) * t]
    }

    pub fn blend(&self) -> f32 {
        (self.clock / TICK).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Skill;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn matches(count: u64, start: Start) -> Vec<Option<(u32, u8, usize)>> {
        let scene = Scene::corners();
        let (next, ends) = (AtomicU64::new(0), Mutex::new(Vec::new()));
        let play = || loop {
            let n = next.fetch_add(1, Ordering::Relaxed);
            if n >= count {
                return;
            }
            let mut world = World::with_bases(&scene.obstacles, &scene.heaps, scene.home, 47 + n * 991, start);
            let end = (0..72000).find_map(|t| {
                world.step(&[]);
                world.board().over.map(|team| (t / 1200, team, world.len()))
            });
            ends.lock().unwrap().push(end);
        };
        std::thread::scope(|s| {
            for _ in 0..12 {
                s.spawn(play);
            }
        });
        ends.into_inner().unwrap()
    }

    #[test]
    #[ignore]
    fn two_armies_are_fair_wherever_they_start() {
        for spot in [[0, 1, 2, 3], [0, 2, 1, 3], [0, 3, 1, 2]] {
            let ends = matches(192, Start { ai: [Skill::Normal, Skill::Normal, Skill::Empty, Skill::Empty], spot, ..Start::default() });
            let mut minutes: Vec<_> = ends.iter().flatten().map(|e| e.0).collect();
            minutes.sort_unstable();
            let first = ends.iter().flatten().filter(|e| e.1 == 0).count();
            println!("places {:?}: {} finished, the first won {first}, middle {} minutes, longest {:?}", &spot[..2], minutes.len(), minutes[minutes.len() / 2], minutes.last());
            assert!(minutes.len() >= 190 && (72..=120).contains(&first));
        }
    }

    #[test]
    #[ignore]
    fn every_corner_is_fair() {
        for (team, sides) in [([0, 1, 2, 3], 4), ([0, 1, 0, 1], 2), ([0, 0, 1, 1], 2)] {
            let ends = matches(480, Start { ai: [Skill::Normal; ARMIES], team, ..Start::default() });
            let mut wins = vec![0; sides];
            ends.iter().flatten().for_each(|e| wins[e.1 as usize] += 1);
            let mut minutes: Vec<_> = ends.iter().flatten().map(|e| e.0).collect();
            minutes.sort_unstable();
            let made = ends.iter().flatten().map(|e| e.2).max();
            println!("teams {team:?}: {} finished, wins {wins:?}, middle {} minutes, longest {:?}, most made {made:?}", minutes.len(), minutes[minutes.len() / 2], minutes.last());
            assert!(minutes.len() >= 478 && wins.iter().all(|w| (480 / sides * 3 / 4..=480 / sides * 5 / 4).contains(w)));
        }
    }
}
