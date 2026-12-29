use crate::base::{Job, Truck};
use crate::burner::Menace;
use crate::*;

const CROWD: usize = 260;
const FLEET: usize = 6;
const AFTER: u64 = 60;
const HASTE: [i32; 2] = [7, 14];
const THIN: usize = 140;
const FUND: i32 = 1500;
const BAND: usize = 18;
const GUARD: usize = 6;
const NEARBY: i32 = 55;
const GROUP: i32 = 26;
const FADE: u64 = 100;
const FEW: usize = 4;
const WHEELS: usize = 9;
const TOWN: [(Make, i32, i32); 8] = [
    (Make::Barracks, 4, -24),
    (Make::Barracks, 4, -42),
    (Make::Garage, 24, 6),
    (Make::Depot, -20, 0),
    (Make::Tower, 44, -30),
    (Make::Tower, 46, 2),
    (Make::Bunker, 42, -14),
    (Make::Flak, 0, 22),
];

impl World {
    pub fn with_waves(obstacles: &[Obstacle], piles: &[[i32; 2]], prizes: &[[i32; 2]], home: [i32; 2], seed: u64) -> World {
        let mut world = World::new(0, obstacles, seed, Rules { roam: [false; 2], fight: true });
        (world.based, world.waves) = (true, true);
        let start = Start { ai: [Skill::Hard; ARMIES], plastic: 90000, most: CROWD, trucks: FLEET, fog: false, ..Start::default() };
        world.found(piles, prizes, home, start);
        for s in &mut world.base.board.sites {
            s.level = s.make.top();
            s.health = s.most();
        }
        world.base.board.tier = [3; ARMIES];
        for army in 0..ARMIES as u8 {
            for (make, x, z) in TOWN {
                world.raise(army, make, [x, z]);
            }
        }
        world.rebuild();
        for army in 0..ARMIES as u8 {
            world.field_army(army);
        }
        world.base.board.plastic = [FUND; ARMIES];
        world
    }

    fn raise(&mut self, army: u8, make: Make, [x, z]: [i32; 2]) {
        let (home, [side, up]) = (self.corner(army), self.ways(army));
        let count = self.base.board.sites.len();
        let ring = |r: i32| [(0, 0), (r, 0), (0, -r), (-r, 0), (0, r), (r, -r), (-r, -r), (r, r), (-r, r)];
        for (dx, dz) in (0..12).flat_map(|r| ring(r * 2)) {
            let at = [home[0] + side * (x + dx) * ONE, home[1] + up * (z + dz) * ONE];
            if !self.roomy(make, at) {
                continue;
            }
            self.command(&Order { army, units: Vec::new(), act: Act::Build { make: make as u8, turn: 0, x: at[0], z: at[1] } });
            if self.base.board.sites.len() > count {
                break;
            }
        }
        if let Some(s) = self.base.board.sites.get_mut(count) {
            s.level = if make == Make::Barracks { 2 } else { 1 };
            s.built = make.plan().ticks;
            s.paid = make.plan().cost;
            s.health = s.most();
        }
    }

    fn field_army(&mut self, army: u8) {
        let home = self.corner(army);
        for (part, count) in [(18, 21), (42, 49), (60, 49), (77, 49)] {
            let at = home.map(|v| v * (100 - part) / 100);
            let mut units = Vec::with_capacity(count);
            for i in 0..count as i32 {
                let kind = match i {
                    0 if part > 20 => [Kind::Tank, Kind::Car][(part / 10 % 2) as usize],
                    3 | 11 | 19 => Kind::Grenadier,
                    5 | 17 => Kind::Bazooka,
                    8 | 22 => Kind::Gunner,
                    13 => Kind::Sniper,
                    26 => Kind::Mortar,
                    _ => Kind::Soldier,
                };
                let spot = [at[0] + (i % 7 * 2 - 6) * SLOT / 2, at[1] + (i / 7 * 2 - 6) * SLOT / 2];
                if let Some(u) = self.spawn(army, kind, spot) {
                    let facing = unit(-home[0] as i64, -home[1] as i64);
                    (self.facing[u], self.facing_before[u], self.front[u]) = (facing, facing, facing);
                    units.push(u as u16);
                }
            }
            if part > 20 && !units.is_empty() {
                let to = self.heart();
                self.march(units, to, true);
            }
        }
    }

    pub(crate) fn bury(&mut self, i: usize) {
        self.fallen[self.army_of[i] as usize].push_back((self.tick, i as u16));
    }

    pub(crate) fn plot(&mut self, site: Site) -> usize {
        let sites = &mut self.base.board.sites;
        let old = |s: &Site| s.army == site.army && !s.alive() && (s.asked as u64) + AFTER < self.tick;
        let Some(n) = sites.iter().position(old).filter(|_| self.waves) else {
            sites.push(site);
            return sites.len() - 1;
        };
        sites[n] = site;
        n
    }

    pub(crate) fn haste(&self, army: u8) -> i32 {
        if self.waves { HASTE[(self.base.board.count[army as usize] < THIN) as usize] } else { 1 }
    }

    pub(crate) fn surge(&mut self) {
        if !self.waves || !self.tick.is_multiple_of(FADE) {
            return;
        }
        for purse in &mut self.base.board.plastic {
            *purse = (*purse).max(FUND);
        }
        for p in &mut self.base.board.piles {
            if p.scrap {
                p.amount = (p.amount - 1 - p.amount / 16).max(0);
            } else if p.amount < p.full / 3 {
                p.amount += p.full / 50;
            }
        }
    }

    pub(crate) fn toughened(&self, harm: i32) -> i32 {
        if self.waves { (harm * 2 / 5).max(1) } else { harm }
    }

    pub(crate) fn motored(&self, army: u8) -> bool {
        self.waves && self.fighters().filter(|&i| self.army_of[i] == army && self.kind[i].class() != Class::Soldier).count() >= WHEELS
    }

    pub(crate) fn weak(&self, army: u8) -> bool {
        let left = || self.base.board.sites.iter().filter(|s| s.army == army && s.ready());
        let sound = left().any(|s| s.make == Make::Quarters && s.health * 2 > s.most());
        !sound || left().count() <= FEW || !left().any(|s| s.make == Make::Barracks)
    }

    fn heart(&mut self) -> [i32; 2] {
        let near = |world: &mut World, reach: i32| (world.chance(2 * reach as u64 + 1) as i32 - reach) * ONE;
        [near(self, 46), near(self, 34)]
    }

    fn goal(&mut self, army: u8) -> [i32; 2] {
        let mut strength = [0; ARMIES];
        self.fighters().for_each(|i| strength[self.army_of[i] as usize] += 1);
        let foe = (0..ARMIES as u8).filter(|&a| self.foes(a, army) && !self.spares(a)).max_by_key(|&a| strength[a as usize]);
        let leading = strength.iter().all(|s| *s <= strength[army as usize]);
        let Some(foe) = foe.filter(|_| self.chance(10) < if leading { 2 } else { 4 }) else { return self.heart() };
        let sites: Vec<Site> = self.base.board.sites.iter().filter(|s| s.army == foe && s.alive()).copied().collect();
        let pick = self.chance(sites.len().max(1) as u64);
        match sites.get(pick) {
            Some(s) => s.edge([0, 0], 12 * ONE),
            None => self.heart(),
        }
    }

    pub(crate) fn campaign(&mut self, army: u8, sites: &[Site]) {
        if !self.tick.is_multiple_of(40) {
            return;
        }
        let own: Vec<[i32; 2]> = sites.iter().filter(|s| s.army == army && s.alive()).map(|s| s.at).collect();
        let Some(&home) = own.first() else { return };
        let (mut ready, mut out): (Vec<usize>, Vec<usize>) = self.fighters().filter(|&i| self.army_of[i] == army).partition(|&i| self.close(i, &own, NEARBY));
        let raid: Vec<usize> = self.fighters().filter(|&i| self.foes(self.army_of[i], army) && self.close(i, &own, 40)).collect();
        if let Some(&first) = raid.iter().min_by_key(|&&i| (self.away(i, home), i)) {
            if self.tick.is_multiple_of(80) {
                let to = self.position[first];
                self.charge(army, ready, raid.len() * 2 + 8, to);
            }
        } else {
            ready.retain(|&i| self.target[i] == ALONE);
            if ready.len() >= BAND + GUARD {
                let to = self.goal(army);
                self.charge(army, ready.clone(), ready.len() - GUARD, to);
            }
        }
        out.retain(|&i| self.target[i] == ALONE && (self.gap(i) < 5 * ONE as i64 || self.velocity[i] == [0; 2]));
        if let Some(&first) = out.first() {
            let here = self.position[first];
            out.retain(|&i| self.away(i, here) < (GROUP * ONE) as i64);
            let to = self.goal(army);
            self.charge(army, out, usize::MAX, to);
        }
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
