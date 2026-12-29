mod arms;
mod base;
mod burner;
mod chase;
mod crew;
mod field;
mod sight;
mod sky;
mod tower;
mod waves;
mod wits;

pub use arms::Class;
pub use burner::ALARM;
pub use base::{ARMIES, Board, CAP, Duty, Flow, Gun, Hose, Kind, LOAD, MERGE, Make, OPEN, Pile, QUEUE, SCRAP, SITE, Site, Skill, Start, TANK, fits, walk, ways};
pub use crew::{CREW, Fixer};
pub use sky::{CALLS, COOL, CRUISE, GLIDE, HIGH, Plane, Radio};
pub use sight::{Blip, LISTEN, Memory, PING, SIGHT_X, SIGHT_Z};
pub use tower::{BEHIND, CLIMB, DECK};
use base::Base;
use std::collections::VecDeque;
use arms::Blast;
use field::{Field, Ground};

pub const ONE: i32 = 1024;
pub const TICKS_PER_SECOND: u32 = 20;
pub const HALF_X: i32 = 168;
pub const HALF_Z: i32 = 114;
pub const MAX_UNITS: usize = 16384;
pub const SHARE: usize = MAX_UNITS / ARMIES;
pub const SPACING: i32 = 2662;

const SQUEEZE: i32 = 1435;
const LOOK: i32 = 6 * ONE;
const BODY: i64 = 2600;
const SETTLE: u8 = 60;
const EDGE: i32 = 2 * ONE;
const SWAP: i64 = 600;
const SPEED: i32 = 400;
const DRIVE: i32 = 640;
const ROLL: i32 = 340;
const DASH: i32 = 720;
const WADDLE: i32 = 330;
const WIDE: i32 = 6 * ONE;
const CRUSH: i64 = 2500;
const BERTH: i32 = 4300;
const SQUAD: usize = 48;
const FILE: usize = 8;
const SLOT: i32 = 2870;
const NEAR: i64 = (12 * ONE) as i64;
const ALONE: u16 = u16::MAX;
const CAMP: i32 = 10 * ONE;
const CAMPS_X: i32 = 2 * HALF_X / 10 + 1;
const CAMPS_Z: i32 = 2 * HALF_Z / 10 + 1;
const HEALTH: i32 = 100;
const SHOVE: i64 = 900;
const WARY: u8 = 80;
const DRILL: u8 = 68;
const WINDUP: u8 = 8;
const STROLL: u8 = 30;
const LINGER: u8 = 12;
const BRAKE: u8 = 8;
const STILL: i64 = 110;
const KICK: u8 = 7;

pub const BULLET: i32 = 13 * ONE;
pub const FALLEN: u8 = 15;
pub const MOUNTED: u16 = 1 << 15;
const SUNK: i32 = 20 * ONE;
const WAYPOINTS: usize = 24;
const ROOM: i32 = 9 * ONE;
const APART: i64 = (25 * ONE) as i64;
const TOUCH: i64 = 500;
const BIN: i32 = 3 * ONE;
const BINS_X: i32 = 2 * HALF_X / 3 + 1;
const BINS_Z: i32 = 2 * HALF_Z / 3 + 1;

#[derive(Clone, Copy)]
pub enum Obstacle {
    Circle { x: i32, z: i32, radius: i32 },
    Rect { x: i32, z: i32, half_x: i32, half_z: i32, cos: i32, sin: i32 },
}

impl Obstacle {
    fn bounds(&self, margin: i32) -> [[i32; 2]; 2] {
        let ([x, z], [wide, deep]) = match *self {
            Obstacle::Circle { x, z, radius } => ([x, z], [radius + margin; 2]),
            Obstacle::Rect { x, z, half_x, half_z, cos, sin } => {
                let (long, short) = ((half_x + margin) as i64, (half_z + margin) as i64);
                let across = |a: i32, b: i32| ((long * a.abs() as i64 + short * b.abs() as i64) / ONE as i64) as i32 + 8;
                ([x, z], [across(cos, sin), across(sin, cos)])
            }
        };
        [[x - wide, z - deep], [x + wide, z + deep]]
    }

    pub fn covers(&self, px: i32, pz: i32, margin: i32) -> bool {
        match *self {
            Obstacle::Circle { x, z, radius } => {
                let (dx, dz, r) = ((px - x) as i64, (pz - z) as i64, (radius + margin) as i64);
                dx * dx + dz * dz < r * r
            }
            Obstacle::Rect { x, z, half_x, half_z, cos, sin } => {
                let (dx, dz) = ((px - x) as i64, (pz - z) as i64);
                let (cos, sin, one) = (cos as i64, sin as i64, ONE as i64);
                let u = (dx * cos - dz * sin) / one;
                let v = (dx * sin + dz * cos) / one;
                u.abs() < (half_x + margin) as i64 && v.abs() < (half_z + margin) as i64
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Act {
    March { x: i32, z: i32 },
    Hunt { x: i32, z: i32 },
    Strike { target: u16 },
    Halt,
    Build { make: u8, turn: u8, x: i32, z: i32 },
    Train { site: u16, pick: u8 },
    Upgrade { site: u16 },
    Duty { what: u8 },
    Cancel { site: u16 },
    Rally { site: u16, x: i32, z: i32 },
    Gather { pile: u16 },
    Work { site: u16 },
    Leave,
    Burn { target: u16 },
    Enter { site: u16 },
    Aid { unit: u16 },
    Aim { site: u16, target: u16 },
    Out { site: u16 },
    Call { what: u8, x: i32, z: i32 },
}

#[derive(Clone)]
pub struct Order {
    pub army: u8,
    pub units: Vec<u16>,
    pub act: Act,
}

#[derive(Clone, Copy)]
pub enum Event {
    Shot { from: u16, to: u16, hit: bool },
    Fall { unit: u16, by: u16, kind: Kind, blast: Option<[i32; 2]> },
    Lob { from: u16, to: [i32; 2], ticks: u8, kind: Kind, high: bool },
    Blast { at: [i32; 2], army: u8, kind: Kind, high: bool },
    Drop { at: [i32; 2], army: u8, ticks: u8 },
    Flak { site: u16, at: [i32; 2], plane: bool },
    Down { at: [i32; 2], army: u8 },
    Crash { site: u16, by: u16 },
    Swept { x: i32, z: i32, worth: i32, by: u16 },
}

#[derive(Clone, Copy)]
pub struct Rules {
    pub roam: [bool; 2],
    pub fight: bool,
}

struct Hit {
    due: u64,
    to: u16,
    from: u16,
    harm: i32,
}

struct Shell {
    due: u64,
    at: [i32; 2],
    from: u16,
    army: u8,
    kind: Kind,
    high: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct UnitView {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub facing_from: [i16; 2],
    pub facing_to: [i16; 2],
    pub stride: [u16; 2],
    pub gait: [u8; 2],
    pub army: u8,
    pub figure: u8,
    pub ready: [u8; 2],
    pub act: [u8; 2],
    pub lift: [u16; 2],
}

impl UnitView {
    pub fn high(&self) -> [f32; 2] {
        self.lift.map(|l| match (l & !MOUNTED) as i32 {
            l if l >= SUNK => l - 0x7fff,
            l => l,
        } as f32 / ONE as f32)
    }
}

struct Squad {
    field: usize,
    goal: [i32; 2],
    facing: [i32; 2],
    first: usize,
    count: usize,
    members: usize,
    wait: u32,
    held: bool,
}

pub struct World {
    tick: u64,
    random: u64,
    obstacles: Vec<Obstacle>,
    ground: Ground,
    fields: Vec<Field>,
    users: Vec<u32>,
    squads: Vec<Squad>,
    position: Vec<[i32; 2]>,
    previous: Vec<[i32; 2]>,
    velocity: Vec<[i32; 2]>,
    facing: Vec<[i32; 2]>,
    facing_before: Vec<[i32; 2]>,
    stride: Vec<[i32; 2]>,
    gait: Vec<[i32; 2]>,
    squad_of: Vec<u16>,
    army_of: Vec<u8>,
    aim: Vec<[i32; 2]>,
    front: Vec<[i32; 2]>,
    route: Vec<u16>,
    blind: Vec<u8>,
    stroll: Vec<u8>,
    settle: Vec<u8>,
    rest: Vec<bool>,
    rest_next: Vec<bool>,
    rest_packed: Vec<bool>,
    fight: bool,
    alive: Vec<bool>,
    health: Vec<i32>,
    bold: Vec<bool>,
    target: Vec<u16>,
    prey: Vec<u16>,
    reload: Vec<u8>,
    kick: Vec<u8>,
    wary: Vec<u8>,
    den: Vec<Option<[i32; 2]>>,
    ready: Vec<[u8; 2]>,
    since: Vec<u8>,
    act: Vec<[u8; 2]>,
    post: Vec<u16>,
    lift: Vec<[u16; 2]>,
    rank: Vec<u16>,
    kind: Vec<Kind>,
    based: bool,
    waves: bool,
    coming: [u8; ARMIES],
    share: usize,
    fallen: [VecDeque<(u64, u16)>; ARMIES],
    base: Base,
    hits: Vec<Hit>,
    shells: Vec<Shell>,
    events: Vec<Event>,
    eyes: Vec<u8>,
    shown: Vec<(u64, u8)>,
    camp_start: [Vec<u32>; ARMIES],
    camp_units: [Vec<u16>; ARMIES],
    bins: Vec<u32>,
    sorted: Vec<u32>,
    packed: Vec<[i32; 2]>,
    drift: Vec<[i32; 2]>,
}

fn length(x: i64, z: i64) -> i64 {
    ((x * x + z * z) as u64).isqrt() as i64
}

fn unit(x: i64, z: i64) -> [i32; 2] {
    let l = length(x, z);
    if l == 0 { [0, 0] } else { [(x * ONE as i64 / l) as i32, (z * ONE as i64 / l) as i32] }
}

fn bin(p: [i32; 2]) -> (i32, i32) {
    (((p[0] + HALF_X * ONE) / BIN).clamp(0, BINS_X - 1), ((p[1] + HALF_Z * ONE) / BIN).clamp(0, BINS_Z - 1))
}

impl World {
    pub fn new(count: usize, obstacles: &[Obstacle], seed: u64, rules: Rules) -> World {
        let count = count.min(MAX_UNITS);
        let mut world = World {
            tick: 0,
            random: seed | 1,
            obstacles: obstacles.to_vec(),
            ground: Ground::new(obstacles),
            fields: Vec::new(),
            users: vec![0; WAYPOINTS],
            squads: Vec::new(),
            position: Vec::with_capacity(count),
            previous: Vec::new(),
            velocity: vec![[0; 2]; count],
            facing: Vec::with_capacity(count),
            facing_before: Vec::new(),
            stride: Vec::with_capacity(count),
            gait: vec![[0; 2]; count],
            squad_of: Vec::with_capacity(count),
            army_of: Vec::with_capacity(count),
            aim: vec![[0; 2]; count],
            front: vec![[0; 2]; count],
            route: vec![0; count],
            blind: vec![0; count],
            stroll: vec![0; count],
            settle: vec![0; count],
            rest: vec![true; count],
            rest_next: vec![true; count],
            rest_packed: vec![true; count],
            fight: rules.fight,
            alive: vec![true; count],
            health: vec![HEALTH; count],
            bold: vec![false; count],
            target: vec![ALONE; count],
            prey: vec![ALONE; count],
            reload: (0..count).map(|i| (i * 13 % 30) as u8).collect(),
            kick: vec![0; count],
            wary: vec![0; count],
            den: vec![None; count],
            ready: vec![[0; 2]; count],
            since: vec![255; count],
            act: vec![[0; 2]; count],
            post: vec![ALONE; count],
            lift: vec![[0; 2]; count],
            rank: (0..count as u16).collect(),
            kind: vec![Kind::Soldier; count],
            based: false,
            waves: false,
            coming: [0; ARMIES],
            share: SHARE,
            fallen: Default::default(),
            base: Base::default(),
            hits: Vec::new(),
            shells: Vec::new(),
            events: Vec::new(),
            eyes: Vec::new(),
            shown: vec![(0, 0); count],
            camp_start: std::array::from_fn(|_| vec![0; (CAMPS_X * CAMPS_Z + 1) as usize]),
            camp_units: std::array::from_fn(|_| vec![0; count]),
            bins: vec![0; (BINS_X * BINS_Z + 1) as usize],
            sorted: vec![0; count],
            packed: vec![[0; 2]; count],
            drift: vec![[0; 2]; count],
        };
        world.base.board.team = [0, 1, 2, 3];
        for i in 0..WAYPOINTS {
            let (column, row) = (i as i32 % 8, i as i32 / 8);
            let goal = world.open_spot([(column * 2 - 7) * 17 * ONE, (row - 1) * 56 * ONE], ROOM);
            world.fields.push(Field::new(&world.ground, goal));
        }
        let mut waiting = [count - count / 2, count / 2];
        let squads = waiting[0].div_ceil(SQUAD) * 2;
        let ranks = (SQUAD / FILE) as i32;
        let (wide, deep) = (FILE as i32 * SLOT + SLOT, ranks * SLOT + SLOT / 2);
        let rows = ((2 * (HALF_Z - 6) * ONE) / wide).max(1);
        let columns = squads.div_ceil(2).div_ceil(rows as usize) as i32;
        let edge = (HALF_X - 14) * ONE;
        let front = (edge - (columns - 1) * deep).min(24 * ONE);
        let mut placed = 0;
        for s in 0..squads {
            let army = (s % 2) as u8;
            let side = if army == 0 { -1 } else { 1 };
            let (row, column) = ((s / 2) as i32 % rows, (s / 2) as i32 / rows);
            let centre = [side * (front + column * deep), (row * 2 - rows + 1) * wide / 2];
            let here = waiting[army as usize].min(SQUAD);
            waiting[army as usize] -= here;
            if here == 0 {
                continue;
            }
            let squad = Squad {
                field: world.nearest(centre),
                goal: centre,
                facing: [-side * ONE, 0],
                first: placed,
                count: here,
                members: here,
                wait: 10 + (s as u32 * 7) % 60,
                held: !rules.roam[army as usize],
            };
            for i in 0..here {
                let slot = Self::slot(&squad, i);
                let spot = [centre[0] + slot[0], centre[1] + slot[1]];
                world.position.push(world.open_spot(spot, 0));
                world.facing.push(squad.facing);
                world.stride.push([(i * 397 % 2048) as i32; 2]);
                world.squad_of.push(world.squads.len() as u16);
                world.army_of.push(army);
                world.bold[placed + i] = rules.roam[army as usize];
                world.kind[placed + i] = match i % 24 {
                    3 | 15 => Kind::Grenadier,
                    9 => Kind::Bazooka,
                    20 => Kind::Gunner,
                    6 => Kind::Sniper,
                    0 => Kind::Mortar,
                    _ => Kind::Soldier,
                };
            }
            placed += here;
            world.squads.push(squad);
            world.muster(world.squads.len() - 1);
            if !rules.roam[army as usize] {
                world.settle[placed - here..placed].fill(SETTLE);
            }
        }
        world.previous = world.position.clone();
        world.facing_before = world.facing.clone();
        world
    }

    pub fn with_bases(obstacles: &[Obstacle], piles: &[[i32; 2]], home: [i32; 2], seed: u64, start: Start) -> World {
        World::with_prizes(obstacles, piles, &[], home, seed, start)
    }

    pub fn with_prizes(obstacles: &[Obstacle], piles: &[[i32; 2]], prizes: &[[i32; 2]], home: [i32; 2], seed: u64, start: Start) -> World {
        let mut world = World::new(0, obstacles, seed, Rules { roam: [false; 2], fight: true });
        world.based = true;
        world.found(piles, prizes, home, start);
        world
    }

    pub fn skirmish(kinds: [Kind; 2], plastic: i32, seed: u64) -> World {
        let count = kinds.map(|k| (plastic / k.cost()) as usize);
        let mut world = World::new(count[0].max(count[1]) * 2, &[], seed, Rules { roam: [false; 2], fight: true });
        let mut seen = [0; 2];
        for i in 0..world.len() {
            let army = world.army_of[i] as usize;
            world.kind[i] = kinds[army];
            world.health[i] = kinds[army].health();
            if kinds[army].turret() && seen[army] < count[army] {
                world.base.board.guns.push(Gun { unit: i as u16, from: world.facing[i], to: world.facing[i] });
            }
            seen[army] += 1;
            if seen[army] > count[army] {
                world.release(i);
                (world.alive[i], world.squad_of[i]) = (false, ALONE);
            }
        }
        world
    }

    pub fn gift(&mut self, plastic: i32) {
        self.base.board.plastic = [plastic; ARMIES];
        for s in self.base.board.sites.iter_mut().filter(|s| s.make == Make::Quarters) {
            s.level = s.make.top();
            s.health = s.most();
        }
    }

    pub fn army(&self, i: usize) -> u8 {
        self.army_of[i]
    }

    pub fn len(&self) -> usize {
        self.position.len()
    }

    pub fn is_empty(&self) -> bool {
        self.position.is_empty()
    }

    pub fn positions(&self) -> &[[i32; 2]] {
        &self.position
    }

    pub fn health(&self, i: usize) -> i32 {
        self.health[i]
    }

    pub fn vigor(&self, out: &mut Vec<u8>) {
        out.clear();
        out.extend(self.health.iter().zip(&self.kind).map(|(&now, kind)| {
            let most = kind.health();
            if now >= most { 255 } else { (now * 255 / most).clamp(1, 254) as u8 }
        }));
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn alive(&self, i: usize) -> bool {
        self.alive[i]
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn gap(&self, i: usize) -> i64 {
        length((self.aim[i][0] - self.position[i][0]) as i64, (self.aim[i][1] - self.position[i][1]) as i64)
    }

    fn slot(squad: &Squad, i: usize) -> [i32; 2] {
        let file = (i % FILE) as i32 * 2 - FILE as i32 + 1;
        let ranks = squad.count.div_ceil(FILE) as i32;
        let rank = (i / FILE) as i32 * 2 - ranks + 1;
        let (across, back) = (file as i64 * SLOT as i64 / 2, rank as i64 * SLOT as i64 / 2);
        let (fx, fz) = (squad.facing[0] as i64, squad.facing[1] as i64);
        let one = ONE as i64;
        [((-fz * across - fx * back) / one) as i32, ((fx * across - fz * back) / one) as i32]
    }

    fn chance(&mut self, n: u64) -> usize {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        (self.random % n) as usize
    }

    fn free(&self, p: [i32; 2], margin: i32) -> bool {
        p[0].abs() <= HALF_X * ONE - EDGE
            && p[1].abs() <= HALF_Z * ONE - EDGE
            && self.ground.open(p)
            && !self.obstacles.iter().any(|o| o.covers(p[0], p[1], margin))
    }

    pub(crate) fn beside_site(&self, site: &Site, from: [i32; 2], spot: [i32; 2]) -> Option<[i32; 2]> {
        if self.free(spot, 2 * ONE) {
            return Some(spot);
        }
        let start = [site.at[0], site.at[1] - HALF_Z * ONE];
        let [x, z] = site.half().map(|h| (h + 4 * ONE) * 2);
        let ring = (0..16).map(|k| site.around(start, 2 * (x + z) * k / 16)).filter(|&p| self.free(p, 2 * ONE));
        ring.min_by_key(|p| (length((p[0] - from[0]) as i64, (p[1] - from[1]) as i64), *p))
    }

    fn open_spot(&self, p: [i32; 2], margin: i32) -> [i32; 2] {
        let p = [
            p[0].clamp(-HALF_X * ONE + EDGE + margin, HALF_X * ONE - EDGE - margin),
            p[1].clamp(-HALF_Z * ONE + EDGE + margin, HALF_Z * ONE - EDGE - margin),
        ];
        for ring in 0..60 {
            let r = ring * ONE;
            for (x, z) in [(0, -1), (1, 0), (0, 1), (-1, 0), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
                let q = [p[0] + x * r, p[1] + z * r];
                if self.free(q, 2 * ONE + margin) {
                    return q;
                }
            }
        }
        p
    }

    fn nearest(&self, p: [i32; 2]) -> usize {
        let gap = |f: &Field| length((f.goal[0] - p[0]) as i64, (f.goal[1] - p[1]) as i64);
        (0..WAYPOINTS).min_by_key(|&i| gap(&self.fields[i])).unwrap_or(0)
    }

    fn muster(&mut self, s: usize) {
        let squad = &self.squads[s];
        for i in squad.first..squad.first + squad.count {
            if self.squad_of[i] == s as u16 {
                let slot = Self::slot(squad, i - squad.first);
                self.aim[i] = [squad.goal[0] + slot[0], squad.goal[1] + slot[1]];
                self.front[i] = squad.facing;
                self.route[i] = squad.field as u16;
                self.blind[i] = 0;
            }
        }
    }

    fn led(&self, i: usize) -> bool {
        self.squad_of[i] != ALONE || self.route[i] as usize >= WAYPOINTS
    }

    fn stop(&mut self, i: usize) {
        self.release(i);
        self.route[i] = 0;
        self.users[0] += 1;
        self.settle[i] = SETTLE;
        self.bold[i] = false;
        self.front[i] = self.facing[i];
        self.blind[i] = 0;
    }

    fn release(&mut self, i: usize) {
        self.prey[i] = ALONE;
        let squad = self.squad_of[i];
        if squad == ALONE {
            self.users[self.route[i] as usize] -= 1;
        } else {
            self.squads[squad as usize].members -= 1;
            self.squad_of[i] = ALONE;
        }
    }

    pub(crate) fn command(&mut self, order: &Order) {
        let mut units = order.units.clone();
        units.sort_unstable();
        units.dedup();
        units.retain(|&u| self.army_of.get(u as usize) == Some(&order.army) && self.alive[u as usize] && self.inside(u as usize).is_none());
        if let Act::Strike { target } = order.act
            && self.mark(order.army, target).is_none()
        {
            return;
        }
        units.iter().for_each(|&u| self.den[u as usize] = None);
        if matches!(order.act, Act::Strike { .. } | Act::March { .. } | Act::Hunt { .. } | Act::Halt | Act::Aid { .. }) {
            units.iter().for_each(|&u| self.post[u as usize] = ALONE);
        }
        if !matches!(order.act, Act::Work { .. }) {
            self.base.trucks.iter_mut().filter(|t| units.contains(&t.unit)).for_each(|t| t.chore = None);
        }
        self.base.board.fixers.iter_mut().filter(|f| units.contains(&f.unit)).for_each(|f| f.charge = None);
        self.decree(order.army, order.act, &units);
        if units.is_empty() {
            return;
        }
        match order.act {
            Act::March { x, z } => self.march(units, [x, z], false),
            Act::Hunt { x, z } => self.march(units, [x, z], true),
            Act::Strike { target } => self.strike(order.army, units, target),
            Act::Halt => units.into_iter().for_each(|u| self.stop(u as usize)),
            _ => {}
        }
    }

    fn places(&self, goal: [i32; 2], facing: [i32; 2], count: usize, gap: i32) -> Vec<(i32, i32, [i32; 2])> {
        let spot = |row: i32, file: i32| {
            let (ahead, across) = (row as i64 * gap as i64, file as i64 * gap as i64 / 2);
            let (fx, fz, one) = (facing[0] as i64, facing[1] as i64, ONE as i64);
            [goal[0] + ((fx * ahead - fz * across) / one) as i32, goal[1] + ((fz * ahead + fx * across) / one) as i32]
        };
        let mut wide = (count as u64 * 2).isqrt().max(1) as i32;
        let reach = 2 * HALF_X * ONE / gap;
        let mut found = Vec::with_capacity(count);
        for strict in [true, true, true, false] {
            found.clear();
            let front = count as i32 / wide / 2;
            for row in (-reach..=front).rev().chain(front + 1..=reach) {
                for k in 0..wide {
                    let place = wide / 2 + if k % 2 == 0 { k / 2 } else { -(k + 1) / 2 };
                    let file = place * 2 - wide + 1;
                    let p = spot(row, file);
                    if self.free(p, ONE) && (!strict || self.ground.sees(goal, p)) {
                        found.push((row, file, p));
                        if found.len() == count {
                            return found;
                        }
                    }
                }
            }
            wide *= 2;
        }
        found.resize(count, (-reach, 0, goal));
        found
    }

    fn chart(&mut self, goal: [i32; 2]) -> usize {
        let spare = (WAYPOINTS..self.fields.len()).find(|&f| self.users[f] == 0);
        let field = Field::new(&self.ground, goal);
        match spare {
            Some(f) => {
                self.fields[f] = field;
                f
            }
            None => {
                self.fields.push(field);
                self.users.push(0);
                self.fields.len() - 1
            }
        }
    }

    fn march(&mut self, units: Vec<u16>, to: [i32; 2], bold: bool) {
        let (wheels, feet): (Vec<u16>, Vec<u16>) = units.into_iter().partition(|&u| self.kind[u as usize].class() != Class::Soldier);
        let to = [to[0].clamp(-HALF_X * ONE, HALF_X * ONE), to[1].clamp(-HALF_Z * ONE, HALF_Z * ONE)];
        let mut ahead = to;
        if let (Some(&u), false) = (wheels.first(), feet.is_empty()) {
            let here = self.position[u as usize];
            let way = unit((to[0] - here[0]) as i64, (to[1] - here[1]) as i64);
            ahead = [to[0] + way[0] * 9, to[1] + way[1] * 9];
        }
        if !feet.is_empty() {
            self.rank(feet, to, bold, SLOT);
        }
        if !wheels.is_empty() {
            self.rank(wheels, ahead, bold, WIDE);
        }
    }

    fn rank(&mut self, mut units: Vec<u16>, to: [i32; 2], bold: bool, gap: i32) {
        let goal = self.open_spot(to, 0);
        let mut sum = [0i64; 2];
        for &u in &units {
            let p = self.position[u as usize];
            sum = [sum[0] + p[0] as i64, sum[1] + p[1] as i64];
        }
        let n = units.len() as i64;
        let (dx, dz) = (goal[0] as i64 - sum[0] / n, goal[1] as i64 - sum[1] / n);
        let mut facing = unit(dx, dz);
        if length(dx, dz) < 4 * ONE as i64 {
            facing = self.front[units[0] as usize];
        }
        let mut places = self.places(goal, facing, units.len(), gap);
        places.sort_unstable_by_key(|p| (-p.0, p.1));
        let route = self.chart(goal);
        let (fx, fz) = (facing[0] as i64, facing[1] as i64);
        let position = &self.position;
        let ahead = |u: u16| position[u as usize][0] as i64 * fx + position[u as usize][1] as i64 * fz;
        let across = |u: u16| position[u as usize][1] as i64 * fx - position[u as usize][0] as i64 * fz;
        units.sort_unstable_by_key(|&u| (-ahead(u), u));
        let mut from = 0;
        for row in places.chunk_by(|a, b| a.0 == b.0) {
            units[from..from + row.len()].sort_unstable_by_key(|&u| (across(u), u));
            from += row.len();
        }
        for (&u, place) in units.iter().zip(&places) {
            let i = u as usize;
            self.release(i);
            self.users[route] += 1;
            self.route[i] = route as u16;
            self.aim[i] = place.2;
            self.settle[i] = 0;
            self.bold[i] = bold;
            self.front[i] = facing;
            self.blind[i] = 0;
        }
    }

    fn hurt(&mut self) {
        let mut k = 0;
        while k < self.hits.len() {
            if self.hits[k].due > self.tick {
                k += 1;
                continue;
            }
            let hit = self.hits.swap_remove(k);
            if hit.to & SITE != 0 {
                self.batter((hit.to & !SITE) as usize, hit.harm, hit.from);
                continue;
            }
            self.wound(hit.to as usize, hit.harm, hit.from, None);
        }
        let mut k = 0;
        while k < self.shells.len() {
            if self.shells[k].due > self.tick {
                k += 1;
                continue;
            }
            let shell = self.shells.swap_remove(k);
            self.burst(shell);
        }
    }

    fn wound(&mut self, i: usize, harm: i32, by: u16, blast: Option<[i32; 2]>) {
        if !self.alive[i] || self.covered(i) {
            return;
        }
        self.health[i] -= harm;
        self.kick[i] = KICK;
        self.wary[i] = WARY;
        if self.health[i] <= 0 {
            self.alive[i] = false;
            self.release(i);
            self.squad_of[i] = ALONE;
            self.gait[i] = [0; 2];
            self.events.push(Event::Fall { unit: i as u16, by, kind: self.kind[i], blast });
            if self.kind[i] == Kind::Windup {
                self.shells.push(Shell { due: self.tick + 1, at: self.position[i], from: i as u16, army: self.army_of[i], kind: Kind::Windup, high: false });
            }
            self.lost(i);
            self.bury(i);
        }
        self.alarm(i, by);
    }

    fn burst(&mut self, shell: Shell) {
        let Shell { at, from, army, kind, high, .. } = shell;
        let arms = kind.arms();
        let Some(Blast { reach, edge, wreck, .. }) = arms.blast else { return };
        self.events.push(Event::Blast { at, army, kind, high });
        for i in 0..self.position.len() {
            let (dx, dz) = ((self.position[i][0] - at[0]) as i64, (self.position[i][1] - at[1]) as i64);
            if !self.alive[i] || self.flying(i) != high || !self.foes(self.army_of[i], army) || dx.abs() >= reach || dz.abs() >= reach {
                continue;
            }
            let away = length(dx, dz);
            if away >= reach {
                continue;
            }
            let push = unit(dx, dz);
            let force = SHOVE * (reach - away) / reach;
            let class = self.kind[i].class();
            if class == Class::Soldier {
                self.velocity[i] = [0, 1].map(|k| self.velocity[i][k] + (push[k] as i64 * force / ONE as i64) as i32);
            }
            let harm = arms.harm[0] as i64 - (arms.harm[0] - edge) as i64 * away / reach;
            self.wound(i, harm as i32 * arms.good[class as usize] / 100, from, Some(at));
        }
        for n in 0..if high { 0 } else { self.base.board.sites.len() } {
            let site = &self.base.board.sites[n];
            let edge = site.edge(at, 0);
            if site.alive() && !site.exposed() && self.foes(site.army, army) && length((edge[0] - at[0]) as i64, (edge[1] - at[1]) as i64) < reach {
                self.batter(n, wreck, from);
            }
        }
    }

    fn foes(&self, a: u8, b: u8) -> bool {
        self.base.board.foes(a, b)
    }

    fn encamp(&mut self) {
        let camp = |p: [i32; 2]| (((p[0] + HALF_X * ONE) / CAMP).clamp(0, CAMPS_X - 1) + ((p[1] + HALF_Z * ONE) / CAMP).clamp(0, CAMPS_Z - 1) * CAMPS_X) as usize;
        for start in &mut self.camp_start {
            start.fill(0);
        }
        for i in (0..self.position.len()).filter(|&i| self.alive[i]) {
            self.camp_start[self.army_of[i] as usize][camp(self.position[i])] += 1;
        }
        for start in &mut self.camp_start {
            let mut sum = 0;
            for s in start {
                sum += *s;
                *s = sum;
            }
        }
        for i in (0..self.position.len()).rev().filter(|&i| self.alive[i]) {
            let army = self.army_of[i] as usize;
            let s = &mut self.camp_start[army][camp(self.position[i])];
            *s -= 1;
            self.camp_units[army][*s as usize] = i as u16;
        }
    }

    fn spot(&self, i: usize) -> u16 {
        let here = self.position[i];
        let (cx, cz) = ((here[0] + HALF_X * ONE) / CAMP, (here[1] + HALF_Z * ONE) / CAMP);
        let arms = self.arms(i);
        let (range, close) = (arms.range, arms.least);
        let wide = (range / CAMP as i64) as i32 + 1;
        let mut best = ALONE;
        let mut least = i64::MAX;
        let rows = (cz - wide).max(0)..=(cz + wide).min(CAMPS_Z - 1);
        let foes = (0..ARMIES).filter(|&a| self.foes(self.army_of[i], a as u8));
        for (foe, z) in foes.flat_map(|a| rows.clone().map(move |z| (a, z))) {
            let from = self.camp_start[foe][((cx - wide).max(0) + z * CAMPS_X) as usize] as usize;
            let to = self.camp_start[foe][((cx + wide).min(CAMPS_X - 1) + z * CAMPS_X + 1) as usize] as usize;
            for &u in &self.camp_units[foe][from..to] {
                let p = self.position[u as usize];
                let (dx, dz) = ((p[0] - here[0]) as i64, (p[1] - here[1]) as i64);
                let square = dx * dx + dz * dz;
                let fort = self.inside(u as usize).filter(|&n| self.base.board.sites[n].covered());
                let class = if fort.is_some() { Class::Building } else { self.kind[u as usize].class() };
                let good = arms.good[class as usize] as i64;
                if good == 0 || square >= range * range || square < close * close || !self.spotted(self.army_of[i], u as usize) {
                    continue;
                }
                let weak = 60 + 40 * self.health[u as usize] as i64 / self.kind[u as usize].health() as i64;
                let score = square * 100 / good * if fort.is_some() { 100 } else { weak * self.liking(i, u as usize) / 100 } / 100 + (((i as i64 * 31) ^ (u as i64 * 17)) & 63) * (1 << 20);
                if score < least && !fort.is_some_and(|n| self.holds_fire(i, n as u16 | SITE)) && self.clear(i, u, self.outlook(i, p), self.outlook(u as usize, here)) {
                    least = score;
                    best = fort.map_or(u, |n| n as u16 | SITE);
                }
            }
        }
        best
    }

    fn near(&self, i: usize) -> bool {
        let here = self.position[i];
        let sight = self.arms(i).range + 14 * ONE as i64;
        let wide = (sight / CAMP as i64) as i32 + 1;
        let (cx, cz) = ((here[0] + HALF_X * ONE) / CAMP, (here[1] + HALF_Z * ONE) / CAMP);
        (0..ARMIES).filter(|&a| self.foes(self.army_of[i], a as u8)).any(|foe| {
            ((cz - wide).max(0)..=(cz + wide).min(CAMPS_Z - 1)).any(|z| {
                let from = self.camp_start[foe][((cx - wide).max(0) + z * CAMPS_X) as usize] as usize;
                let to = self.camp_start[foe][((cx + wide).min(CAMPS_X - 1) + z * CAMPS_X + 1) as usize] as usize;
                self.camp_units[foe][from..to].iter().any(|&u| {
                    let p = self.position[u as usize];
                    let (dx, dz) = ((p[0] - here[0]) as i64, (p[1] - here[1]) as i64);
                    dx * dx + dz * dz < sight * sight && self.spotted(self.army_of[i], u as usize)
                })
            })
        })
    }

    fn drill(&mut self) {
        for i in 0..self.position.len() {
            if !self.alive[i] || self.kind[i].class() != Class::Soldier || self.kind[i] == Kind::Windup {
                continue;
            }
            self.since[i] = self.since[i].saturating_add(1);
            let armed = self.target[i] != ALONE;
            let medic = self.kind[i] == Kind::Medic;
            let wary = !medic && (armed || (self.fight && (self.tick + i as u64).is_multiple_of(16) && self.near(i)));
            self.wary[i] = if wary { WARY } else { self.wary[i].saturating_sub(1) };
            let was = self.ready[i][1];
            self.ready[i] = [was, if self.wary[i] > 0 { was.saturating_add(75) } else { was.saturating_sub(16) }];
            let act = match self.since[i] {
                _ if medic => 0,
                s if s < DRILL - WINDUP => WINDUP + s,
                _ if armed && self.reload[i] < WINDUP && self.arms(i).blast.is_some() => WINDUP - self.reload[i],
                _ => 0,
            };
            self.act[i] = [self.act[i][1], act];
        }
        for f in self.base.board.fixers.iter().filter(|f| f.busy) {
            let i = f.unit as usize;
            if self.kind[i] == Kind::Medic {
                self.wary[i] = 2;
                self.act[i][1] = 1 + ((self.tick + i as u64) % (DRILL as u64 - 1)) as u8;
            }
        }
    }

    fn shoot(&mut self) {
        self.encamp();
        for i in 0..self.position.len() {
            self.kick[i] = self.kick[i].saturating_sub(1);
            self.reload[i] = self.reload[i].saturating_sub(1);
            self.stroll[i] = self.stroll[i].saturating_sub(1);
            if !self.alive[i] || !self.kind[i].armed() || self.drops(i) {
                continue;
            }
            if self.inside(i).is_some_and(|n| !self.base.board.sites[n].manned()) {
                self.target[i] = ALONE;
                continue;
            }
            let turn = self.tick + i as u64;
            let kind = self.kind[i];
            let arms = self.arms(i);
            let (range, close) = (arms.range, arms.least);
            let first = matches!(kind, Kind::Bazooka | Kind::Mortar) && self.based;
            let mut target = self.target[i];
            if self.holds_fire(i, target) {
                target = ALONE;
            }
            if target != ALONE {
                let a = self.position[i];
                let far = |b: [i32; 2]| !(close..range + 2 * ONE as i64).contains(&length((a[0] - b[0]) as i64, (a[1] - b[1]) as i64));
                if self.aimed(&self.position, a, target).is_none_or(far) || !self.in_view(self.army_of[i], target) {
                    target = ALONE;
                }
            }
            let prey = self.prey[i];
            let held = prey != ALONE && target == prey;
            if (target == ALONE && turn.is_multiple_of(5)) || turn.is_multiple_of(40) && !held {
                target = if first { self.besiege(i, range, close) } else { ALONE };
                if target == ALONE {
                    target = self.spot(i);
                }
                if target == ALONE && self.based && arms.good[2] > 0 {
                    target = self.besiege(i, range, close);
                }
            }
            if prey != ALONE && turn.is_multiple_of(5) {
                if self.reaches(i, prey) {
                    target = prey;
                } else if held {
                    target = ALONE;
                }
            }
            self.target[i] = target;
            if kind == Kind::Windup {
                self.wind(i, target);
                continue;
            }
            let barrel = if kind.turret() { self.swing(i, target) } else { self.facing[i] };
            if target == ALONE || self.reload[i] > 0 {
                continue;
            }
            let a = self.position[i];
            let Some(b) = self.aimed(&self.position, a, target) else { continue };
            let (dx, dz) = ((b[0] - a[0]) as i64, (b[1] - a[1]) as i64);
            let look = unit(dx, dz);
            if look[0] * barrel[0] + look[1] * barrel[1] < 950 * ONE {
                continue;
            }
            let away = length(dx, dz);
            if !kind.roams() && self.inside(i).is_none() && length(self.velocity[i][0] as i64, self.velocity[i][1] as i64) > STILL {
                continue;
            }
            if self.stroll[i] == 0 && !kind.roams() {
                self.stroll[i] = STROLL + LINGER;
            }
            self.give_away(i, target);
            if arms.blast.is_some() {
                self.fire(i, target, b, away);
                continue;
            }
            let hit = (self.chance(100) as i64) < arms.odds - away / ONE as i64 || target & SITE != 0;
            self.reload[i] = arms.reload[0] + self.chance(arms.reload[1] as u64) as u8;
            self.kick[i] = KICK;
            self.since[i] = 0;
            if hit {
                let class = if target & SITE != 0 { Class::Building } else { self.kind[target as usize].class() };
                let harm = (arms.harm[0] + self.chance(arms.harm[1] as u64) as i32) * arms.good[class as usize] / 100;
                self.hits.push(Hit { due: self.tick + 1 + (away / BULLET as i64) as u64, to: target, from: i as u16, harm });
            }
            self.events.push(Event::Shot { from: i as u16, to: target, hit });
        }
    }

    fn fire(&mut self, i: usize, target: u16, aim: [i32; 2], away: i64) {
        let kind = self.kind[i];
        let arms = self.arms(i);
        let Some(Blast { flight, stray, .. }) = arms.blast else { return };
        let ticks = flight[0] + away / flight[1];
        let high = target & SITE == 0 && self.flying(target as usize);
        let lead = if target & SITE != 0 { [0; 2] } else { self.velocity[target as usize] };
        let stray = away / stray;
        let at = [0, 1].map(|k| {
            let wild = self.chance(2 * stray as u64 + 1) as i64 - stray;
            aim[k] + (lead[k] as i64 * ticks / 2 + wild) as i32
        });
        self.reload[i] = arms.reload[0] + self.chance(arms.reload[1] as u64) as u8;
        self.kick[i] = KICK;
        self.since[i] = 0;
        self.shells.push(Shell { due: self.tick + ticks as u64, at, from: i as u16, army: self.army_of[i], kind, high });
        self.events.push(Event::Lob { from: i as u16, to: at, ticks: ticks as u8, kind, high });
    }

    fn swing(&mut self, i: usize, target: u16) -> [i32; 2] {
        let here = self.position[i];
        let look = self.aimed(&self.position, here, target).map_or(self.facing[i], |p| unit((p[0] - here[0]) as i64, (p[1] - here[1]) as i64));
        let Some(gun) = self.base.board.guns.iter_mut().find(|g| g.unit as usize == i) else { return look };
        let was = gun.to;
        let bend = if (was[0] * look[0] + was[1] * look[1]) / ONE < -900 { [-was[1], was[0]] } else { look };
        let turned = unit((was[0] * 4 + bend[0]) as i64, (was[1] * 4 + bend[1]) as i64);
        *gun = Gun { from: was, to: if turned == [0, 0] { was } else { turned }, ..*gun };
        gun.to
    }

    fn crush(&mut self) {
        for k in 0..self.base.board.guns.len() {
            let u = self.base.board.guns[k].unit;
            let (t, v) = (u as usize, self.velocity[u as usize]);
            if self.kind[t] != Kind::Tank || !self.alive[t] || length(v[0] as i64, v[1] as i64) < 120 {
                continue;
            }
            let there = self.position[t];
            for i in 0..self.position.len() {
                let (dx, dz) = ((self.position[i][0] - there[0]) as i64, (self.position[i][1] - there[1]) as i64);
                let foe = self.alive[i] && self.foes(self.army_of[i], self.army_of[t]) && self.kind[i].class() == Class::Soldier && self.inside(i).is_none();
                if foe && dx * dx + dz * dz < CRUSH * CRUSH {
                    self.wound(i, 1000, u, None);
                }
            }
        }
    }

    fn quarry(&mut self, s: usize) -> Option<(usize, [i32; 2])> {
        if !self.fight || self.chance(3) == 0 {
            return None;
        }
        let own = self.army_of[self.squads[s].first];
        let from = self.chance(self.position.len() as u64);
        let n = self.position.len();
        let prey = (0..n).map(|k| (from + k) % n).find(|&u| self.alive[u] && self.foes(self.army_of[u], own))?;
        let goal = self.open_spot(self.position[prey], 2 * ONE);
        Some((self.nearest(goal), goal))
    }

    fn wander(&mut self) {
        for s in 0..self.squads.len() {
            let squad = &self.squads[s];
            if squad.held || squad.members == 0 {
                continue;
            }
            if squad.wait > 0 {
                self.squads[s].wait -= 1;
                continue;
            }
            let centre = squad.first + squad.count / 2;
            let Some(guide) = (centre..squad.first + squad.count).chain(squad.first..centre).find(|&i| self.squad_of[i] == s as u16) else { continue };
            let lead = self.position[guide];
            let gap = length((squad.goal[0] - lead[0]) as i64, (squad.goal[1] - lead[1]) as i64);
            if gap > 14 * ONE as i64 && !self.tick.is_multiple_of(900) {
                continue;
            }
            let mut found = self.quarry(s);
            for _ in 0..8 {
                if found.is_some() {
                    break;
                }
                let pick = self.chance(WAYPOINTS as u64);
                let shift = [self.chance(41) as i32 - 20, self.chance(31) as i32 - 15];
                let base = self.fields[pick].goal;
                let goal = self.open_spot([base[0] + shift[0] * ONE, base[1] + shift[1] * ONE], ROOM);
                let taken = |(o, q): (usize, &Squad)| o != s && length((q.goal[0] - goal[0]) as i64, (q.goal[1] - goal[1]) as i64) < APART;
                if !self.squads.iter().enumerate().any(taken) {
                    found = Some((pick, goal));
                    break;
                }
            }
            let (pick, goal) = match found {
                Some(new) => new,
                None => {
                    let other = self.chance(self.squads.len() as u64);
                    if self.squads[other].held || other == s {
                        self.squads[s].wait = 5;
                        continue;
                    }
                    let theirs = (self.squads[other].field, self.squads[other].goal);
                    let (field, goal) = (self.squads[s].field, self.squads[s].goal);
                    self.squads[other].field = field;
                    self.squads[other].goal = goal;
                    self.muster(other);
                    theirs
                }
            };
            let facing = unit((goal[0] - lead[0]) as i64, (goal[1] - lead[1]) as i64);
            let pause = 20 + self.chance(50) as u32;
            let squad = &mut self.squads[s];
            squad.field = pick;
            squad.goal = goal;
            if facing != [0, 0] {
                squad.facing = facing;
            }
            squad.wait = pause;
            self.muster(s);
        }
    }

    fn sort(&mut self) {
        self.bins.fill(0);
        for i in 0..self.position.len() {
            if self.alive[i] && self.inside(i).is_none() && !self.flying(i) {
                let (x, z) = bin(self.position[i]);
                self.bins[(x + z * BINS_X) as usize] += 1;
            }
        }
        let mut sum = 0;
        for b in &mut self.bins {
            sum += *b;
            *b = sum;
        }
        for i in (0..self.position.len()).rev() {
            if !self.alive[i] || self.inside(i).is_some() || self.flying(i) {
                continue;
            }
            let (x, z) = bin(self.position[i]);
            let b = &mut self.bins[(x + z * BINS_X) as usize];
            *b -= 1;
            self.sorted[*b as usize] = i as u32;
            self.packed[*b as usize] = self.position[i];
            self.drift[*b as usize] = self.velocity[i];
            self.rest_packed[*b as usize] = self.rest[i];
        }
    }

    fn trade(&mut self, i: usize, here: [i32; 2]) {
        let away = |a: [i32; 2], b: [i32; 2]| length((a[0] - b[0]) as i64, (a[1] - b[1]) as i64);
        let mine = self.aim[i];
        let far = away(here, mine);
        if self.squad_of[i] != ALONE || self.kind[i].class() != Class::Soldier || !(ONE as i64..NEAR).contains(&far) {
            return;
        }
        let (bx, bz) = bin(here);
        for z in (bz - 1).max(0)..=(bz + 1).min(BINS_Z - 1) {
            let from = self.bins[((bx - 1).max(0) + z * BINS_X) as usize] as usize;
            let to = self.bins[((bx + 1).min(BINS_X - 1) + z * BINS_X + 1) as usize] as usize;
            for k in from..to {
                let (u, there) = (self.sorted[k] as usize, self.packed[k]);
                if u == i || self.army_of[u] != self.army_of[i] || self.route[u] != self.route[i] || self.squad_of[u] != ALONE || self.settle[u] > 0 || self.kind[u].class() == Class::Vehicle {
                    continue;
                }
                let theirs = self.aim[u];
                if away(here, theirs) + away(there, mine) + SWAP < far + away(there, theirs) {
                    self.aim.swap(i, u);
                    return;
                }
            }
        }
    }

    fn dodge(&self, i: usize, here: [i32; 2], wish: [i32; 2], hand: i64) -> [i32; 2] {
        let one = ONE as i64;
        let (wx, wz) = (wish[0] as i64, wish[1] as i64);
        let reach = |k: usize, side: i32| {
            let end = here[k] + (wish[k] as i64 * LOOK as i64 / one) as i32;
            if side < 0 { here[k].min(end) - BODY as i32 } else { here[k].max(end) + BODY as i32 }
        };
        let (low, high) = (bin([reach(0, -1), reach(1, -1)]), bin([reach(0, 1), reach(1, 1)]));
        let mut turn = 0;
        for z in low.1..=high.1 {
            let (from, to) = (self.bins[(low.0 + z * BINS_X) as usize], self.bins[(high.0 + z * BINS_X + 1) as usize]);
            for k in from as usize..to as usize {
                let (dx, dz) = ((self.packed[k][0] - here[0]) as i64, (self.packed[k][1] - here[1]) as i64);
                let ahead = (dx * wx + dz * wz) / one;
                let side = (dz * wx - dx * wz) / one;
                if ahead <= 0 || ahead >= LOOK as i64 || side.abs() >= BODY || self.sorted[k] as usize == i {
                    continue;
                }
                let along = (self.drift[k][0] as i64 * wx + self.drift[k][1] as i64 * wz) / one;
                if along > SPEED as i64 / 2 || !self.rest_packed[k] && self.route[self.sorted[k] as usize] == self.route[i] {
                    continue;
                }
                let way = if side == 0 { hand } else { -side.signum() };
                turn += way * (BODY - side.abs()) * (LOOK as i64 - ahead) / LOOK as i64;
            }
        }
        let turn = (turn * 2).clamp(-one, one);
        unit(wx - wz * turn / one, wz + wx * turn / one)
    }

    pub fn step(&mut self, orders: &[Order]) {
        self.tick += 1;
        for order in orders {
            self.command(order);
        }
        self.events.clear();
        self.hurt();
        self.wander();
        if self.fight {
            self.chase();
            self.shoot();
            self.wits();
            self.crush();
        }
        self.drill();
        if self.based {
            self.manage();
        }
        self.surge();
        self.look();
        self.sort();
        std::mem::swap(&mut self.previous, &mut self.position);
        let mut resting = std::mem::take(&mut self.rest_next);
        let one = ONE as i64;
        let board = &self.base.board;
        let vehicles: Vec<usize> = self.base.trucks.iter().map(|t| t.unit()).chain(board.guns.iter().map(|g| g.unit)).chain(board.fixers.iter().map(|f| f.unit)).map(|u| u as usize).collect();
        for i in 0..self.previous.len() {
            let here = self.previous[i];
            if !self.alive[i] {
                self.position[i] = here;
                continue;
            }
            if self.perch(i) || self.falling(i) {
                resting[i] = true;
                continue;
            }
            if self.flying(i) {
                self.fly(i);
                resting[i] = true;
                continue;
            }
            if self.settle[i] > 0 {
                self.settle[i] -= 1;
                self.aim[i] = here;
            }
            let led = self.led(i);
            if !led && self.blind[i] > 0 && self.ground.open(here) {
                self.aim[i] = here;
                self.blind[i] = 0;
            }
            if led && (self.tick + i as u64).is_multiple_of(4) {
                self.trade(i, here);
            }
            let aim = self.aim[i];
            let (ax, az) = ((aim[0] - here[0]) as i64, (aim[1] - here[1]) as i64);
            let far = length(ax, az);
            let field = &self.fields[self.route[i] as usize];
            if self.blind[i] > 0 {
                self.blind[i] -= 1;
            } else if (self.tick + i as u64).is_multiple_of(4) && !self.ground.sees(here, aim) {
                self.blind[i] = 8;
            }
            let clear = self.blind[i] == 0;
            let mut wish = [0; 2];
            let way = length((field.goal[0] - here[0]) as i64, (field.goal[1] - here[1]) as i64);
            if led && !clear && (way > NEAR || self.ground.sees(field.goal, aim)) {
                wish = if self.blind[i] > 8 || way <= NEAR { field.lane(here) } else { field.direction(here) };
            }
            if wish == [0, 0] && far > one / 3 {
                wish = unit(ax, az);
            }
            let foe = self.target[i];
            let truck = self.kind[i].class() == Class::Vehicle;
            let hand = self.ways(self.army_of[i]).iter().product::<i32>() as i64;
            let top = match self.kind[i] {
                Kind::Truck => DRIVE,
                Kind::Tank => ROLL,
                Kind::Car => DASH,
                Kind::Fixer => DRIVE,
                Kind::Windup => WADDLE,
                _ => SPEED,
            };
            let ahead = || {
                let p = self.previous[foe as usize];
                let look = unit((p[0] - here[0]) as i64, (p[1] - here[1]) as i64);
                look[0] * wish[0] + look[1] * wish[1] > ONE * ONE / 2
            };
            let free = if self.prey[i] == ALONE { self.bold[i] } else { foe == self.prey[i] };
            let pause = self.kind[i].armed() && !self.kind[i].roams() && (self.stroll[i] > STROLL || self.stroll[i] == 0 && self.reload[i] <= BRAKE);
            let stand = foe != ALONE && self.kind[i] != Kind::Windup && self.post[i] == ALONE && (free || self.prey[i] == ALONE && (pause || !truck && foe & SITE == 0 && ahead()));
            if stand {
                wish = [0, 0];
            }
            let pace = if far > NEAR { top as i64 } else { (far / 4).min(top as i64) };
            let pace = pace * (960 + (self.rank[i] as i64 * 37) % 128) / one;

            let (bx, bz) = bin(here);
            let slips = self.post[i] != ALONE;
            if !truck && !slips && wish != [0, 0] && far > LOOK as i64 {
                wish = self.dodge(i, here, wish, hand);
            }
            let mut push = [0i64; 2];
            let mut walls = [[0i32; 2]; 8];
            let mut wall_count = 0;
            for z in (bz - 1).max(0)..=(bz + 1).min(BINS_Z - 1) {
                let from = self.bins[((bx - 1).max(0) + z * BINS_X) as usize] as usize;
                let to = self.bins[((bx + 1).min(BINS_X - 1) + z * BINS_X + 1) as usize] as usize;
                for k in from..to {
                    let (dx, dz) = (here[0] - self.packed[k][0], here[1] - self.packed[k][1]);
                    if dx.abs() >= SPACING || dz.abs() >= SPACING {
                        continue;
                    }
                    let spacing = if !stand && self.rest_packed[k] == self.rest[i] { SPACING } else { SQUEEZE };
                    let square = dx * dx + dz * dz;
                    if square >= spacing * spacing || self.sorted[k] as usize == i || slips && self.kind[self.sorted[k] as usize].class() == Class::Vehicle {
                        continue;
                    }
                    if square == 0 {
                        push[0] += if (i as u32) < self.sorted[k] { 300 } else { -300 };
                        continue;
                    }
                    let d = (square as u32).isqrt() as i64;
                    let gap = spacing as i64 - d;
                    let depth = gap + gap * gap * 3 / spacing as i64;
                    if gap > TOUCH && wall_count < walls.len() {
                        walls[wall_count] = [(dx as i64 * one / d) as i32, (dz as i64 * one / d) as i32];
                        wall_count += 1;
                    }
                    push[0] += dx as i64 * depth / d;
                    push[1] += dz as i64 * depth / d;
                }
            }
            for &u in &vehicles {
                if !self.alive[u] || !truck && self.foes(self.army_of[u], self.army_of[i]) && self.kind[u] == Kind::Tank {
                    continue;
                }
                let there = self.previous[u];
                let (dx, dz) = ((here[0] - there[0]) as i64, (here[1] - there[1]) as i64);
                let berth = if truck { BERTH as i64 * 3 / 2 } else { BERTH as i64 };
                if u == i || dx.abs() >= berth || dz.abs() >= berth {
                    continue;
                }
                let d = length(dx, dz).max(1);
                if d < berth {
                    let depth = (berth - d) / if slips { 16 } else if truck { 4 } else { 1 };
                    push[0] += (dx - dz * hand / 4) * depth / d;
                    push[1] += (dz + dx * hand / 4) * depth / d;
                }
            }
            if truck {
                push = push.map(|p| p / 2);
                wall_count = 0;
            }
            let want = [wish[0] as i64 * pace / one, wish[1] as i64 * pace / one];
            let old = self.velocity[i];
            let against = (push[0] * wish[0] as i64 + push[1] * wish[1] as i64) / one;
            let give = (one + against * 2).clamp(one / 8, one);
            let keep = [(old[0] as i64 * 2 + want[0] * give / one) / 3, (old[1] as i64 * 2 + want[1] * give / one) / 3];
            let aside = if against < 0 { [-push[1] * hand / 3, push[0] * hand / 3] } else { [0, 0] };
            let mut v = [keep[0] + (push[0] + aside[0]) / 2, keep[1] + (push[1] + aside[1]) / 2];
            for _ in 0..2 {
                for n in &walls[..wall_count] {
                    let (nx, nz) = (n[0] as i64, n[1] as i64);
                    let into = (v[0] * nx + v[1] * nz) / one;
                    if into < 0 {
                        v = [v[0] - nx * into / one, v[1] - nz * into / one];
                    }
                }
            }
            let speed = length(v[0], v[1]);
            let most = top as i64 * 3 / 2;
            if speed > most {
                v = [v[0] * most / speed, v[1] * most / speed];
            }
            let mut there = [here[0] + v[0] as i32, here[1] + v[1] as i32];
            if !self.ground.open(here) {
                let mut out = if led { field.direction(here) } else { [0, 0] };
                if out == [0, 0] {
                    let p = self.open_spot(here, 0);
                    out = unit((p[0] - here[0]) as i64, (p[1] - here[1]) as i64);
                }
                there = [here[0] + out[0] * SPEED / (2 * ONE), here[1] + out[1] * SPEED / (2 * ONE)];
            } else if !self.ground.open(there) {
                self.blind[i] = 40;
                let lane = if led { field.lane(here) } else { [0, 0] };
                let ahead = [0, 1].map(|k| here[k] + (lane[k] as i64 * pace.max(SPEED as i64 / 2) / one) as i32);
                if lane != [0, 0] && !stand && self.ground.open(ahead) {
                    there = ahead;
                } else if self.ground.open([there[0], here[1]]) {
                    there[1] = here[1];
                } else if self.ground.open([here[0], there[1]]) {
                    there[0] = here[0];
                } else {
                    there = here;
                }
            }
            let moved = [there[0] - here[0], there[1] - here[1]];
            self.position[i] = there;
            resting[i] = stand || far < 3 * one / 2;
            self.velocity[i] = keep.map(|k| k as i32);

            let travelled = length(moved[0] as i64, moved[1] as i64) as i32;
            let look = if travelled > 90 && far > one && !stand { unit(moved[0] as i64, moved[1] as i64) } else if let Some(p) = self.aimed(&self.previous, here, foe) {
                unit((p[0] - here[0]) as i64, (p[1] - here[1]) as i64)
            } else {
                self.front[i]
            };
            self.turn(i, look);

            let s = self.stride[i][1];
            self.stride[i] = [s & 2047, (s & 2047) + travelled.min(500)];
            let g = self.gait[i][1];
            let lively = (travelled * 255 / 300).min(255);
            self.gait[i] = [g, g + (lively - g) / 4 + (lively - g).signum()];
            self.gait[i][1] = self.gait[i][1].clamp(0, 255);
        }
        self.rest_next = std::mem::replace(&mut self.rest, resting);
    }

    pub fn view(&self, out: &mut Vec<UnitView>) {
        out.clear();
        let place = |p: [i32; 2]| p.map(|v| v as f32 / ONE as f32);
        out.extend((0..self.position.len()).map(|i| UnitView {
            from: place(self.previous[i]),
            to: place(self.position[i]),
            facing_from: self.facing_before[i].map(|v| (v * 31) as i16),
            facing_to: self.facing[i].map(|v| (v * 31) as i16),
            stride: self.stride[i].map(|v| v as u16),
            gait: self.gait[i].map(|v| v as u8),
            army: self.army_of[i],
            ready: self.ready[i],
            act: self.act[i],
            lift: if self.mended(i) { [self.lift[i][0] | MOUNTED, self.lift[i][1]] } else { self.lift[i].map(|l| l | if self.gunning(i) { MOUNTED } else { 0 }) },
            figure: match self.kind[i] {
                _ if !self.alive[i] || self.inside(i).is_some_and(|n| self.base.board.sites[n].make == Make::Bunker) => FALLEN,
                Kind::Truck | Kind::Fixer => self.kind[i].figure(i),
                kind if kind.armed() && kind != Kind::Gunner && self.gunning(i) => Kind::Soldier.figure(1) | self.kick[i] << 4,
                kind => kind.figure(i) | self.kick[i] << 4,
            },
        }));
        if self.waves {
            for (i, v) in out.iter_mut().enumerate() {
                if let Some((at, low)) = self.climb(i, self.previous[i]) {
                    (v.from, v.lift[0]) = (place(at), low);
                }
                if let Some((at, low)) = self.climb(i, self.position[i]) {
                    (v.to, v.lift[1]) = (place(at), low);
                }
            }
        }
    }

    pub fn checksum(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64 ^ self.tick ^ self.random;
        let mut add = |v: i32| h = (h ^ v as u32 as u64).wrapping_mul(0x0100_0000_01b3);
        for list in [&self.position, &self.velocity, &self.facing, &self.aim] {
            for p in list {
                add(p[0]);
                add(p[1]);
            }
        }
        for v in &self.health {
            add(*v);
        }
        if self.based {
            self.tally(&mut add);
        }
        h
    }
}
