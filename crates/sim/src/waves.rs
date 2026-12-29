use crate::base::{Job, Truck};
use crate::burner::Menace;
use crate::*;

const CROWD: usize = 300;
const RANKS: u8 = 4;
const SQUADS: i32 = 3;
const LINE: i32 = 8;
const WAVE: usize = (RANKS as i32 * SQUADS * LINE) as usize;
const SPREAD: i32 = 2 * SLOT;
const TANKS: usize = 3;
const FLIERS: usize = 2;
const AFTER: u64 = 60;
const IDLE: i64 = 5 * ONE as i64;
const TEAM: usize = 24;
const CLIMB: i32 = 5 * ONE;
const UNDER: i32 = 7 * ONE;

fn inward(army: u8) -> [i32; 2] {
    [[1, 0], [-1, 0], [0, -1], [0, 1]][army as usize % ARMIES]
}

impl World {
    pub fn with_waves(obstacles: &[Obstacle], piles: &[[i32; 2]], prizes: &[[i32; 2]], seed: u64) -> World {
        let mut world = World::new(0, obstacles, seed, Rules { roam: [true; 2], fight: true });
        let ai = [Skill::Empty; ARMIES];
        world.found(piles, prizes, [0; 2], Start { ai, fog: false, ..Start::default() });
        world.waves = true;
        for deep in [80, 72, 64, 56, 28, 20, 12, 4] {
            for army in 0..ARMIES as u8 {
                world.send_rank(army, deep);
            }
        }
        world
    }

    pub(crate) fn bury(&mut self, i: usize) {
        self.fallen[self.army_of[i] as usize].push_back((self.tick, i as u16));
        if self.waves {
            self.base.board.guns.retain(|g| g.unit as usize != i);
        }
    }

    pub(crate) fn surge(&mut self) {
        if !self.waves || !self.tick.is_multiple_of(10) {
            return;
        }
        for army in 0..ARMIES as u8 {
            let living = (0..self.len()).filter(|&i| self.alive[i] && self.army_of[i] == army).count();
            if self.coming[army as usize] == 0 && living + WAVE <= CROWD {
                self.coming[army as usize] = RANKS;
            }
            if self.coming[army as usize] > 0 {
                self.coming[army as usize] -= 1;
                self.send_rank(army, 0);
            }
            self.rouse(army);
        }
    }

    fn onward(&mut self, along: i32) -> [i32; 2] {
        let near = |world: &mut World, reach: i32| world.chance(2 * reach as u64 + 1) as i32 - reach;
        [near(self, 38 + along) * ONE, near(self, 38) * ONE]
    }

    fn rouse(&mut self, army: u8) {
        let idle = |&i: &usize| self.alive[i] && self.army_of[i] == army && self.target[i] == ALONE && self.gap(i) < IDLE;
        let Some(first) = (0..self.len()).find(idle) else { return };
        let here = self.position[first];
        let near = |i: &usize| length((self.position[*i][0] - here[0]) as i64, (self.position[*i][1] - here[1]) as i64) < 24 * ONE as i64;
        let units: Vec<u16> = (first..self.len()).filter(idle).filter(near).take(TEAM).map(|i| i as u16).collect();
        let to = self.onward(20);
        self.march(units, to, true);
    }

    fn send_rank(&mut self, army: u8, deep: i32) {
        let way = inward(army);
        let half = [HALF_X * ONE, HALF_Z * ONE];
        let side = (way[0] == 0) as usize;
        let wide = 2 * (half[side ^ 1] - 16 * ONE);
        for squad in 0..SQUADS {
            let own = |world: &World, kinds: &[Kind]| (0..world.len()).filter(|&i| world.alive[i] && world.army_of[i] == army && kinds.contains(&world.kind[i])).count();
            let heavy = own(self, &[Kind::Tank, Kind::Car]) < TANKS;
            let flier = own(self, &[Kind::Copter]) < FLIERS;
            let theme = self.chance(9);
            let shake = self.chance(12) as i32 - 6;
            let middle = (squad * 2 + 1 - SQUADS) * wide / (2 * SQUADS) + shake * ONE;
            let mut units = Vec::with_capacity(LINE as usize);
            for i in 0..LINE {
                let odd = self.chance(6);
                let kind = match (theme, i) {
                    (6, 0) if heavy => Kind::Tank,
                    (7, 0) if heavy => Kind::Car,
                    (8, 0) if flier => Kind::Copter,
                    (1, _) if odd < 3 => Kind::Grenadier,
                    (2, _) if odd < 2 => Kind::Bazooka,
                    (3, _) if odd < 2 => Kind::Gunner,
                    (4, 0..2) => Kind::Mortar,
                    (5, 0..2) => Kind::Sniper,
                    (_, _) if odd == 0 => [Kind::Grenadier, Kind::Bazooka, Kind::Gunner][self.chance(3)],
                    _ => Kind::Soldier,
                };
                let along = middle + (i * 2 + 1 - LINE) * SPREAD / 2;
                let mut at = [0, 1].map(|k| -way[k] * (half[k] - deep * ONE - EDGE));
                at[side ^ 1] += along;
                if let Some(u) = self.spawn(army, kind, at) {
                    let facing = way.map(|v| v * ONE);
                    (self.facing[u], self.facing_before[u], self.front[u]) = (facing, facing, facing);
                    if let Some(gun) = self.base.board.guns.iter_mut().find(|g| g.unit as usize == u) {
                        (gun.from, gun.to) = (facing, facing);
                    }
                    units.push(u as u16);
                }
            }
            if !units.is_empty() {
                let to = self.onward(0);
                self.march(units, to, true);
            }
        }
    }

    pub(crate) fn climb(&self, i: usize, at: [i32; 2]) -> Option<([i32; 2], u16)> {
        if !self.waves || !self.alive[i] {
            return None;
        }
        let way = inward(self.army_of[i]);
        let k = (way[0] == 0) as usize;
        let edge = [HALF_X, HALF_Z][k] * ONE;
        let up = at[k] * way[k] + edge - EDGE;
        if up >= CLIMB {
            return None;
        }
        let left = CLIMB - up.max(0);
        let mut out = at;
        out[k] -= way[k] * left * 4 / 5;
        Some((out, (0x7fff - UNDER * left / CLIMB) as u16))
    }

    fn spent(&self, army: u8) -> bool {
        self.len() >= MAX_UNITS || self.army_of.iter().filter(|a| **a == army).count() >= self.share
    }

    fn rested(&self, army: u8) -> bool {
        self.fallen[army as usize].front().is_some_and(|f| f.0 + AFTER < self.tick)
    }

    pub(crate) fn vacant(&self, army: u8) -> bool {
        self.rested(army) || !self.spent(army)
    }

    pub fn workshop(&mut self) {
        self.gift(5000);
        self.step(&[]);
        let home = self.base.board.sites[0].at;
        let side = ways(self.base.board.spot[0])[0];
        let at = |x: i32, z: i32| [home[0] + side * x * ONE, home[1] + z * ONE];
        for (kind, x, z, part) in [(Kind::Tank, 46, 8, 5), (Kind::Fixer, 20, -2, 1), (Kind::Soldier, 40, 18, 5), (Kind::Medic, 32, 20, 1)] {
            if let Some(u) = self.spawn(0, kind, at(x, z)) {
                self.front[u] = [side * ONE, 0];
                self.health[u] /= part;
            }
        }
    }

    pub fn dig(&mut self) {
        for (pile, left) in self.base.board.piles.iter_mut().zip([75, 40, 20, 6]) {
            pile.amount = pile.full * left / 100;
        }
    }

    pub fn scuffle(&mut self) {
        self.gift(5000);
        self.step(&[]);
        let home = self.base.board.sites[0].at;
        let side = ways(self.base.board.spot[0])[0];
        let foe = (1..ARMIES as u8).find(|&a| self.foes(0, a)).unwrap_or(1);
        for (army, kind, x, z) in [(0, Kind::Fixer, 40, 4), (foe, Kind::Soldier, 54, 8), (foe, Kind::Soldier, 55, 0)] {
            if let Some(u) = self.spawn(army, kind, [home[0] + side * x * ONE, home[1] + z * ONE]) {
                self.front[u] = [side * ONE, 0];
            }
        }
    }

    pub fn dugout(&mut self) {
        self.gift(90000);
        self.step(&[]);
        self.base.board.tier[0] = 3;
        let home = self.base.board.sites[0].at;
        let side = ways(self.base.board.spot[0])[0];
        let at = |x: i32, z: i32| [home[0] + side * x * ONE, home[1] + z * ONE];
        let n = self.base.board.sites.len();
        let units = self.base.trucks.iter().map(|t| t.unit).filter(|&u| self.army_of[u as usize] == 0).collect();
        let [x, z] = at(26, -8);
        self.step(&[Order { army: 0, units, act: Act::Build { make: Make::Bunker as u8, turn: 0, x, z } }]);
        for _ in 0..3000 {
            self.step(&[]);
            if self.base.board.sites.get(n).is_none_or(|s| s.ready()) {
                break;
            }
        }
        let crew: Vec<u16> = (0..crate::CREW as i32).filter_map(|k| self.spawn(0, Kind::Soldier, at(36, -14 + k * 3))).map(|u| u as u16).collect();
        self.step(&[Order { army: 0, units: crew, act: Act::Enter { site: n as u16 } }]);
        for _ in 0..500 {
            self.step(&[]);
        }
        for k in 0..12 {
            self.spawn(1, Kind::Soldier, at(20 + k % 6 * 3, 22 + k / 6 * 3));
        }
    }

    pub fn parade(&mut self) {
        self.gift(90000);
        self.step(&[]);
        let home = self.base.board.sites[0].at;
        let side = ways(self.base.board.spot[0])[0];
        let at = |x: i32, z: i32| [home[0] + side * x * ONE, home[1] + z * ONE];
        for (make, x, z) in [(Make::Barracks, 0, -18), (Make::Bunker, 22, -14), (Make::Flak, 22, -28), (Make::Garage, 0, 22)] {
            let [x, z] = at(x, z);
            let units = self.base.trucks.iter().map(|t| t.unit).filter(|&u| self.army_of[u as usize] == 0).collect();
            self.step(&[Order { army: 0, units, act: Act::Build { make: make as u8, turn: 0, x, z } }]);
            for _ in 0..3000 {
                if self.base.board.sites.iter().all(|s| s.army != 0 || s.ready()) {
                    break;
                }
                self.step(&[]);
            }
        }
        for s in self.base.board.sites.iter_mut().filter(|s| s.army == 0 && s.make == Make::Barracks) {
            s.level = 2;
        }
        let kinds = [Kind::Car, Kind::Fixer, Kind::Tank, Kind::Copter, Kind::Windup, Kind::Radio, Kind::Medic, Kind::Truck];
        self.base.board.radios.clear();
        for (n, kind) in kinds.into_iter().enumerate() {
            let spot = at(18 + n as i32 * 8 % 32, 2 + n as i32 / 4 * 12);
            if let Some(u) = self.spawn(0, kind, spot) {
                self.front[u] = [side * ONE, 0];
            }
        }
        for _ in 0..80 {
            self.step(&[]);
        }
    }

    pub fn towers(&mut self, level: u8) -> Vec<usize> {
        self.gift(90000);
        self.step(&[]);
        let home = self.base.board.sites[0].at;
        let side = ways(self.base.board.spot[0])[0];
        let kinds = [Kind::Soldier, Kind::Gunner, Kind::Grenadier, Kind::Bazooka, Kind::Sniper, Kind::Mortar, Kind::Radio, Kind::Medic];
        let mut made = Vec::new();
        for (k, kind) in kinds.into_iter().enumerate() {
            let k = k as i32;
            let [x, z] = [home[0] + side * (18 + k % 4 * 10) * ONE, home[1] + (k / 4 * 14 - 16) * ONE];
            let had = self.base.board.sites.len();
            let units: Vec<u16> = self.base.trucks.iter().map(|t| t.unit).filter(|&u| self.army_of[u as usize] == 0).collect();
            for shift in 0..12 {
                self.step(&[Order { army: 0, units: units.clone(), act: Act::Build { make: Make::Tower as u8, turn: 0, x, z: z - shift * 7 * ONE } }]);
                if self.base.board.sites.len() > had {
                    break;
                }
            }
            if self.base.board.sites.len() == had {
                continue;
            }
            let Some(u) = self.spawn(0, kind, [x + side * 8 * ONE, z]) else { continue };
            for _ in 0..3000 {
                self.step(&[]);
                if self.base.board.sites[had].ready() {
                    break;
                }
            }
            self.step(&[Order { army: 0, units: vec![u as u16], act: Act::Enter { site: had as u16 } }]);
            for _ in 0..1500 {
                self.step(&[]);
                if self.base.board.sites[had].manned() {
                    break;
                }
            }
            self.base.board.sites[had].level = level;
            self.base.board.sites[had].paid += (2..=level).map(|l| self.base.board.sites[had].price_of(l)).sum::<i32>();
            self.base.board.sites[had].health = self.base.board.sites[had].most();
            made.push(had);
        }
        made
    }

    pub fn ration(&mut self, share: usize) {
        self.share = share.min(SHARE);
    }

    pub(crate) fn spawn(&mut self, army: u8, kind: Kind, at: [i32; 2]) -> Option<usize> {
        let spent = self.spent(army);
        let old = if (self.waves || spent) && self.rested(army) { self.fallen[army as usize].pop_front() } else { None };
        if spent && old.is_none() {
            return None;
        }
        let at = self.open_spot(at, 0);
        let facing = [self.ways(army)[0] * ONE, 0];
        let i = match old {
            Some((_, u)) => {
                self.renew(u as usize, kind, at, facing);
                u as usize
            }
            None => self.enlist(army, kind, at, facing),
        };
        let unit = i as u16;
        if kind.turret() {
            self.base.board.guns.push(Gun { unit, from: facing, to: facing });
        }
        match kind {
            Kind::Fixer | Kind::Medic => self.base.board.fixers.push(Fixer::new(unit)),
            Kind::Radio => self.base.board.radios.push(Radio { unit, wait: COOL / 3 }),
            _ => {}
        }
        self.base.board.count[army as usize] += self.based as usize;
        if kind == Kind::Truck {
            self.base.trucks.push(Truck { unit, job: Job::Look, pile: None, load: 0, since: 0, work: None, chore: None, duty: Duty::Collect, store: None, flowing: false, prey: ALONE, bidden: false, flame: None, menace: Menace::default() });
        }
        Some(i)
    }

    fn renew(&mut self, i: usize, kind: Kind, at: [i32; 2], facing: [i32; 2]) {
        (self.position[i], self.previous[i], self.aim[i], self.velocity[i], self.drift[i]) = (at, at, at, [0; 2], [0; 2]);
        (self.facing[i], self.facing_before[i], self.front[i]) = (facing, facing, facing);
        (self.route[i], self.blind[i], self.settle[i], self.bold[i], self.squad_of[i]) = (0, 0, 0, false, ALONE);
        self.users[0] += 1;
        (self.alive[i], self.health[i], self.kind[i]) = (true, kind.health(), kind);
        (self.target[i], self.prey[i], self.post[i]) = (ALONE, ALONE, ALONE);
        self.den[i] = None;
        (self.kick[i], self.wary[i], self.since[i], self.shown[i]) = (0, 0, 255, (0, 0));
        (self.ready[i], self.act[i], self.lift[i], self.gait[i]) = ([0; 2], [0; 2], [0; 2], [0; 2]);
    }
}
