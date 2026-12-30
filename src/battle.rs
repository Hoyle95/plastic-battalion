use crate::link::Link;
use crate::colors::{Colors, USUAL, tints};
use crate::scene::Scene;
use kit::math::Vec3;
use sim::{ARMIES, Board, Event, FALLEN, HALF_X, HALF_Z, Memory, ONE, Order, SIGHT_X, SIGHT_Z, Rules, Start, TICKS_PER_SECOND, UnitView, World};
use std::sync::mpsc::{Receiver, Sender, channel};

const TICK: f32 = 1.0 / TICKS_PER_SECOND as f32;
pub const SEED: u64 = 20261222;
const HEALED: f32 = 3.0;
const DEEP: f32 = 9.0;
const POCKET: i32 = 4;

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
        Setup { waves: true, watch: true, seed, ..Setup::new(0, Rules { roam: [false; 2], fight: true }) }
    }

    pub fn stage(self, scenes: &[Scene; 2]) -> &Scene {
        &scenes[(self.count == 0) as usize]
    }
}

struct Work {
    side: Option<u8>,
    board: Board,
    events: Vec<Event>,
    space: Vec<UnitView>,
    vigor: Vec<u8>,
    orders: Vec<Order>,
}

struct Done {
    vigor: Vec<u8>,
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
    vigor: Vec<u8>,
    healing: Vec<f32>,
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
    pub haze: Vec<f32>,
    pub smoke: Vec<f32>,
    tick: u32,
    planned: u32,
    working: bool,
    known: Option<(u32, u64)>,
    check: Option<(u32, u64)>,
    spare: Option<(Vec<UnitView>, Vec<Order>, Vec<Event>, Board, Vec<u8>)>,
}

impl Battle {
    pub fn new(setup: Setup, scene: &Scene, version: u64, link: Option<Link>) -> Battle {
        let Setup { count, rules, start, watch, waves, colors, seed } = setup;
        let (send, work) = channel::<Work>();
        let (finish, receive) = channel::<Done>();
        let based = count == 0;
        let mut world = if waves { World::with_waves(&scene.obstacles, &scene.heaps, &scene.prizes, scene.home, seed) } else if based { World::with_prizes(&scene.obstacles, &scene.heaps, &scene.prizes, scene.home, seed, start) } else { World::new(count, &scene.obstacles, seed, rules) };
        if based && link.is_none() && std::env::args().any(|a| a == "--rich") {
            world.gift(20000);
        }
        if based && link.is_none() && std::env::args().any(|a| a == "--parade") {
            world.parade();
        }
        if based && link.is_none() && std::env::args().any(|a| a == "--towers") {
            world.towers(3);
        }
        if based && link.is_none() && std::env::args().any(|a| a == "--dugout") {
            world.dugout();
        }
        if based && link.is_none() && std::env::args().any(|a| a == "--workshop") {
            world.workshop();
        }
        if based && link.is_none() && std::env::args().any(|a| a == "--scuffle") {
            world.scuffle();
        }
        if based && link.is_none() && std::env::args().any(|a| a == "--dug") {
            world.dig();
        }
        let mut units = Vec::with_capacity(count);
        world.view(&mut units);
        let watching = watch || link.as_ref().is_some_and(|l| l.watching());
        let side = if watching { start.armies().next().unwrap_or(0) } else { link.as_ref().map_or(0, |l| l.side) };
        let mut board = world.board().clone();
        let mut memory = Memory::default();
        if !watching {
            world.veil(side, &mut memory, &mut units, &mut board, &mut Vec::new());
        }
        crate::log::side("battle", move || {
            let mut tick = 0;
            while let Ok(Work { side, space: mut units, mut orders, mut events, mut board, mut vigor }) = work.recv() {
                let start = std::time::Instant::now();
                world.step(&orders);
                world.view(&mut units);
                world.vigor(&mut vigor);
                orders.clear();
                events.clear();
                board.clone_from(world.board());
                events.extend_from_slice(world.events());
                if let Some(side) = side {
                    world.veil(side, &mut memory, &mut units, &mut board, &mut events);
                }
                let check = (tick % 20 == 0).then(|| (tick, world.checksum()));
                tick += 1;
                let cost = start.elapsed().as_secs_f32() * 1000.0;
                if finish.send(Done { units, orders, events, cost, check, board, vigor }).is_err() {
                    break;
                }
            }
        });
        let mut battle = Battle {
            send,
            receive,
            orders: Vec::with_capacity(8),
            chosen: vec![false; units.len()],
            vigor: vec![255; units.len()],
            healing: Vec::new(),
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
            haze: vec![0.0; SIGHT_X * SIGHT_Z],
            smoke: vec![0.0; SIGHT_X * SIGHT_Z],
            tick: 0,
            planned: 0,
            working: false,
            check: None,
            known: None,
            spare: Some((Vec::with_capacity(count), Vec::with_capacity(8), Vec::new(), Board::default(), Vec::new())),
        };
        battle.lift_haze(1.0);
        battle.dispatch();
        battle
    }

    pub fn skip(&mut self, seconds: u32) {
        for _ in 0..seconds * TICKS_PER_SECOND {
            self.clock = TICK;
            self.update(0.0);
        }
        self.events.clear();
        self.lift_haze(1.0);
    }

    pub fn fogged(&self) -> bool {
        self.board.fog && !self.watching
    }

    pub fn sees(&self, cell: usize) -> bool {
        !self.fogged() || self.board.sight[cell] & 1 << self.board.team[self.side as usize] != 0
    }

    pub fn explored(&self, at: [i32; 2]) -> bool {
        let cell = |v: i32, half: i32, most: usize| ((v + half * ONE).max(0) / (3 * ONE)).min(most as i32 - 1) as usize;
        !self.fogged() || self.known(cell(at[0], HALF_X, SIGHT_X) + cell(at[1], HALF_Z, SIGHT_Z) * SIGHT_X)
    }

    fn known(&self, cell: usize) -> bool {
        self.board.explored.get(cell).is_some_and(|k| k & 1 << self.board.team[self.side as usize] != 0)
    }

    fn lift_smoke(&mut self, part: f32) {
        let open = !self.fogged();
        let deep = |x: usize, z: usize| x + z * SIGHT_X;
        let known = |x: i32, z: i32| (0..SIGHT_X as i32).contains(&x) && (0..SIGHT_Z as i32).contains(&z) && self.known(deep(x as usize, z as usize));
        let pocket = |n: usize| {
            let (x, z) = ((n % SIGHT_X) as i32, (n / SIGHT_X) as i32);
            let reach = |dx: i32, dz: i32| (1..=POCKET).any(|k| known(x + dx * k, z + dz * k));
            reach(-1, 0) && reach(1, 0) || reach(0, -1) && reach(0, 1)
        };
        let mut away: Vec<f32> = (0..self.smoke.len()).map(|n| if open || self.known(n) || pocket(n) { 0.0 } else { DEEP }).collect();
        for z in 0..SIGHT_Z {
            for x in 0..SIGHT_X {
                let near = away[deep(x.saturating_sub(1), z)].min(away[deep(x, z.saturating_sub(1))]) + 1.0;
                away[deep(x, z)] = away[deep(x, z)].min(near);
            }
        }
        for z in (0..SIGHT_Z).rev() {
            for x in (0..SIGHT_X).rev() {
                let near = away[deep((x + 1).min(SIGHT_X - 1), z)].min(away[deep(x, (z + 1).min(SIGHT_Z - 1))]) + 1.0;
                away[deep(x, z)] = away[deep(x, z)].min(near);
            }
        }
        let thick = |x: usize, z: usize| match away[deep(x, z)] {
            d if d < 0.5 => 0.0,
            d => 0.5 + 0.5 * (d - 1.0) / (DEEP - 1.0),
        };
        for z in 0..SIGHT_Z {
            let (up, down) = (z.saturating_sub(1), (z + 1).min(SIGHT_Z - 1));
            for x in 0..SIGHT_X {
                let (left, right) = (x.saturating_sub(1), (x + 1).min(SIGHT_X - 1));
                let side = thick(left, z) + thick(right, z) + thick(x, up) + thick(x, down);
                let edge = thick(left, up) + thick(right, up) + thick(left, down) + thick(right, down);
                let goal = (thick(x, z) * 4.0 + side * 2.0 + edge) / 16.0;
                let now = &mut self.smoke[deep(x, z)];
                *now += (goal - *now) * part;
            }
        }
    }

    fn lift_haze(&mut self, part: f32) {
        if self.board.fog || self.smoke.iter().any(|s| *s > 0.0) {
            self.lift_smoke(part);
        }
        let (sight, team, open) = (&self.board.sight, self.board.team[self.side as usize], !self.fogged());
        let seen = |x: usize, z: usize| (open || sight[x + z * SIGHT_X] & 1 << team != 0) as u32 as f32;
        for z in 0..SIGHT_Z {
            let (up, down) = (z.saturating_sub(1), (z + 1).min(SIGHT_Z - 1));
            for x in 0..SIGHT_X {
                let (left, right) = (x.saturating_sub(1), (x + 1).min(SIGHT_X - 1));
                let side = seen(left, z) + seen(right, z) + seen(x, up) + seen(x, down);
                let edge = seen(left, up) + seen(right, up) + seen(left, down) + seen(right, down);
                let goal = 1.0 - (seen(x, z) * 4.0 + side * 2.0 + edge) / 16.0;
                let now = &mut self.haze[x + z * SIGHT_X];
                *now += (goal - *now) * part;
            }
        }
    }

    pub fn order(&mut self, order: Order) {
        if !self.watching && !self.board.out[self.side as usize] {
            if !matches!(order.act, sim::Act::March { .. } | sim::Act::Hunt { .. } | sim::Act::Strike { .. } | sim::Act::Halt) {
                crate::log::note(&format!("Step {}, {} units: {:?}", self.tick, order.units.len(), order.act));
            }
            self.orders.push(order);
        }
    }

    pub fn report(&self) -> String {
        let b = &self.board;
        let mut text = format!("Step {}, battle part {:.2} ms, army {} is ours", self.tick, self.cost, self.side);
        if let Some((step, sum)) = self.known {
            text += &format!(", checksum {sum:x} at step {step}");
        }
        for army in (0..ARMIES).filter(|a| *a == self.side as usize || !self.shared() || !self.fogged()) {
            let sites: Vec<String> = b.sites.iter().filter(|s| s.army as usize == army && s.alive()).map(|s| format!("{:?} {}{}", s.make, s.level, if s.ready() { "" } else { " unfinished" })).collect();
            if b.count[army] > 0 || !sites.is_empty() {
                text += &format!("; army {army} team {}: {} plastic, {} units, [{}]", b.team[army], b.plastic[army], b.count[army], sites.join(", "));
            }
        }
        text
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
        let Some((space, empty, events, board, vigor)) = self.spare.take() else { return };
        let orders = next.unwrap_or_else(|| std::mem::replace(&mut self.orders, empty));
        let side = (!self.watching).then_some(self.side);
        let _ = self.send.send(Work { side, space, orders, events, board, vigor });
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
        if self.board.fog && dt > 0.0 || self.haze.iter().any(|h| *h > 0.01) {
            self.lift_haze(1.0 - (-dt * 5.0).exp());
        }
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
                self.known = done.check;
            }
            let space = std::mem::replace(&mut self.units, done.units);
            let board = std::mem::replace(&mut self.board, done.board);
            let vigor = std::mem::replace(&mut self.vigor, done.vigor);
            self.spare = Some((space, done.orders, done.events, board, vigor));
            self.heal();
            self.mark();
            self.dispatch();
        }
    }

    fn heal(&mut self) {
        self.healing.resize(self.units.len(), 0.0);
        for ((left, u), vigor) in self.healing.iter_mut().zip(&self.units).zip(&self.vigor) {
            *left = match (u.figure, vigor) {
                (FALLEN, _) => 0.0,
                (_, 255) => (*left - TICK).max(0.0),
                _ => HEALED,
            };
        }
    }

    pub fn hurt(&self) -> impl Iterator<Item = (usize, f32, f32)> {
        self.healing.iter().enumerate().filter(|(_, left)| **left > 0.0).map(|(i, left)| (i, self.vigor[i] as f32 / 255.0, (left * 2.0).min(1.0)))
    }

    fn mark(&mut self) {
        self.chosen.resize(self.units.len(), false);
        for u in self.board.sites.iter().flat_map(|s| s.guard.into_iter().chain(s.crew)).filter(|u| (*u as usize) < self.units.len()) {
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

    pub fn ailing(&self, i: usize) -> bool {
        self.vigor.get(i).is_some_and(|v| *v < 255) && self.units[i].figure != FALLEN
    }

    pub fn vigor(&self, i: usize) -> u8 {
        self.vigor.get(i).copied().unwrap_or(255)
    }

    pub fn posted(&self, i: usize) -> bool {
        self.board.sites.iter().any(|s| s.guard == Some(i as u16) || s.crew.contains(&(i as u16)))
    }

    pub fn lift(&self, i: usize) -> f32 {
        let [a, b] = self.units[i].high();
        a + (b - a) * self.blend()
    }

    pub fn melting(&self, site: u16) -> usize {
        self.board.hoses.iter().filter(|h| h.prey == Some(site | sim::SITE) && self.units[h.unit as usize].army & 127 == self.side).count()
    }

    pub fn besieged(&self, site: &sim::Site) -> bool {
        let at = site.at.map(|v| v as f32 / sim::ONE as f32);
        let reach = sim::ALARM as f32 / sim::ONE as f32;
        self.units.iter().any(|u| u.figure != FALLEN && !matches!(u.figure & 15, 7 | 10) && self.foe(u.army) && (u.to[0] - at[0]).hypot(u.to[1] - at[1]) < reach)
    }

    pub fn winner(&self) -> Option<u8> {
        if self.based {
            return self.board.over;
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
    use sim::{Skill, ways};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn count(usual: u64) -> u64 {
        std::env::var("PB_MATCHES").ok().and_then(|n| n.parse().ok()).unwrap_or(usual)
    }

    fn matches(count: u64, start: Start) -> Vec<Option<(u32, u8, usize)>> {
        let scene = Scene::corners();
        let (next, ends) = (AtomicU64::new(0), Mutex::new(Vec::new()));
        let play = || loop {
            let n = next.fetch_add(1, Ordering::Relaxed);
            if n >= count {
                return;
            }
            let mut world = World::with_prizes(&scene.obstacles, &scene.heaps, &scene.prizes, scene.home, 47 + n * 991, start);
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
    fn full_trucks_never_wait_to_unload() {
        use sim::{Act, Kind, Make, ONE, Order};
        let scene = Scene::corners();
        let next = AtomicU64::new(0);
        let play = || loop {
            let seed = next.fetch_add(1, Ordering::Relaxed);
            if seed >= 40 {
                return;
            }
            let mut dice = seed * 7919 + 1;
            let mut roll = |n: u64| {
                dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (dice >> 33) % n
            };
            let start = Start { ai: [Skill::Person, Skill::Person, Skill::Empty, Skill::Empty], ..Start::default() };
            let mut world = World::with_prizes(&scene.obstacles, &scene.heaps, &scene.prizes, scene.home, seed, start);
            let mut still = vec![0; 400];
            let most = still.len();
            for tick in 0..9600 {
                let mut orders = Vec::new();
                if roll(300) == 0 {
                    let make = [Make::Barracks, Make::Depot, Make::Tower][roll(3) as usize] as u8;
                    let [x, z] = world.board().sites[0].at.map(|v| v + (roll(70) as i32 - 35) * ONE);
                    let units = (0..world.len()).filter(|&i| world.army(i) == 0 && world.alive(i) && world.kind(i) == Kind::Truck && roll(2) == 0).map(|i| i as u16).collect();
                    orders.push(Order { army: 0, units, act: Act::Build { make, turn: 0, x, z } });
                }
                if roll(400) == 0 {
                    orders.push(Order { army: 0, units: Vec::new(), act: Act::Train { site: roll(world.board().sites.len() as u64) as u16, pick: 0 } });
                }
                world.step(&orders);
                for h in world.board().hoses.iter().filter(|h| (h.unit as usize) < most) {
                    let i = h.unit as usize;
                    let waits = h.load > 0 && h.flow.is_none() && world.gap(i) < ONE as i64;
                    still[i] = if waits { still[i] + 1 } else { 0 };
                    assert!(still[i] < 120, "seed {seed}, tick {tick}: truck {i} stands still with {} on board", h.load);
                }
            }
        };
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(play);
            }
        });
    }

    #[test]
    #[ignore]
    fn two_armies_are_fair_wherever_they_start() {
        for spot in [[0, 1, 2, 3], [0, 2, 1, 3], [0, 3, 1, 2]] {
            let all = count(192);
            let ends = matches(all, Start { ai: [Skill::Normal, Skill::Normal, Skill::Empty, Skill::Empty], spot, ..Start::default() });
            let mut minutes: Vec<_> = ends.iter().flatten().map(|e| e.0).collect();
            minutes.sort_unstable();
            let first = ends.iter().flatten().filter(|e| e.1 == 0).count();
            println!("places {:?}: {} finished, the first won {first}, middle {} minutes, longest {:?}", &spot[..2], minutes.len(), minutes[minutes.len() / 2], minutes.last());
            assert!(all < 192 || minutes.len() >= 190 && (72..=120).contains(&first));
        }
    }

    #[test]
    #[ignore]
    fn every_corner_is_fair() {
        for (team, sides) in [([0, 1, 2, 3], 4), ([0, 1, 0, 1], 2), ([0, 0, 1, 1], 2)] {
            let all = count(480);
            let ends = matches(all, Start { ai: [Skill::Normal; ARMIES], team, ..Start::default() });
            let mut wins = vec![0; sides];
            ends.iter().flatten().for_each(|e| wins[e.1 as usize] += 1);
            let mut minutes: Vec<_> = ends.iter().flatten().map(|e| e.0).collect();
            minutes.sort_unstable();
            let made = ends.iter().flatten().map(|e| e.2).max();
            println!("teams {team:?}: {} finished, {} over 30 minutes, {} over 45, wins {wins:?}, middle {} minutes, longest {:?}, most made {made:?}", minutes.len(), minutes.iter().filter(|m| **m >= 30).count(), minutes.iter().filter(|m| **m >= 45).count(), minutes[minutes.len() / 2], minutes.last());
            assert!(all < 480 || minutes.len() >= 478 && wins.iter().all(|w| (480 / sides * 3 / 4..=480 / sides * 5 / 4).contains(w)));
        }
    }

    fn learner(ai: [Skill; ARMIES], seed: u64, minutes: u64) -> (Option<u64>, i32, usize, usize, bool) {
        use sim::{Act, Kind, Make};
        let scene = Scene::corners();
        let mut world = World::with_prizes(&scene.obstacles, &scene.heaps, &scene.prizes, scene.home, seed, Start { ai, plastic: 3000, trucks: 3, soldiers: 6, ..Start::default() });
        let trucks: Vec<u16> = (0..world.len()).filter(|&i| world.army(i) == 0 && world.kind(i) == Kind::Truck).map(|i| i as u16).collect();
        for (make, x, z) in [(Make::Barracks, 26, 0), (Make::Depot, 0, 22), (Make::Tower, 26, -20), (Make::Tower, 44, 0), (Make::Barracks, 0, -24)] {
            let act = Act::Build { make: make as u8, turn: 0, x: scene.home[0] + x * ONE, z: scene.home[1] + z * ONE };
            world.step(&[Order { army: 0, units: trucks.clone(), act }]);
        }
        let own = |w: &World| w.board().sites.iter().filter(|s| s.army == 0 && s.alive()).count();
        assert!(own(&world) >= 5, "{}", own(&world));
        let (mut first, mut worst) = (None, 100);
        for t in 0..minutes * 1200 {
            world.step(&[]);
            if first.is_none() && world.board().sites.iter().any(|s| s.army == 0 && s.hurt()) {
                first = Some(t / 1200);
            }
            let quarters = world.board().sites.iter().filter(|s| s.army == 0 && s.make == Make::Quarters).map(|s| s.health * 100 / s.most()).max();
            worst = worst.min(quarters.unwrap_or(0));
        }
        let army = (0..world.len()).filter(|&i| world.alive(i) && world.army(i) == 1).count();
        (first, worst, own(&world), army, world.board().over.is_some())
    }

    #[test]
    fn an_easy_computer_attacks_but_leaves_a_base() {
        use Skill::{Easy, Empty, Normal, Person};
        let kinds = [[Person, Easy, Empty, Empty], [Person, Easy, Easy, Easy], [Person, Normal, Empty, Empty]];
        let ends: Vec<_> = std::thread::scope(|s| {
            let all: Vec<_> = [(0, 31), (0, 1022), (0, 2013), (1, 31), (1, 1022), (1, 2013), (2, 31)].map(|(k, seed)| (k, s.spawn(move || learner(kinds[k], seed, 30)))).into_iter().collect();
            all.into_iter().map(|(k, t)| (k, t.join().unwrap())).collect()
        });
        println!("who, (first hit, worst headquarters, buildings left, their army, over): {ends:?}");
        assert!(ends.iter().filter(|e| e.0 < 2 && e.1.0.is_some()).count() >= 5);
        for (k, (first, worst, left, army, over)) in ends {
            if k == 2 {
                assert!(over && left == 0, "a normal computer still wins");
            } else {
                assert!(first.is_none_or(|m| m >= 7) && worst > 30 && left >= 2 && army <= 100 && !over);
            }
        }
    }

    #[test]
    fn a_team_shares_its_view_and_what_it_found() {
        let scene = Scene::corners();
        let ai = [Skill::Person, Skill::Normal, Skill::Hard, Skill::Hard];
        let start = Start { ai, team: [0, 1, 0, 1], ..Start::default() };
        let mut world = World::with_prizes(&scene.obstacles, &scene.heaps, &scene.prizes, scene.home, 5, start);
        let view = |world: &World, side: u8, memory: &mut Memory| {
            let (mut units, mut board) = (Vec::new(), world.board().clone());
            world.view(&mut units);
            world.veil(side, memory, &mut units, &mut board, &mut Vec::new());
            (units.iter().map(|u| u.figure).collect::<Vec<_>>(), board.sight, board.explored)
        };
        let mut memories: [Memory; ARMIES] = Default::default();
        let count = |cells: &[u8]| cells.iter().filter(|c| **c != 0).count();
        let mut first = 0;
        for tick in 0..6000 {
            world.step(&[]);
            if tick % 500 == 4 {
                let seen: Vec<_> = (0..ARMIES).map(|a| view(&world, a as u8, &mut memories[a])).collect();
                assert!(seen[0] == seen[2] && seen[1] == seen[3] && seen[0] != seen[1], "at {tick}");
                first = if first == 0 { count(&seen[0].2) } else { first };
                assert!(count(&seen[0].2) >= count(&seen[0].1) && count(&seen[0].2) >= first);
            }
        }
        let last = view(&world, 0, &mut memories[0]).2;
        assert!(count(&last) > first + 200, "the ally's travels cleared nothing for a player who stayed at home");
        let ally = [scene.home[0] * ways(2)[0], scene.home[1] * ways(2)[1]];
        let mut battle = Battle::new(Setup { start, ..Setup::new(0, crate::GAME) }, &scene, 0, None);
        battle.skip(1);
        assert!(battle.explored(ally) && !battle.explored([-ally[0], ally[1]]));
    }

    #[test]
    fn spectators_see_the_whole_table_from_the_start() {
        let scene = Scene::corners();
        let start = Start { ai: [Skill::Normal; ARMIES], ..Start::default() };
        let mut battle = Battle::new(Setup { start, watch: true, ..Setup::new(0, crate::GAME) }, &scene, 0, None);
        for _ in 0..3 {
            assert!(battle.smoke.iter().chain(&battle.haze).all(|s| *s == 0.0));
            assert!((0..ARMIES as u8).all(|a| battle.explored([0, 1].map(|i| scene.home[i] * ways(a)[i])) && battle.units.iter().any(|u| u.army == a && u.figure != FALLEN)));
            battle.skip(20);
        }
    }

    #[test]
    fn smoke_never_comes_back() {
        let scene = Scene::corners();
        let mut battle = Battle::new(Setup::new(0, crate::GAME), &scene, 0, None);
        battle.skip(2);
        let home = scene.home;
        let away = [-home[0], -home[1]];
        let cell = |p: [i32; 2]| ((p[0] + HALF_X * ONE) / (3 * ONE)) as usize + ((p[1] + HALF_Z * ONE) / (3 * ONE)) as usize * SIGHT_X;
        assert!(battle.explored(home) && !battle.explored(away));
        assert!(battle.smoke[cell(home)] < 0.01 && battle.smoke[cell(away)] > 0.99);
        battle.board.sight.iter_mut().for_each(|s| *s = 0);
        battle.lift_haze(1.0);
        assert!(battle.explored(home) && battle.smoke[cell(home)] < 0.01, "the smoke came back");
        assert!(battle.haze[cell(home)] > 0.99, "ground out of sight is dark");
        battle.spectate();
        battle.lift_haze(1.0);
        assert!(battle.smoke.iter().all(|s| *s < 0.01), "spectators see everything");
    }

    #[test]
    fn a_health_bar_goes_a_while_after_healing() {
        let mut battle = Battle::new(Setup::new(0, Rules { roam: [false; 2], fight: true }), &Scene::corners(), 0, None);
        let shown = |b: &Battle| b.hurt().find(|h| h.0 == 0);
        let pass = |b: &mut Battle, seconds: f32| (0..(seconds / TICK) as usize).for_each(|_| b.heal());
        assert!(battle.units[0].figure != FALLEN);
        pass(&mut battle, 1.0);
        assert_eq!(shown(&battle), None);
        battle.vigor[0] = 51;
        pass(&mut battle, 60.0);
        assert_eq!(shown(&battle), Some((0, 0.2, 1.0)));
        battle.vigor[0] = 255;
        pass(&mut battle, 2.0);
        assert_eq!(shown(&battle), Some((0, 1.0, 1.0)));
        pass(&mut battle, 1.2);
        assert_eq!(shown(&battle), None);
        battle.vigor[0] = 51;
        battle.heal();
        battle.units[0].figure = FALLEN;
        battle.heal();
        assert_eq!(shown(&battle), None);
    }
}
