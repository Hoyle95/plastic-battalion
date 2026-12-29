use crate::*;
use std::sync::OnceLock;

const CELL: i32 = 3 * ONE;
pub const SIGHT_X: usize = 2 * HALF_X as usize / 3;
pub const SIGHT_Z: usize = 2 * HALF_Z as usize / 3;
const EVERY: u64 = 4;
const SHOWN: u64 = 50;
pub const PING: u64 = 60;
pub const LISTEN: i32 = 100 * ONE;

#[derive(Default)]
pub struct Memory {
    sites: Vec<Option<Site>>,
    piles: Vec<Pile>,
    plastic: [i32; ARMIES],
}

#[derive(Clone, Copy, Debug)]
pub struct Blip {
    pub at: [i32; 2],
    pub(crate) teams: u8,
}

pub(crate) fn middle(x: usize, z: usize) -> [i32; 2] {
    [x as i32 * CELL + CELL / 2 - HALF_X * ONE, z as i32 * CELL + CELL / 2 - HALF_Z * ONE]
}

pub(crate) fn cell(p: [i32; 2]) -> usize {
    let x = ((p[0] + HALF_X * ONE) / CELL).clamp(0, SIGHT_X as i32 - 1);
    let z = ((p[1] + HALF_Z * ONE) / CELL).clamp(0, SIGHT_Z as i32 - 1);
    x as usize + z as usize * SIGHT_X
}

impl Kind {
    pub fn of(figure: u8) -> Option<Kind> {
        let all = [Kind::Soldier, Kind::Grenadier, Kind::Bazooka, Kind::Gunner, Kind::Sniper, Kind::Mortar, Kind::Truck, Kind::Tank, Kind::Car, Kind::Fixer, Kind::Copter, Kind::Windup, Kind::Radio, Kind::Medic];
        all.into_iter().find(|k| (0..8).any(|i| k.figure(i) & 15 == figure & 15))
    }

    pub fn scope(self) -> [i32; 2] {
        let range = match self {
            Kind::Truck | Kind::Fixer => 9 * ONE,
            _ if self.armed() => self.arms().range as i32,
            _ => 0,
        };
        [range, self.sight() * ONE]
    }

    fn sight(self) -> i32 {
        match self {
            Kind::Sniper => 62,
            Kind::Tank => 50,
            Kind::Mortar => 42,
            Kind::Truck | Kind::Fixer => 38,
            Kind::Car => 56,
            Kind::Copter => 60,
            Kind::Windup => 30,
            _ => 46,
        }
    }
}

impl Make {
    pub fn promise(self) -> [i32; 2] {
        let rifle = Kind::Soldier.scope()[0] + tower::HIGH as i32;
        match self {
            Make::Flak => [sky::FLAK as i32, 62 * ONE],
            Make::Tower => [rifle, 68 * ONE],
            Make::Bunker => [rifle + 2 * ONE, 54 * ONE],
            _ => [0; 2],
        }
    }
}

impl Site {
    pub fn scope(&self, guard: Option<Kind>) -> [i32; 2] {
        let range = match self.make {
            Make::Flak => sky::FLAK as i32,
            Make::Tower => guard.filter(|k| k.armed()).map_or(0, |k| arms::posted(k, self.topped()).range as i32),
            Make::Bunker if self.crewed() > 0 => Kind::Soldier.scope()[0] + tower::HIGH as i32 + 2 * ONE,
            _ => 0,
        };
        [if self.unfinished() { 0 } else { range }, self.sight() * ONE]
    }

    fn sight(&self) -> i32 {
        match self.make {
            Make::Tower if self.manned() => 64 + 4 * self.level as i32 + if self.who == Kind::Sniper { 14 } else { 0 },
            _ if self.unfinished() => 24,
            Make::Flak => 62,
            Make::Bunker if self.crewed() > 0 => 54,
            Make::Quarters => 58,
            _ => 48,
        }
    }

    fn corners(&self) -> [[i32; 2]; 5] {
        let [x, z] = self.half();
        [[0, 0], [-x, -z], [x, -z], [-x, z], [x, z]].map(|[a, b]| [self.at[0] + a, self.at[1] + b])
    }
}

impl Board {
    pub fn sees(&self, army: u8, at: [i32; 2]) -> bool {
        !self.fog || self.sight[cell(at)] & 1 << self.team[army as usize] != 0
    }

    fn watches(&self, army: u8, site: &Site) -> bool {
        site.corners().iter().any(|p| self.sees(army, *p))
    }

    pub fn knows(&self, army: u8, site: &Site) -> bool {
        if self.fog { site.known & 1 << self.team[army as usize] != 0 } else { site.alive() }
    }
}

struct Rays {
    ends: Vec<u32>,
    cells: Vec<[i16; 2]>,
}

fn rays(r: i32) -> &'static Rays {
    static MADE: [OnceLock<Rays>; 128] = [const { OnceLock::new() }; 128];
    MADE[r as usize].get_or_init(|| {
        let far = r * r + r;
        let mut made = Rays { ends: Vec::new(), cells: Vec::new() };
        let mut ray = |dx: i32, dz: i32| {
            let round = |i: i32, d: i32| (d * i * 2 + r * d.signum()) / (r * 2);
            let line = (1..=r).map(|i| [round(i, dx), round(i, dz)]).take_while(|[a, b]| a * a + b * b <= far);
            made.cells.extend(line.map(|p| p.map(|v| v as i16)));
            made.ends.push(made.cells.len() as u32);
        };
        for k in -r..=r {
            ray(k, -r);
            ray(k, r);
            ray(-r, k);
            ray(r, k);
        }
        made
    })
}

fn gaze(walls: &[bool], sight: &mut [u8], [x, z]: [i32; 2], r: i32, bit: u8) {
    sight[(x + z * SIGHT_X as i32) as usize] |= bit;
    let rays = rays(r);
    let mut from = 0;
    for &end in &rays.ends {
        let mut inside = false;
        for &[a, b] in &rays.cells[from..end as usize] {
            let (px, pz) = (x + a as i32, z + b as i32);
            if px as u32 >= SIGHT_X as u32 || pz as u32 >= SIGHT_Z as u32 {
                break;
            }
            let at = (px + pz * SIGHT_X as i32) as usize;
            if inside && !walls[at] {
                break;
            }
            inside = walls[at];
            sight[at] |= bit;
        }
        from = end as usize;
    }
}

impl World {
    fn listen(&mut self) {
        if !self.tick.is_multiple_of(PING) {
            return;
        }
        let ears: Vec<i64> = self.base.board.radios.iter().map(|r| self.inside(r.unit as usize).map_or(LISTEN, |n| self.base.board.sites[n].hears()) as i64).collect();
        let mut blips = std::mem::take(&mut self.base.board.blips);
        blips.clear();
        for i in (0..self.position.len()).filter(|&i| self.alive[i] && self.inside(i).is_none()) {
            let mut teams = 0;
            for (r, &ear) in self.base.board.radios.iter().zip(&ears) {
                let army = self.army_of[r.unit as usize];
                if self.foes(self.army_of[i], army) && self.away(r.unit as usize, self.position[i]) < ear && !self.spotted(army, i) {
                    teams |= 1 << self.base.board.team[army as usize];
                }
            }
            if teams != 0 {
                blips.push(Blip { at: self.position[i], teams });
            }
        }
        self.base.board.blips = blips;
        self.base.board.pinged = self.tick;
    }

    pub(crate) fn spotted(&self, army: u8, i: usize) -> bool {
        let board = &self.base.board;
        let given = || self.shown[i].0 > self.tick && self.shown[i].1 & 1 << board.team[army as usize] != 0;
        !board.fog || !board.foes(self.army_of[i], army) || board.sees(army, self.position[i]) || given()
    }

    pub(crate) fn in_view(&self, army: u8, target: u16) -> bool {
        if target & SITE == 0 {
            return self.spotted(army, target as usize);
        }
        self.base.board.sites.get((target & !SITE) as usize).is_some_and(|s| self.base.board.watches(army, s))
    }

    pub(crate) fn give_away(&mut self, i: usize, target: u16) {
        let army = if target & SITE != 0 { self.base.board.sites[(target & !SITE) as usize].army } else { self.army_of[target as usize] };
        let bit = 1 << self.base.board.team[army as usize];
        let (until, teams) = self.shown[i];
        self.shown[i] = (self.tick + SHOWN, if until > self.tick { teams | bit } else { bit });
    }

    pub(crate) fn look(&mut self) {
        self.base.board.now = self.tick;
        if !self.base.board.fog || !self.tick.is_multiple_of(EVERY) {
            return;
        }
        let size = SIGHT_X * SIGHT_Z;
        self.listen();
        self.eyes.clear();
        self.eyes.resize(size * ARMIES * 2, 0);
        let team = self.base.board.team;
        let mut open = |army: u8, at: [i32; 2], reach: i32, over: bool| {
            let eye = &mut self.eyes[cell(at) + (team[army as usize] as usize + over as usize * ARMIES) * size];
            *eye = (*eye).max((reach / 3) as u8);
        };
        for i in (0..self.position.len()).filter(|&i| self.alive[i]) {
            open(self.army_of[i], self.position[i], self.kind[i].sight(), self.kind[i] == Kind::Copter);
        }
        for s in self.base.board.sites.iter().filter(|s| s.alive()) {
            let over = s.make == Make::Tower && s.manned();
            if over {
                open(s.army, s.at, s.sight(), true);
                continue;
            }
            let [x, z] = s.half().map(|h| h + CELL);
            for [a, b] in [[-x, 0], [x, 0], [0, -z], [0, z]] {
                open(s.army, [s.at[0] + a, s.at[1] + b], s.sight() - a.abs().max(b.abs()) / ONE, false);
            }
        }
        let board = &mut self.base.board;
        board.sight.clear();
        board.sight.resize(size, 0);
        for (n, &reach) in self.eyes.iter().enumerate().filter(|(_, r)| **r > 0) {
            let (bit, at) = (1u8 << (n / size % ARMIES), n % size);
            let (x, z, r) = ((at % SIGHT_X) as i32, (at / SIGHT_X) as i32, reach as i32);
            if n < size * ARMIES {
                gaze(&self.ground.walls, &mut board.sight, [x, z], r, bit);
                continue;
            }
            for row in (z - r).max(0)..=(z + r).min(SIGHT_Z as i32 - 1) {
                let wide = ((r * r + r - (row - z) * (row - z)) as u32).isqrt() as i32;
                let from = (x - wide).max(0) as usize + row as usize * SIGHT_X;
                let to = (x + wide).min(SIGHT_X as i32 - 1) as usize + row as usize * SIGHT_X;
                board.sight[from..=to].iter_mut().for_each(|c| *c |= bit);
            }
        }
        board.explored.resize(size, 0);
        board.explored.iter_mut().zip(&board.sight).for_each(|(known, seen)| *known |= seen);
        for n in 0..board.sites.len() {
            let site = &board.sites[n];
            if !site.alive() && site.known == 0 {
                continue;
            }
            let seen = site.corners().iter().fold(0, |all, p| all | board.sight[cell(*p)]);
            let site = &mut board.sites[n];
            site.known = if site.alive() { site.known | seen } else { site.known & !seen };
        }
        for p in board.piles.iter_mut().filter(|p| p.scrap) {
            let seen = board.sight[cell(p.at)];
            p.known = if p.amount > 0 { p.known | seen } else { p.known & !seen };
        }
    }

    pub fn veil(&self, army: u8, memory: &mut Memory, units: &mut [UnitView], board: &mut Board, events: &mut Vec<Event>) {
        let real = &self.base.board;
        let before = memory.sites.len();
        memory.sites.resize(real.sites.len().max(before), None);
        memory.piles.extend(real.piles.iter().skip(memory.piles.len()));
        let bit = 1 << real.team[army as usize];
        let mut stocks = [false; ARMIES];
        for ((site, own), old) in board.sites.iter_mut().zip(&real.sites).zip(&mut memory.sites) {
            if !real.fog || !real.foes(own.army, army) || real.watches(army, own) {
                *old = Some(*own);
                stocks[own.army as usize] = true;
                continue;
            }
            *site = match old {
                Some(then) if own.known & bit != 0 => *then,
                _ => Site { health: 0, ..*own },
            };
            (site.guard, site.queue, site.crew, site.known) = (None, 0, [ALONE; CREW], own.known & bit);
        }
        if !real.fog {
            return;
        }
        for ((pile, own), old) in board.piles.iter_mut().zip(&real.piles).zip(&mut memory.piles) {
            if real.sees(army, own.at) {
                *old = *own;
            } else if !own.scrap {
                pile.amount = old.amount;
            } else if own.known & bit != 0 && old.at == own.at {
                *pile = *old;
            } else {
                pile.amount = 0;
            }
        }
        for foe in (0..ARMIES).filter(|&a| real.foes(a as u8, army)) {
            if stocks[foe] {
                memory.plastic[foe] = real.plastic[foe];
            }
            (board.plastic[foe], board.count[foe]) = (memory.plastic[foe], 0);
        }
        board.sight.iter_mut().chain(&mut board.explored).for_each(|c| *c &= bit);
        board.blips.retain(|b| b.teams & bit != 0);
        board.fixers.retain(|f| self.spotted(army, f.unit as usize));
        board.planes.retain(|p| !real.foes(p.army, army) || real.sees(army, p.at));
        board.radios.retain(|r| !real.foes(self.army_of[r.unit as usize], army));
        board.hoses.retain(|h| self.spotted(army, h.unit as usize));
        for (i, u) in units.iter_mut().enumerate() {
            if !self.spotted(army, i) {
                u.figure = FALLEN;
            }
        }
        events.retain(|e| match *e {
            Event::Shot { from, to, .. } => self.spotted(army, from as usize) || self.in_view(army, to),
            Event::Lob { from, to, .. } => self.spotted(army, from as usize) || real.sees(army, to),
            Event::Fall { unit, .. } => self.spotted(army, unit as usize),
            Event::Blast { at, .. } => real.sees(army, at),
            Event::Crash { site, .. } => self.in_view(army, site | SITE),
            Event::Drop { at, .. } | Event::Down { at, .. } => real.sees(army, at),
            Event::Flak { site, at, .. } => self.in_view(army, site | SITE) || real.sees(army, at),
            Event::Swept { by, .. } => self.spotted(army, by as usize),
        });
    }
}
