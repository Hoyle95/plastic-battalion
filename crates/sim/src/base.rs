use crate::burner::Menace;
use crate::*;

pub const SITE: u16 = 0x8000;
pub const CAP: usize = 1000;
pub const ARMIES: usize = 4;
pub const QUEUE: usize = 10;
pub const LOAD: i32 = 24;
pub const TANK: i32 = 50;
pub const REST: u32 = 400;
const STAY: u32 = 1 << 30;
const PATIENCE: u64 = 6000;
pub const OPEN: usize = 8;
const PLOTS: usize = 16384;
pub const REACH: i32 = 48 * ONE;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Skill {
    #[default]
    Person,
    Easy,
    Normal,
    Hard,
    Empty,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub ai: [Skill; ARMIES],
    pub team: [u8; ARMIES],
    pub spot: [u8; ARMIES],
    pub plastic: i32,
    pub most: usize,
    pub trucks: usize,
    pub soldiers: usize,
    pub fog: bool,
}

impl Default for Start {
    fn default() -> Start {
        Start { ai: [Skill::Person, Skill::Normal, Skill::Empty, Skill::Empty], team: [0, 1, 2, 3], spot: [0, 1, 2, 3], plastic: 400, most: 500, trucks: 1, soldiers: 0, fog: true }
    }
}

impl Start {
    pub fn armies(&self) -> impl Iterator<Item = u8> + use<> {
        let ai = self.ai;
        (0..ARMIES as u8).filter(move |&a| ai[a as usize] != Skill::Empty)
    }
}

pub fn ways(spot: u8) -> [i32; 2] {
    [[1, 1], [-1, -1], [1, -1], [-1, 1]][spot as usize % ARMIES]
}

struct Level {
    pause: u64,
    trucks: (usize, usize, usize),
    rise: u64,
    attack: u64,
    wave: (usize, usize, usize),
    barracks: (usize, usize),
    gentle: Option<Gentle>,
    clever: bool,
}

#[derive(Clone, Copy)]
struct Gentle {
    rest: u64,
    stay: u64,
    most: usize,
}

impl Skill {
    fn level(self) -> Option<Level> {
        match self {
            Skill::Person | Skill::Empty => None,
            Skill::Easy => Some(Level { pause: 60, trucks: (3, 2, 2), rise: 8, attack: 8, wave: (8, 3, 24), barracks: (4, 1), gentle: Some(Gentle { rest: 4800, stay: 2400, most: 60 }), clever: false }),
            Skill::Normal => Some(Level { pause: 20, trucks: (4, 1, 5), rise: 4, attack: 3, wave: (24, 16, 140), barracks: (2, 3), gentle: None, clever: false }),
            Skill::Hard => Some(Level { pause: 10, trucks: (6, 1, 8), rise: 3, attack: 3, wave: (24, 16, 140), barracks: (2, 4), gentle: None, clever: true }),
        }
    }
}
const HEAP: i32 = 4000;
const PRIZE: i32 = 8000;
const RICH: i32 = 3;
pub const SCRAP: i32 = 8;
pub const MERGE: i32 = 4 * ONE;
const RIPE: u64 = 50;
const SNUG: i32 = 3 * ONE / 10;
const AIRY: i32 = 4 * ONE;
const HANDS: usize = 6;
const WORTHWHILE: i32 = 10;
const MENDING: u64 = 4;
const MELTERS: usize = 2;
const LOADING: u16 = 36;
const BAY: [i32; 2] = [861, 554];
const BAYS: usize = 11;
const ROOMY: i64 = 4400;
const GULP: i32 = 2;
const UNLOADING: u16 = 16;
const SETTLED: u32 = 20;
const NEARLY: i32 = 13 * ONE;

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Make {
    Quarters,
    Barracks,
    Depot,
    Tower,
    Garage,
    Bunker,
    Flak,
}

pub struct Plan {
    pub name: &'static str,
    pub cost: i32,
    pub half: [i32; 2],
    pub health: i32,
    pub ticks: i32,
}

impl Make {
    pub const ALL: [Make; 7] = [Make::Quarters, Make::Barracks, Make::Depot, Make::Tower, Make::Garage, Make::Bunker, Make::Flak];

    pub fn from(n: u8) -> Option<Make> {
        Self::ALL.get(n as usize).copied()
    }

    pub fn plan(self) -> Plan {
        let plan = |name, cost, x, z, health, ticks| Plan { name, cost, half: [x * ONE / 2, z * ONE / 2], health, ticks };
        match self {
            Make::Quarters => plan("Headquarters", 800, 14, 14, 12000, 900),
            Make::Barracks => plan("Barracks", 200, 12, 9, 6000, 300),
            Make::Depot => plan("Depot", 150, 9, 9, 4000, 240),
            Make::Tower => plan("Tower", 80, 5, 5, 2000, 160),
            Make::Garage => plan("Garage", 300, 14, 12, 8000, 400),
            Make::Bunker => plan("Bunker", 180, 10, 9, 6500, 280),
            Make::Flak => plan("Anti-air gun", 160, 8, 8, 3000, 240),
        }
    }

    pub fn half(self, turn: u8) -> [i32; 2] {
        let [x, z] = self.plan().half;
        if turn % 2 == 0 { [x, z] } else { [z, x] }
    }

    pub fn top(self) -> u8 {
        match self {
            Make::Quarters | Make::Tower => 3,
            Make::Barracks => 2,
            _ => 1,
        }
    }

    pub fn wait(cost: i32) -> i32 {
        (cost * 3 + 119) / 40
    }

    fn price(self, level: u8) -> i32 {
        match (self, level) {
            (Make::Quarters, 2) => 400,
            (Make::Quarters, 3) => 600,
            (Make::Barracks, 2) => 200,
            (Make::Tower, 2) => 100,
            (Make::Tower, 3) => 150,
            _ => 0,
        }
    }

    fn gain(self, level: u8) -> i32 {
        match (self, level) {
            (Make::Quarters, 2) => 6000,
            (Make::Quarters, 3) => 4000,
            (Make::Barracks, 2) => 2500,
            (Make::Tower, 2) => 2500,
            (Make::Tower, 3) => 1500,
            _ => 0,
        }
    }

    pub fn tier(self) -> u8 {
        match self {
            Make::Garage | Make::Bunker => 2,
            Make::Flak => 3,
            _ => 1,
        }
    }

    pub fn shares(self) -> bool {
        matches!(self, Make::Barracks | Make::Garage)
    }

    pub fn trains(self) -> &'static [Kind] {
        match self {
            Make::Quarters => &[Kind::Truck],
            Make::Barracks => &[Kind::Soldier, Kind::Grenadier, Kind::Bazooka, Kind::Gunner, Kind::Sniper, Kind::Mortar, Kind::Radio, Kind::Medic],
            Make::Garage => &[Kind::Tank, Kind::Car, Kind::Fixer, Kind::Copter, Kind::Windup],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Kind {
    Soldier,
    Truck,
    Grenadier,
    Bazooka,
    Gunner,
    Sniper,
    Mortar,
    Tank,
    Car,
    Fixer,
    Copter,
    Windup,
    Radio,
    Medic,
}

impl Kind {
    pub const COUNT: usize = 14;
    pub const ALL: [Kind; Kind::COUNT] = [Kind::Soldier, Kind::Truck, Kind::Grenadier, Kind::Bazooka, Kind::Gunner, Kind::Sniper, Kind::Mortar, Kind::Tank, Kind::Car, Kind::Fixer, Kind::Copter, Kind::Windup, Kind::Radio, Kind::Medic];

    pub(crate) fn bane(self) -> Kind {
        match self {
            Kind::Truck | Kind::Tank | Kind::Car | Kind::Fixer => Kind::Bazooka,
            Kind::Grenadier | Kind::Gunner | Kind::Mortar | Kind::Medic => Kind::Sniper,
            Kind::Sniper => Kind::Grenadier,
            _ => Kind::Gunner,
        }
    }

    pub fn cost(self) -> i32 {
        match self {
            Kind::Soldier => 20,
            Kind::Truck => 80,
            Kind::Grenadier => 45,
            Kind::Bazooka => 60,
            Kind::Gunner => 50,
            Kind::Sniper => 60,
            Kind::Mortar => 90,
            Kind::Tank => 220,
            Kind::Car => 160,
            Kind::Fixer => 110,
            Kind::Copter => 300,
            Kind::Windup => 120,
            Kind::Radio => 90,
            Kind::Medic => 60,
        }
    }

    pub fn ticks(self) -> i32 {
        match self {
            Kind::Soldier => 64,
            Kind::Truck => 175,
            Kind::Grenadier => 100,
            Kind::Bazooka => 112,
            Kind::Gunner => 112,
            Kind::Sniper => 138,
            Kind::Mortar => 150,
            Kind::Tank => 325,
            Kind::Car => 220,
            Kind::Fixer => 220,
            Kind::Copter => 420,
            Kind::Windup => 180,
            Kind::Radio => 200,
            Kind::Medic => 130,
        }
    }

    pub fn tier(self) -> u8 {
        match self {
            Kind::Copter | Kind::Windup | Kind::Radio => 3,
            _ if self.class() == Class::Soldier || self == Kind::Truck => 1,
            _ => 2,
        }
    }

    pub fn level(self) -> u8 {
        match self {
            Kind::Bazooka | Kind::Gunner | Kind::Sniper | Kind::Mortar | Kind::Radio | Kind::Medic => 2,
            _ => 1,
        }
    }

    pub fn health(self) -> i32 {
        match self {
            Kind::Truck => 200,
            Kind::Gunner => 130,
            Kind::Tank => 1200,
            Kind::Car => 520,
            Kind::Fixer => 360,
            Kind::Copter => 620,
            Kind::Windup => 320,
            _ => HEALTH,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Soldier => "Rifleman",
            Kind::Truck => "Truck",
            Kind::Grenadier => "Grenadier",
            Kind::Bazooka => "Bazooka",
            Kind::Gunner => "Machine gunner",
            Kind::Sniper => "Sniper",
            Kind::Mortar => "Mortar",
            Kind::Tank => "Tank",
            Kind::Car => "Armoured car",
            Kind::Fixer => "Repair truck",
            Kind::Copter => "Helicopter",
            Kind::Windup => "Wind-up bomb",
            Kind::Radio => "Radio man",
            Kind::Medic => "Medic",
        }
    }

    pub fn scrap(self) -> i32 {
        self.cost() / 2
    }

    pub fn figure(self, i: usize) -> u8 {
        match self {
            Kind::Soldier => (i * 7 % 5 < 2) as u8,
            Kind::Grenadier => 2,
            Kind::Bazooka => 3,
            Kind::Gunner => 4,
            Kind::Sniper => 5,
            Kind::Mortar => 6,
            Kind::Truck => 7,
            Kind::Tank => 8,
            Kind::Car => 9,
            Kind::Fixer => 10,
            Kind::Copter => 11,
            Kind::Windup => 12,
            Kind::Radio => 13,
            Kind::Medic => 14,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub make: Make,
    pub army: u8,
    pub spot: u8,
    pub turn: u8,
    pub at: [i32; 2],
    pub health: i32,
    pub built: i32,
    pub paid: i32,
    pub queue: u8,
    pub line: [Kind; QUEUE],
    pub level: u8,
    pub rising: bool,
    pub extra: i32,
    pub melted: i32,
    pub doomed: bool,
    pub(crate) asked: u32,
    pub progress: i32,
    pub rally: Option<[i32; 2]>,
    pub(crate) sent: u32,
    pub guard: Option<u16>,
    pub who: Kind,
    pub climb: u8,
    pub leaving: bool,
    pub(crate) step: [i32; 2],
    pub known: u8,
    pub crew: [u16; CREW],
    pub aim: [i32; 2],
    pub reload: u8,
}

impl Site {
    pub fn alive(&self) -> bool {
        self.health > 0
    }

    pub fn half(&self) -> [i32; 2] {
        self.make.half(self.turn)
    }

    pub fn way(&self) -> [i32; 2] {
        let side = ways(self.spot)[0];
        [[side, 0], [0, -side], [-side, 0], [0, side]][self.turn as usize % 4]
    }

    pub(crate) fn from(&self, at: [i32; 2], out: i32, along: i32) -> [i32; 2] {
        let way = self.way();
        [at[0] + way[0] * out + way[1].abs() * along, at[1] + way[1] * out + way[0].abs() * along]
    }

    pub(crate) fn front(&self) -> [i32; 2] {
        self.way().map(|v| v * ONE)
    }

    pub fn door(&self) -> [i32; 2] {
        self.from(self.at, self.half()[self.turn as usize % 2] + 3 * ONE, 0)
    }

    pub fn ready(&self) -> bool {
        self.alive() && self.built >= self.make.plan().ticks
    }

    pub fn most(&self) -> i32 {
        self.make.plan().health + (2..=self.level).map(|l| self.make.gain(l)).sum::<i32>()
    }

    pub fn price(&self) -> i32 {
        self.make.price(self.level + 1)
    }

    pub(crate) fn price_of(&self, level: u8) -> i32 {
        self.make.price(level)
    }

    pub fn rises(&self, tier: u8) -> bool {
        self.level < self.make.top() && (self.make != Make::Tower || self.level < 2 || tier > 1 && self.guard.is_some() && !self.leaving)
    }

    pub fn wants(&self) -> i32 {
        match self.rising {
            _ if self.doomed => 0,
            _ if self.unfinished() => self.make.plan().cost - self.paid,
            _ if self.hurt() => (self.most() - self.health + self.mend() - 1) / self.mend(),
            true if self.alive() => self.price() - self.extra,
            _ => 0,
        }
    }

    pub fn needy(&self) -> bool {
        !self.doomed && (self.unfinished() || self.hurt() || self.alive() && self.rising)
    }

    pub fn hurt(&self) -> bool {
        self.ready() && self.health < self.most()
    }

    pub fn working(&self) -> bool {
        self.ready() && !self.hurt() && !self.doomed
    }

    fn mend(&self) -> i32 {
        (self.most() * 2 / self.paid.max(1)).max(1)
    }

    pub fn unfinished(&self) -> bool {
        self.alive() && self.built < self.make.plan().ticks
    }

    pub fn edge(&self, from: [i32; 2], out: i32) -> [i32; 2] {
        let half = self.half();
        let (dx, dz) = (from[0] - self.at[0], from[1] - self.at[1]);
        let (cx, cz) = (dx.clamp(-half[0], half[0]), dz.clamp(-half[1], half[1]));
        let away = unit((dx - cx) as i64, (dz - cz) as i64);
        [self.at[0] + cx + away[0] * (out / ONE), self.at[1] + cz + away[1] * (out / ONE)]
    }

    pub(crate) fn around(&self, from: [i32; 2], shift: i32) -> [i32; 2] {
        let half = self.half().map(|h| h + 4 * ONE);
        let (dx, dz) = (from[0] - self.at[0], from[1] - self.at[1]);
        let (cx, cz) = (dx.clamp(-half[0], half[0]), dz.clamp(-half[1], half[1]));
        let (wide, deep) = (half[0] * 2, half[1] * 2);
        let start = if dz.abs() - half[1] >= dx.abs() - half[0] {
            if dz < 0 { cx + half[0] } else { wide + deep + half[0] - cx }
        } else if dx > 0 {
            wide + cz + half[1]
        } else {
            wide * 2 + deep + half[1] - cz
        };
        let s = (start + shift).rem_euclid(2 * (wide + deep));
        let [x, z] = if s < wide {
            [s - half[0], -half[1]]
        } else if s < wide + deep {
            [half[0], s - wide - half[1]]
        } else if s < wide * 2 + deep {
            [half[0] - (s - wide - deep), half[1]]
        } else {
            [-half[0], half[1] - (s - wide * 2 - deep)]
        };
        [self.at[0] + x, self.at[1] + z]
    }

    fn obstacle(&self) -> Obstacle {
        let half = self.half();
        Obstacle::Rect { x: self.at[0], z: self.at[1], half_x: half[0], half_z: half[1], cos: ONE, sin: 0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pile {
    pub at: [i32; 2],
    pub amount: i32,
    pub full: i32,
    pub scrap: bool,
    pub prize: bool,
    pub mix: [i32; ARMIES],
    pub ripe: u64,
    pub known: u8,
}

impl Pile {
    pub fn radius(&self) -> i32 {
        if self.prize { 8 * ONE } else { 5 * ONE }
    }

    fn reach(&self) -> i32 {
        if self.scrap { ONE + (self.amount.max(0).isqrt() * ONE / 2).min(6 * ONE) } else { self.radius() + 3 * ONE }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Job {
    Look,
    Going,
    Loading(u16),
    Returning,
    Unloading(u16),
    Parked,
    Fetching,
    Filling,
    Carrying,
    Squirting,
    Burning,
    Fleeing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flow {
    Pile(u16),
    Fill(u16),
    Build(u16),
    Empty(u16),
    Burn(u16),
}

#[derive(Clone, Copy, Debug)]
pub struct Hose {
    pub unit: u16,
    pub flow: Option<Flow>,
    pub load: i32,
    pub work: Option<u16>,
    pub duty: Duty,
    pub prey: Option<u16>,
}

pub(crate) struct Truck {
    pub unit: u16,
    pub job: Job,
    pub pile: Option<usize>,
    pub load: i32,
    pub since: u32,
    pub work: Option<usize>,
    pub chore: Option<usize>,
    pub duty: Duty,
    pub store: Option<usize>,
    pub(crate) flowing: bool,
    pub prey: u16,
    pub bidden: bool,
    pub flame: Option<u16>,
    pub menace: Menace,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Duty {
    Collect,
    Build,
}

#[derive(Clone, Copy, Debug)]
pub struct Gun {
    pub unit: u16,
    pub from: [i32; 2],
    pub to: [i32; 2],
}

#[derive(Clone, Default)]
pub struct Board {
    pub fixers: Vec<Fixer>,
    pub radios: Vec<Radio>,
    pub blips: Vec<Blip>,
    pub pinged: u64,
    pub now: u64,
    pub planes: Vec<Plane>,
    pub guns: Vec<Gun>,
    pub team: [u8; ARMIES],
    pub spot: [u8; ARMIES],
    pub tier: [u8; ARMIES],
    pub plastic: [i32; ARMIES],
    pub sites: Vec<Site>,
    pub piles: Vec<Pile>,
    pub hoses: Vec<Hose>,
    pub count: [usize; ARMIES],
    pub most: usize,
    pub over: Option<u8>,
    pub out: [bool; ARMIES],
    pub fog: bool,
    pub sight: Vec<u8>,
    pub explored: Vec<u8>,
}

#[derive(Default)]
pub(crate) struct Base {
    pub board: Board,
    pub trucks: Vec<Truck>,
    fixed: Vec<Obstacle>,
    pub(crate) ai: [Skill; ARMIES],
    wave: [u32; ARMIES],
    marched: [u64; ARMIES],
    stale: Vec<usize>,
    home: [i32; 2],
    force: [[i32; ARMIES]; ARMIES],
    tanks: [i32; ARMIES],
    mix: [[i32; Kind::COUNT]; ARMIES],
    air: [bool; ARMIES],
    search: [u32; ARMIES],
    spared: [bool; ARMIES],
}

impl Board {
    pub fn foes(&self, a: u8, b: u8) -> bool {
        self.team[a as usize] != self.team[b as usize]
    }

    pub fn mates(&self, n: usize) -> impl Iterator<Item = usize> {
        let own = &self.sites[n];
        let (make, army) = (own.make, own.army);
        let same = move |m: usize, s: &Site| m == n || make.shares() && s.make == make && s.army == army && s.alive();
        self.sites.iter().enumerate().filter(move |&(m, s)| same(m, s)).map(|(m, _)| m)
    }

    pub fn meltable(&self, n: usize, army: u8) -> bool {
        let other = |(m, s): (usize, &Site)| m != n && s.army == army && s.ready() && !s.doomed;
        self.sites.get(n).is_some_and(|s| s.army == army && s.alive()) && self.sites.iter().enumerate().any(other)
    }

    pub fn stands(&self, army: u8) -> bool {
        self.sites.iter().any(|s| s.army == army && s.alive())
    }
}

fn blocks(fixed: &[Obstacle], board: &Board) -> Vec<Obstacle> {
    let mut all = fixed.to_vec();
    all.extend(board.sites.iter().filter(|s| s.alive()).map(Site::obstacle));
    let whole = board.piles.iter().filter(|p| !p.scrap && p.amount > 0);
    all.extend(whole.map(|p| Obstacle::Circle { x: p.at[0], z: p.at[1], radius: p.radius() }));
    all
}

pub fn walk(fixed: &[Obstacle], board: &Board, site: &Site) -> Vec<[i32; 2]> {
    let Some(to) = site.rally else { return Vec::new() };
    let ground = Ground::new(&blocks(fixed, board));
    let near = |p: [i32; 2]| {
        let ring = |r: i32| [(0, 0), (0, -r), (r, 0), (0, r), (-r, 0), (r, r), (-r, r), (r, -r), (-r, -r)].map(|(x, z)| [p[0] + x * ONE, p[1] + z * ONE]);
        (0..40).flat_map(ring).find(|q| ground.open(*q)).unwrap_or(p)
    };
    let goal = near(to);
    let mut here = near(site.door());
    let field = Field::new(&ground, goal);
    let mut trail = vec![here];
    for _ in 0..600 {
        let (dx, dz) = ((goal[0] - here[0]) as i64, (goal[1] - here[1]) as i64);
        if length(dx, dz) <= ONE as i64 {
            break;
        }
        let way = if ground.sees(here, goal) { unit(dx, dz) } else { field.direction(here) };
        let next = [here[0] + way[0], here[1] + way[1]];
        if way == [0, 0] || !ground.open(next) {
            break;
        }
        here = next;
        trail.push(here);
    }
    trail.push(goal);
    trail
}

fn clears(fixed: &[Obstacle], board: &Board, make: Make, turn: u8, at: [i32; 2], room: i32) -> bool {
    let half = make.half(turn);
    if at[0].abs() + half[0] + room > HALF_X * ONE || at[1].abs() + half[1] + room > HALF_Z * ONE {
        return false;
    }
    let apart = |s: &Site| {
        let other = s.half();
        (s.at[0] - at[0]).abs() > half[0] + other[0] + room || (s.at[1] - at[1]).abs() > half[1] + other[1] + room
    };
    if !board.sites.iter().filter(|s| s.alive()).all(apart) {
        return false;
    }
    let steps = half.map(|h| (h * 2 + ONE - 1) / ONE);
    let piles: Vec<&Pile> = board.piles.iter().filter(|q| !q.scrap && (q.at[0] - at[0]).abs().max((q.at[1] - at[1]).abs()) < 40 * ONE).collect();
    (0..=steps[0]).all(|i| {
        (0..=steps[1]).all(|k| {
            let p = [at[0] - half[0] + half[0] * 2 * i / steps[0], at[1] - half[1] + half[1] * 2 * k / steps[1]];
            !fixed.iter().any(|o| o.covers(p[0], p[1], room)) && !piles.iter().any(|q| length((q.at[0] - p[0]) as i64, (q.at[1] - p[1]) as i64) < (q.radius() + room * 2) as i64)
        })
    })
}

impl World {
    pub(crate) fn roomy(&self, make: Make, at: [i32; 2]) -> bool {
        clears(&self.base.fixed, &self.base.board, make, 0, at, AIRY)
    }
}

pub fn fits(fixed: &[Obstacle], board: &Board, units: impl Iterator<Item = [i32; 2]>, army: u8, make: Make, turn: u8, at: [i32; 2]) -> bool {
    let half = make.half(turn);
    let near = |s: &Site| s.army == army && s.ready() && (s.at[0] - at[0]).abs() < REACH && (s.at[1] - at[1]).abs() < REACH;
    if !board.sites.iter().any(near) || !clears(fixed, board, make, turn, at, SNUG) {
        return false;
    }
    let inside = |p: [i32; 2]| (p[0] - at[0]).abs() < half[0] + ONE && (p[1] - at[1]).abs() < half[1] + ONE;
    !units.into_iter().any(inside)
}

impl Truck {
    pub fn unit(&self) -> u16 {
        self.unit
    }
}

impl World {
    pub fn board(&self) -> &Board {
        &self.base.board
    }

    pub fn kind(&self, i: usize) -> Kind {
        self.kind[i]
    }

    pub(crate) fn found(&mut self, piles: &[[i32; 2]], prizes: &[[i32; 2]], home: [i32; 2], start: Start) {
        self.base.fixed = self.obstacles.clone();
        self.base.ai = start.ai;
        self.base.board.most = start.most.min(CAP);
        self.base.board.team = start.team;
        self.base.board.fog = start.fog;
        self.base.home = home;
        self.base.board.spot = start.spot;
        self.base.board.plastic = start.ai.map(|a| if a == Skill::Empty { 0 } else { start.plastic });
        self.base.board.tier = [1; ARMIES];
        for (p, prize) in piles.iter().map(|p| (p, false)).chain(prizes.iter().map(|p| (p, true))) {
            let full = if prize { PRIZE } else { HEAP };
            self.base.board.piles.push(Pile { at: *p, amount: full, full, scrap: false, prize, mix: [0; ARMIES], ripe: 0, known: 255 });
        }
        let way = |army: u8| ways(start.spot[army as usize]);
        let place = |army: u8| [0, 1].map(|i| home[i] * way(army)[i]);
        for army in start.armies() {
            let at = place(army);
            let make = Make::Quarters;
            self.base.board.sites.push(Site {
                make,
                army,
                spot: start.spot[army as usize],
                turn: 0,
                at,
                health: make.plan().health,
                built: make.plan().ticks,
                paid: make.plan().cost,
                queue: 0,
                line: [Kind::Soldier; QUEUE],
                level: 1,
                rising: false,
                extra: 0,
                melted: 0,
                doomed: false,
                asked: 0,
                progress: 0,
                rally: None,
                sent: 0,
                guard: None,
                who: Kind::Soldier,
                climb: 0,
                leaving: false,
                step: at,
                known: 1 << start.team[army as usize],
                crew: [ALONE; CREW],
                aim: [ONE, 0],
                reload: 0,
            });
        }
        self.rebuild();
        for army in start.armies() {
            let ([side, up], at) = (way(army), place(army));
            for i in 0..start.soldiers as i32 {
                let spot = [at[0] + side * (16 * ONE + (i / 4) * SLOT), at[1] + (i % 4 * 2 - 3) * SLOT / 2];
                self.spawn(army, if i == 5 || i == 6 { Kind::Grenadier } else { Kind::Soldier }, spot);
            }
            for i in 0..start.trucks as i32 {
                let truck = self.spawn(army, Kind::Truck, [at[0] + side * 2 * ONE, at[1] + up * (11 + i * 6) * ONE]);
                if i == 0 {
                    self.keep_building(&truck.map_or(Vec::new(), |n| vec![n as u16]));
                }
            }
        }
        self.look();
    }

    pub(crate) fn rebuild(&mut self) {
        self.obstacles = blocks(&self.base.fixed, &self.base.board);
        self.ground = Ground::new(&self.obstacles);
        self.base.stale = (WAYPOINTS..self.fields.len()).rev().filter(|&f| self.users[f] > 0).collect();
        self.blind.fill(0);
    }

    pub(crate) fn ways(&self, army: u8) -> [i32; 2] {
        ways(self.base.board.spot[army as usize])
    }

    pub(crate) fn enlist(&mut self, army: u8, kind: Kind, at: [i32; 2], facing: [i32; 2]) -> usize {
        let i = self.position.len();
        self.position.push(at);
        self.previous.push(at);
        self.velocity.push([0; 2]);
        self.facing.push(facing);
        self.facing_before.push(facing);
        self.stride.push([(i as i32 * 397) % 2048; 2]);
        self.gait.push([0; 2]);
        self.squad_of.push(ALONE);
        let rank = self.army_of.iter().filter(|a| **a == army).count();
        self.rank.push(rank as u16);
        self.army_of.push(army);
        self.aim.push(at);
        self.front.push(facing);
        self.route.push(0);
        self.users[0] += 1;
        self.blind.push(0);
        self.stroll.push(0);
        self.settle.push(0);
        self.rest.push(true);
        self.rest_next.push(true);
        self.rest_packed.push(true);
        self.alive.push(true);
        self.health.push(kind.health());
        self.bold.push(false);
        self.target.push(ALONE);
        self.prey.push(ALONE);
        self.reload.push((rank * 13 % 30) as u8);
        self.kick.push(0);
        self.wary.push(0);
        self.den.push(None);
        self.ready.push([0; 2]);
        self.since.push(255);
        self.act.push([0; 2]);
        self.post.push(ALONE);
        self.shown.push((0, 0));
        self.lift.push([0; 2]);
        self.sorted.push(0);
        self.packed.push([0; 2]);
        self.drift.push([0; 2]);
        for list in &mut self.camp_units {
            list.push(0);
        }
        self.kind.push(kind);
        i
    }

    pub(crate) fn load_of(&self, i: usize) -> i32 {
        self.base.trucks.iter().find(|t| t.unit as usize == i).map_or(0, |t| t.load)
    }

    fn site(&self, n: u16, army: u8) -> Option<usize> {
        let n = n as usize;
        self.base.board.sites.get(n).filter(|s| s.army == army && s.alive()).map(|_| n)
    }

    pub(crate) fn decree(&mut self, army: u8, act: Act, units: &[u16]) {
        if !self.based || self.base.ai.get(army as usize).is_none_or(|a| *a == Skill::Empty) {
            return;
        }
        if self.base.board.out[army as usize] && !matches!(act, Act::Leave) {
            return;
        }
        let purse = army as usize;
        match act {
            Act::Build { make, turn, x, z } => {
                let Some(make) = Make::from(make).filter(|_| turn < 4) else { return };
                let living = (0..self.position.len()).filter(|&i| self.alive[i] && self.base.board.foes(self.army_of[i], army) && self.spotted(army, i)).map(|i| self.position[i]);
                let room = x.unsigned_abs() < (HALF_X * ONE) as u32 && z.unsigned_abs() < (HALF_Z * ONE) as u32;
                let open = self.base.board.sites.iter().filter(|s| s.army == army && s.unfinished()).count();
                if !room || self.base.board.tier[purse] < make.tier() || open >= OPEN || self.base.board.sites.len() >= PLOTS || self.base.board.sites.iter().filter(|s| s.alive()).count() >= 200 {
                    return;
                }
                if !fits(&self.base.fixed, &self.base.board, living, army, make, turn, [x, z]) {
                    return;
                }
                let health = make.plan().health / 10;
                let site = Site {
                    make,
                    army,
                    spot: self.base.board.spot[army as usize],
                    turn,
                    at: [x, z],
                    health,
                    built: 0,
                    paid: 0,
                    queue: 0,
                    line: [Kind::Soldier; QUEUE],
                    level: 1,
                    rising: false,
                    extra: 0,
                    melted: 0,
                    doomed: false,
                    asked: self.tick as u32,
                    progress: 0,
                    rally: None,
                    sent: 0,
                    guard: None,
                    who: Kind::Soldier,
                    climb: 0,
                    leaving: false,
                    step: [0; 2],
                    known: 1 << self.base.board.team[purse],
                    crew: [ALONE; CREW],
                    aim: [ways(self.base.board.spot[purse])[0] * ONE, 0],
                    reload: 0,
                };
                let n = self.plot(site);
                self.rebuild();
                for i in 0..self.position.len() {
                    let half = make.half(turn);
                    let near = |p: [i32; 2]| (p[0] - x).abs() < half[0] + 2 * ONE && (p[1] - z).abs() < half[1] + 2 * ONE;
                    if self.alive[i] && near(self.aim[i]) {
                        let from = if self.led(i) { self.aim[i] } else { self.position[i] };
                        self.aim[i] = self.open_spot(from, 0);
                        self.settle[i] = 0;
                    }
                }
                self.keep_building(units);
                self.assign(units, n);
                self.appoint(army, [x, z]);
            }
            Act::Work { site } => {
                if let Some(n) = self.site(site, army).filter(|&n| self.base.board.sites[n].needy()) {
                    self.assign(units, n);
                    self.base.trucks.iter_mut().filter(|t| units.contains(&t.unit)).for_each(|t| t.chore = Some(n));
                }
            }
            Act::Burn { target } => self.ignite(army, units, target),
            Act::Enter { site } => {
                if let Some(n) = self.site(site, army).filter(|&n| self.base.board.sites[n].welcomes()) {
                    self.enter(army, n, units);
                }
            }
            Act::Aim { site, target } => {
                if let Some(n) = self.site(site, army) {
                    self.focus(army, n, target);
                }
            }
            Act::Aid { unit } => self.aid(army, units, unit),
            Act::Out { site } => {
                if let Some(n) = self.site(site, army) {
                    self.dismiss(n);
                }
            }
            Act::Call { what, x, z } => self.call(army, units, what, [x, z]),
            Act::Leave => self.base.ai[army as usize] = Skill::Normal,
            Act::Duty { what } => {
                for t in self.base.trucks.iter_mut().filter(|t| units.contains(&t.unit)) {
                    t.duty = if what == 0 { Duty::Collect } else { Duty::Build };
                    if t.job == Job::Parked || t.duty == Duty::Collect && t.work.is_some() {
                        (t.work, t.job, t.since) = (None, Job::Look, 20);
                    }
                    let own = |prey: u16| prey != ALONE && prey & SITE != 0 && self.base.board.sites.get((prey & !SITE) as usize).is_some_and(|s| s.army == army);
                    if t.duty == Duty::Collect && t.job == Job::Burning && own(t.prey) {
                        (t.job, t.prey, t.flame, t.since) = (Job::Look, ALONE, None, 20);
                    }
                }
            }
            Act::Upgrade { site } => {
                let ready = |make: Make| self.base.board.sites.iter().any(|s| s.army == army && s.ready() && s.make == make);
                let Some(n) = self.site(site, army).filter(|&n| match (self.base.board.sites[n].make, self.base.board.sites[n].level) {
                    (Make::Quarters, 1) => ready(Make::Barracks),
                    (Make::Quarters, _) => ready(Make::Garage),
                    _ => true,
                }) else { return };
                let tier = self.base.board.tier[purse];
                let site = &mut self.base.board.sites[n];
                if !site.ready() || site.rising || !site.rises(tier) || site.doomed {
                    return;
                }
                (site.rising, site.asked) = (true, self.tick as u32);
                let at = site.at;
                self.keep_building(units);
                self.assign(units, n);
                self.appoint(army, at);
            }
            Act::Train { site, pick } => {
                let tier = self.base.board.tier[purse];
                let Some(n) = self.site(site, army).filter(|&n| !self.base.board.sites[n].doomed) else { return };
                let Some(&kind) = self.base.board.sites[n].make.trains().get(pick as usize) else { return };
                let board = &self.base.board;
                let n = board.mates(n).filter(|&m| !board.sites[m].doomed && board.sites[m].level >= kind.level()).min_by_key(|&m| (!board.sites[m].working(), board.sites[m].queue, m != n)).unwrap_or(n);
                let site = &mut self.base.board.sites[n];
                if tier >= kind.tier() && site.level >= kind.level() && (site.queue as usize) < QUEUE && self.base.board.plastic[purse] >= kind.cost() {
                    site.line[site.queue as usize] = kind;
                    site.queue += 1;
                    self.base.board.plastic[purse] -= kind.cost();
                }
            }
            Act::Cancel { site } => {
                let Some(n) = self.site(site, army) else { return };
                let board = &self.base.board;
                let n = board.mates(n).max_by_key(|&m| (board.sites[m].queue, m == n)).unwrap_or(n);
                let site = &mut self.base.board.sites[n];
                if site.queue > 0 {
                    site.queue -= 1;
                    if site.queue == 0 {
                        site.progress = 0;
                    }
                    self.base.board.plastic[purse] += site.line[site.queue as usize].cost();
                } else if site.rising {
                    self.base.board.plastic[purse] += site.extra;
                    (site.rising, site.extra) = (false, 0);
                }
            }
            Act::Rally { site, x, z } => {
                let Some(n) = self.site(site, army).filter(|&n| !self.base.board.sites[n].make.trains().is_empty()) else { return };
                let x = x.clamp(-HALF_X * ONE, HALF_X * ONE);
                let z = z.clamp(-HALF_Z * ONE, HALF_Z * ONE);
                self.base.board.sites[n].rally = Some([x, z]);
            }
            Act::Gather { pile } => {
                for t in &mut self.base.trucks {
                    if units.contains(&t.unit) && self.army_of[t.unit as usize] == army {
                        t.pile = Some(pile as usize).filter(|&p| p < self.base.board.piles.len());
                        t.job = if t.load > 0 { Job::Returning } else { Job::Look };
                        t.since = 1000;
                        t.work = None;
                        t.prey = ALONE;
                        t.duty = Duty::Collect;
                    }
                }
            }
            Act::March { .. } | Act::Hunt { .. } | Act::Strike { .. } | Act::Halt => {
                let since = if matches!(act, Act::Halt) { STAY } else { 0 };
                for t in &mut self.base.trucks {
                    if units.contains(&t.unit) {
                        t.job = Job::Parked;
                        t.since = since;
                        t.work = None;
                        t.prey = ALONE;
                    }
                }
            }
        }
    }

    pub(crate) fn lost(&mut self, i: usize) {
        if !self.based {
            return;
        }
        let mut at = self.position[i];
        if let Some(n) = self.inside(i) {
            let site = &mut self.base.board.sites[n];
            if site.guard == Some(i as u16) {
                (site.guard, site.leaving) = (None, false);
            }
            site.crew.iter_mut().filter(|u| **u == i as u16).for_each(|u| *u = ALONE);
            at = site.door();
        }
        self.post[i] = ALONE;
        self.base.board.count[self.army_of[i] as usize] -= 1;
        let worth = match self.kind[i] {
            Kind::Truck => Kind::Truck.scrap() + self.load_of(i) / 2,
            kind => kind.scrap(),
        };
        self.base.trucks.retain(|t| t.unit as usize != i);
        self.base.board.guns.retain(|g| g.unit as usize != i);
        self.base.board.fixers.retain(|f| f.unit as usize != i);
        self.base.board.radios.retain(|r| r.unit as usize != i);
        self.base.board.hoses.retain(|h| h.unit as usize != i);
        self.litter(at, worth, self.army_of[i]);
    }

    fn litter(&mut self, at: [i32; 2], worth: i32, army: u8) {
        if worth <= 0 {
            return;
        }
        let own: [i32; ARMIES] = std::array::from_fn(|a| if a == army as usize { worth } else { 0 });
        let piles = &mut self.base.board.piles;
        let near = |p: &&mut Pile| p.scrap && p.amount > 0 && length((p.at[0] - at[0]) as i64, (p.at[1] - at[1]) as i64) < MERGE as i64;
        if let Some(p) = piles.iter_mut().find(near) {
            p.amount += worth;
            p.full = p.full.max(p.amount);
            for (all, new) in p.mix.iter_mut().zip(own) {
                *all += new;
            }
            return;
        }
        let new = Pile { at, amount: worth, full: worth, scrap: true, prize: false, mix: own, ripe: self.tick + RIPE, known: 0 };
        match piles.iter_mut().find(|p| p.scrap && p.amount == 0) {
            Some(p) => *p = new,
            None => piles.push(new),
        }
    }

    pub(crate) fn batter(&mut self, n: usize, harm: i32, by: u16) {
        let site = &mut self.base.board.sites[n];
        if !site.alive() {
            return;
        }
        if let Some(u) = site.guard.filter(|_| site.exposed()) {
            return self.wound(u as usize, harm, by, None);
        }
        site.health -= harm;
        if self.waves && site.make == Make::Quarters {
            site.health = site.health.max(site.most() / 5);
        }
        if site.health <= 0 {
            site.health = 0;
            site.queue = 0;
            if self.waves {
                site.asked = self.tick as u32;
            }
            let guard = site.guard.take();
            let (at, worth, army) = (site.at, site.paid / 2, site.army);
            self.events.push(Event::Crash { site: n as u16, by });
            self.litter(at, worth, army);
            self.rebuild();
            self.evict(n, true);
            if let Some(u) = guard {
                self.wound(u as usize, i32::MAX / 2, by, Some(at));
            }
        }
    }

    pub(crate) fn aimed(&self, list: &[[i32; 2]], from: [i32; 2], target: u16) -> Option<[i32; 2]> {
        if target == ALONE {
            return None;
        }
        if target & SITE != 0 {
            let site = self.base.board.sites.get((target & !SITE) as usize)?;
            return site.alive().then(|| site.edge(from, 0));
        }
        let t = target as usize;
        self.alive[t].then(|| list[t])
    }

    pub(crate) fn besiege(&self, i: usize, range: i64, close: i64) -> u16 {
        let (here, army) = (self.position[i], self.army_of[i]);
        let mut best = ALONE;
        let mut least = range;
        for (n, s) in self.base.board.sites.iter().enumerate() {
            if s.alive() && !s.exposed() && self.base.board.foes(s.army, army) && self.in_view(army, n as u16 | SITE) && !self.holds_fire(i, n as u16 | SITE) {
                let p = s.edge(here, 0);
                let away = length((p[0] - here[0]) as i64, (p[1] - here[1]) as i64);
                if away < least && away >= close && self.clear(i, SITE, self.outlook(i, p), s.edge(here, 4 * ONE)) {
                    least = away;
                    best = n as u16 | SITE;
                }
            }
        }
        best
    }

    fn refresh(&mut self) {
        for _ in 0..2 {
            let Some(f) = self.base.stale.pop() else { return };
            if self.users[f] > 0 {
                self.fields[f] = Field::new(&self.ground, self.fields[f].goal);
            }
        }
    }

    pub(crate) fn go(&mut self, u: u16, by: [i32; 2], to: [i32; 2]) {
        let i = u as usize;
        let goal = self.open_spot(by, 0);
        let aim = self.open_spot(to, 0);
        let goal = if self.ground.sees(goal, aim) { goal } else { self.open_spot(aim.map(|v| v.div_euclid(2 * ONE) * 2 * ONE + ONE), 0) };
        let known = (WAYPOINTS..self.fields.len()).find(|&f| self.users[f] > 0 && self.fields[f].goal == goal);
        let route = known.unwrap_or_else(|| self.chart(goal));
        self.release(i);
        self.users[route] += 1;
        self.route[i] = route as u16;
        self.aim[i] = aim;
        self.settle[i] = 0;
        self.bold[i] = false;
        self.blind[i] = 0;
        let here = self.position[i];
        self.front[i] = unit((aim[0] - here[0]) as i64, (aim[1] - here[1]) as i64);
    }

    fn resume(&mut self, k: usize) {
        let t = &self.base.trucks[k];
        let Some(n) = t.chore else { return };
        let site = &self.base.board.sites[n];
        if !site.needy() {
            self.base.trucks[k].chore = None;
            return;
        }
        let free = t.work != Some(n) && matches!(t.job, Job::Look | Job::Going | Job::Returning | Job::Fetching | Job::Filling | Job::Carrying | Job::Squirting);
        if !free || site.hurt() && self.besieged(n) {
            return;
        }
        self.assign(&[self.base.trucks[k].unit], n);
    }

    fn haul(&mut self) {
        for k in 0..self.base.trucks.len() {
            let t = &self.base.trucks[k];
            let (u, i) = (t.unit, t.unit as usize);
            let here = self.position[i];
            let army = self.army_of[i];
            let (rank, [side, up]) = (self.rank[i] as i32, self.ways(army));
            let since = t.since + 1;
            let work = t.work.filter(|&n| self.base.board.sites[n].needy());
            (self.base.trucks[k].since, self.base.trucks[k].work) = (since, work);
            self.resume(k);
            let work = self.base.trucks[k].work;
            let close = |a: [i32; 2], reach: i32| length((a[0] - here[0]) as i64, (a[1] - here[1]) as i64) < reach as i64;
            if self.defend(k) {
                continue;
            }
            match self.base.trucks[k].job {
                Job::Burning => self.burn(k),
                Job::Fleeing => self.hide(k),
                Job::Parked if since > REST && since < STAY && length((self.aim[i][0] - here[0]) as i64, (self.aim[i][1] - here[1]) as i64) < 3 * ONE as i64 => {
                    (self.base.trucks[k].job, self.base.trucks[k].since) = (Job::Look, 20);
                }
                Job::Parked => {}
                Job::Look => {
                    if since < 20 {
                        continue;
                    }
                    self.base.trucks[k].since = 0;
                    let wanted = self.base.trucks[k].pile.filter(|&p| self.base.board.piles[p].amount > 0 && !self.guarded(self.base.board.piles[p].at, army));
                    if wanted.is_some_and(|p| self.base.board.piles[p].ripe > self.tick) {
                        self.base.trucks[k].since = 10;
                        continue;
                    }
                    if wanted.is_none() && self.base.trucks[k].load > 0 {
                        self.deliver(k);
                        continue;
                    }
                    if work.is_some() && self.base.board.plastic[army as usize] >= WORTHWHILE {
                        (self.base.trucks[k].job, self.base.trucks[k].since) = (Job::Fetching, 1000);
                        continue;
                    }
                    let home = work.or_else(|| self.home(here, army)).map_or(here, |n| self.base.board.sites[n].at);
                    let score = |p: &Pile| {
                        let far = |a: [i32; 2]| length((p.at[0] - a[0]) as i64, (p.at[1] - a[1]) as i64);
                        let small = if p.scrap { (LOAD - p.amount).max(0) as i64 * 3 * ONE as i64 } else { 0 };
                        far(home) * 2 + far(here) + small
                    };
                    let piles = &self.base.board.piles;
                    let team = self.base.board.team[army as usize];
                    let least = |p: &Pile| p.ripe <= self.tick && (!self.base.board.fog || p.known & 1 << team != 0) && p.amount >= if p.scrap { SCRAP } else { 1 } && !self.guarded(p.at, army);
                    let pick = wanted.or_else(|| (0..piles.len()).filter(|&p| least(&piles[p])).min_by_key(|&p| (score(&piles[p]), p)));
                    let Some(p) = pick else { continue };
                    let pile = piles[p];
                    let way = unit((here[0] - pile.at[0]) as i64, (here[1] - pile.at[1]) as i64);
                    let turn = (rank * 37 % 9 - 4) * 160 * side * up;
                    let way = unit((way[0] - way[1] * turn / ONE) as i64, (way[1] + way[0] * turn / ONE) as i64);
                    let spot = self.bay(k, p, way, side * up);
                    self.go(u, pile.at, spot);
                    self.base.trucks[k].pile = Some(p);
                    self.base.trucks[k].job = Job::Going;
                }
                Job::Going => {
                    let pile = self.base.trucks[k].pile.map(|p| self.base.board.piles[p]);
                    match pile.filter(|p| p.amount > 0) {
                        None => {
                            self.base.trucks[k].job = Job::Look;
                            self.base.trucks[k].since = 20;
                        }
                        Some(p) if close(p.at, p.reach() + 3 * ONE) => {
                            self.base.trucks[k].job = Job::Loading(LOADING);
                            self.front[i] = unit((p.at[0] - self.aim[i][0]) as i64, (p.at[1] - self.aim[i][1]) as i64);
                        }
                        Some(_) if since > 1200 => self.base.trucks[k].job = Job::Look,
                        _ => {}
                    }
                }
                Job::Loading(n) => {
                    let Some(p) = self.base.trucks[k].pile else { continue };
                    let pile = &mut self.base.board.piles[p];
                    let rich = if pile.prize { RICH } else { 1 };
                    let space = LOAD * rich - self.base.trucks[k].load;
                    let room = if pile.scrap && pile.amount < space + SCRAP { pile.amount } else { space.max(0) };
                    let took = if n == 0 && pile.scrap { room } else if n % 3 == 0 { room.min(pile.amount).min(GULP * rich) } else { 0 };
                    pile.amount -= took;
                    let (scrap, empty, at) = (pile.scrap, pile.amount == 0, pile.at);
                    self.base.trucks[k].load += took;
                    if scrap && took > 0 {
                        self.events.push(Event::Swept { x: at[0], z: at[1], worth: took, by: u });
                    }
                    if empty && !scrap && took > 0 {
                        self.rebuild();
                    }
                    if n > 0 && !empty && room > took {
                        self.base.trucks[k].job = Job::Loading(n - 1);
                        continue;
                    }
                    if scrap && (1..LOAD - 4).contains(&self.base.trucks[k].load) {
                        let away = |p: &Pile| length((p.at[0] - here[0]) as i64, (p.at[1] - here[1]) as i64);
                        let piles = &self.base.board.piles;
                        let more = (0..piles.len()).filter(|&p| piles[p].scrap && piles[p].amount > 0 && piles[p].ripe <= self.tick && away(&piles[p]) < 30 * ONE as i64).min_by_key(|&p| (away(&piles[p]), p));
                        if more.is_some() {
                            let t = &mut self.base.trucks[k];
                            (t.pile, t.job, t.since) = (more, Job::Look, 20);
                            continue;
                        }
                    }
                    if self.base.trucks[k].load == 0 {
                        self.base.trucks[k].job = Job::Look;
                        continue;
                    }
                    self.deliver(k);
                }
                Job::Returning => {
                    let Some(n) = self.home(here, army) else { continue };
                    let site = self.base.board.sites[n];
                    let there = since > SETTLED && self.gap(i) < 3 * ONE as i64;
                    if close(site.edge(here, 0), if there { NEARLY } else { 6 * ONE }) {
                        self.base.trucks[k].job = Job::Unloading(UNLOADING);
                        self.base.trucks[k].store = Some(n);
                    } else if since > 600 || there {
                        self.base.trucks[k].since = 0;
                        let slide = ((rank * 53 + if there { self.tick as i32 } else { 0 }) % 7 - 3) * ONE;
                        let edge = site.edge(here, 4 * ONE);
                        let flat = (edge[0] - site.at[0]).abs() > site.half()[0];
                        let spot = if flat { [edge[0], edge[1] + slide * up] } else { [edge[0] + slide * side, edge[1]] };
                        match self.beside_site(&site, here, spot) {
                            Some(clear) if clear != spot => self.go(u, clear, clear),
                            _ => self.go(u, site.at, spot),
                        }
                    }
                }
                Job::Unloading(0) => {
                    self.base.board.plastic[army as usize] += self.base.trucks[k].load;
                    self.base.trucks[k].load = 0;
                    self.base.trucks[k].job = Job::Look;
                    self.base.trucks[k].since = 20;
                }
                Job::Unloading(n) => self.base.trucks[k].job = Job::Unloading(n - 1),
                Job::Fetching | Job::Filling | Job::Carrying | Job::Squirting => self.build(k),
            }
        }
        let board = &mut self.base.board;
        board.hoses.clear();
        for t in &self.base.trucks {
            let work = t.work.map(|n| n as u16);
            let store = t.store.map(|n| n as u16);
            let flow = match t.job {
                _ if t.flame.is_some() => t.flame.map(Flow::Burn),
                Job::Loading(_) => t.pile.map(|p| Flow::Pile(p as u16)),
                Job::Unloading(_) => store.map(Flow::Empty),
                Job::Filling if t.flowing => store.map(Flow::Fill),
                Job::Squirting => work.map(Flow::Build),
                _ => None,
            };
            board.hoses.push(Hose { unit: t.unit, flow, load: t.load, work, duty: t.duty, prey: Some(t.prey).filter(|&p| p != ALONE) });
        }
    }

    fn bay(&self, k: usize, p: usize, way: [i32; 2], hand: i32) -> [i32; 2] {
        let pile = self.base.board.piles[p];
        let there = |t: &&Truck| t.pile == Some(p) && matches!(t.job, Job::Going | Job::Loading(_));
        let taken: Vec<[i32; 2]> = self.base.trucks.iter().enumerate().filter(|(n, t)| *n != k && there(t)).map(|(_, t)| self.aim[t.unit as usize]).collect();
        let place = |way: [i32; 2], out: i32| [0, 1].map(|c| pile.at[c] + way[c] * (out / 32) / (ONE / 32));
        let near = pile.reach();
        for out in [near, near + 2 * ONE] {
            let mut sides = [way; 2];
            for n in 0..BAYS {
                let [x, z] = sides[n % 2];
                if n > 0 {
                    let sin = if n % 2 == 0 { hand } else { -hand } * BAY[1];
                    sides[n % 2] = unit((x * BAY[0] - z * sin) as i64, (z * BAY[0] + x * sin) as i64);
                }
                let spot = place(sides[n % 2], out);
                if self.free(spot, 2 * ONE) && taken.iter().all(|t| length((t[0] - spot[0]) as i64, (t[1] - spot[1]) as i64) >= ROOMY) {
                    return spot;
                }
            }
        }
        place(way, near)
    }

    fn keep_building(&mut self, units: &[u16]) {
        self.base.trucks.iter_mut().filter(|t| units.contains(&t.unit)).for_each(|t| t.duty = Duty::Build);
    }

    fn assign(&mut self, units: &[u16], n: usize) {
        for t in self.base.trucks.iter_mut().filter(|t| units.contains(&t.unit)) {
            t.prey = ALONE;
            t.work = Some(n);
            t.job = if t.load > 0 { Job::Carrying } else { Job::Fetching };
            t.since = 1000;
        }
    }

    pub(crate) fn appoint(&mut self, army: u8, at: [i32; 2]) {
        let own = |t: &&mut Truck| self.army_of[t.unit as usize] == army;
        if self.base.trucks.iter_mut().filter(own).any(|t| t.duty == Duty::Build && !(t.job == Job::Parked && t.since >= STAY)) {
            return;
        }
        let far = |t: &&mut Truck| {
            let p = self.position[t.unit as usize];
            (t.job == Job::Parked, length((p[0] - at[0]) as i64, (p[1] - at[1]) as i64), t.unit)
        };
        if let Some(t) = self.base.trucks.iter_mut().filter(own).min_by_key(far) {
            t.duty = Duty::Build;
            if t.job == Job::Parked {
                (t.job, t.since) = (Job::Look, 20);
            }
        }
    }

    fn deliver(&mut self, k: usize) {
        let t = &mut self.base.trucks[k];
        (t.job, t.since) = (if t.work.is_some() { Job::Carrying } else { Job::Returning }, 1000);
    }

    fn gather(&mut self, k: usize) {
        let t = &mut self.base.trucks[k];
        (t.job, t.since, t.pile) = (Job::Look, 20, None);
    }

    fn short(&self, n: usize) -> i32 {
        let coming: i32 = self.base.trucks.iter().filter(|t| t.work == Some(n)).map(|t| t.load).sum();
        self.base.board.sites[n].wants() - coming
    }

    fn drive(&mut self, k: usize, n: usize) {
        let t = &self.base.trucks[k];
        let (u, work, here) = (t.unit, t.work, self.position[t.unit as usize]);
        let mates = self.base.trucks.iter().filter(|t| t.work == work);
        let (mut rank, mut count) = (0, 0);
        for m in mates {
            rank += (m.unit < u) as i32;
            count += 1;
        }
        self.base.trucks[k].since = 0;
        let site = self.base.board.sites[n];
        let spot = site.around(here, (rank * 2 - count + 1) * BERTH * 3 / 4);
        match self.beside_site(&site, here, spot) {
            Some(clear) if clear != spot => self.go(u, clear, clear),
            _ => self.go(u, site.at, spot),
        }
    }

    fn build(&mut self, k: usize) {
        let t = &self.base.trucks[k];
        let i = t.unit as usize;
        let (job, since, load) = (t.job, t.since, t.load);
        let (here, army) = (self.position[i], self.army_of[i]);
        let Some(n) = t.work.filter(|&n| self.base.board.sites[n].needy()) else {
            self.relieve(k);
            return;
        };
        let beside = |s: &Site, reach: i32| {
            let e = s.edge(here, 0);
            length((e[0] - here[0]) as i64, (e[1] - here[1]) as i64) < reach as i64
        };
        let there = since > SETTLED && self.gap(i) < 3 * ONE as i64;
        match job {
            Job::Fetching => {
                if self.short(n) <= 0 {
                    return;
                }
                let Some(store) = self.home(here, army).filter(|_| self.base.board.plastic[army as usize] >= WORTHWHILE) else { return self.gather(k) };
                if beside(&self.base.board.sites[store], if there { NEARLY } else { 6 * ONE }) {
                    self.base.trucks[k].job = Job::Filling;
                    self.base.trucks[k].store = Some(store);
                } else if since > 300 {
                    self.drive(k, store);
                }
            }
            Job::Filling => {
                let short = self.short(n);
                let purse = &mut self.base.board.plastic[army as usize];
                if *purse == 0 && load == 0 {
                    return self.gather(k);
                }
                let took = GULP.min(TANK - load).min(*purse).min(short).max(0);
                *purse -= took;
                let t = &mut self.base.trucks[k];
                t.load += took;
                t.flowing = took > 0;
                if t.load >= TANK || t.load > 0 && short <= took || took == 0 && t.load > 0 {
                    (t.job, t.since) = (Job::Carrying, 1000);
                } else if short <= 0 {
                    t.job = Job::Fetching;
                }
            }
            Job::Carrying => {
                if load == 0 {
                    self.base.trucks[k].job = Job::Fetching;
                } else if beside(&self.base.board.sites[n], if there { NEARLY } else { 6 * ONE }) {
                    self.base.trucks[k].job = Job::Squirting;
                } else if since > 300 {
                    self.drive(k, n);
                }
            }
            _ => {
                let slow = (self.tick + i as u64).is_multiple_of(MENDING);
                let site = &mut self.base.board.sites[n];
                let plan = site.make.plan();
                let gave = if site.hurt() && !slow { 0 } else { 1.min(load).min(site.wants()) };
                if site.hurt() {
                    site.health = (site.health + gave * site.mend()).min(site.most());
                    site.melted = site.melted.min(site.most() - site.health);
                } else if site.rising {
                    site.extra += gave;
                    let price = site.price();
                    if site.extra >= price {
                        (site.rising, site.extra, site.level) = (false, 0, site.level + 1);
                        site.paid += price;
                        site.health += site.make.gain(site.level);
                    }
                } else {
                    site.paid += gave;
                }
                let grown = |t: i32| plan.health * 9 / 10 * t / plan.ticks;
                let before = site.built;
                site.built = plan.ticks * site.paid.min(plan.cost) / plan.cost;
                site.health += grown(site.built) - grown(before);
                let t = &mut self.base.trucks[k];
                t.load -= gave;
                if t.load == 0 {
                    (t.job, t.since) = (Job::Fetching, 1000);
                }
            }
        }
    }

    fn relieve(&mut self, k: usize) {
        let t = &mut self.base.trucks[k];
        (t.work, t.job, t.since) = (None, Job::Look, 0);
    }

    fn dispatch(&mut self, army: u8) {
        for n in 0..self.base.board.sites.len() {
            let site = self.base.board.sites[n];
            if site.army != army || !site.alive() {
                continue;
            }
            if site.doomed && !self.base.board.meltable(n, army) {
                self.spare(n);
            }
            if site.hurt() && self.besieged(n) {
                for t in self.base.trucks.iter_mut().filter(|t| t.work == Some(n)) {
                    (t.work, t.job, t.since) = (None, Job::Look, 20);
                }
            }
        }
        let sites = &self.base.board.sites;
        let calls = |n: usize, s: &Site| s.army == army && s.alive() && (s.doomed || s.needy()) && !(s.hurt() && !s.doomed && self.besieged(n));
        let mut open: Vec<usize> = (0..sites.len()).filter(|&n| calls(n, &sites[n])).collect();
        let urgency = |s: &Site| if s.doomed { 1 } else if s.hurt() { 0 } else { 2 };
        open.sort_by_key(|&n| (urgency(&sites[n]), sites[n].asked, n));
        for n in open {
            let site = self.base.board.sites[n];
            let (at, first) = (site.at, urgency(&site));
            let prey = n as u16 | SITE;
            loop {
                let busy = self.base.trucks.iter().filter(|t| t.work == Some(n) || site.doomed && t.prey == prey && self.army_of[t.unit as usize] == army).count();
                let enough = match first {
                    0 => busy >= HANDS.min(((site.wants() + TANK - 1) / TANK) as usize),
                    1 => busy >= MELTERS,
                    _ => busy >= HANDS || self.short(n) <= 0,
                };
                if enough {
                    break;
                }
                let pick = (0..self.base.trucks.len()).filter(|&k| {
                    let t = &self.base.trucks[k];
                    let free = t.chore.is_none() && t.work.is_none_or(|w| first < 2 && urgency(&self.base.board.sites[w]) == 2);
                    t.duty == Duty::Build && self.army_of[t.unit as usize] == army && free && !matches!(t.job, Job::Parked | Job::Unloading(_) | Job::Burning | Job::Fleeing)
                });
                let best = pick.min_by_key(|&k| {
                    let t = &self.base.trucks[k];
                    let p = self.position[t.unit as usize];
                    (t.work.is_some(), length((p[0] - at[0]) as i64, (p[1] - at[1]) as i64), k)
                });
                let Some(k) = best else { break };
                let unit = self.base.trucks[k].unit;
                if site.doomed {
                    self.scald(&[unit], prey);
                } else {
                    self.assign(&[unit], n);
                }
            }
        }
    }

    pub(crate) fn home(&self, from: [i32; 2], army: u8) -> Option<usize> {
        let takes = |s: &Site| s.army == army && s.ready() && matches!(s.make, Make::Quarters | Make::Depot);
        let sites = &self.base.board.sites;
        (0..sites.len()).filter(|&n| takes(&sites[n])).min_by_key(|&n| {
            let e = sites[n].edge(from, 0);
            (self.beside_site(&sites[n], from, sites[n].edge(from, 4 * ONE)).is_none(), length((e[0] - from[0]) as i64, (e[1] - from[1]) as i64), n)
        })
    }

    fn share(&mut self, n: usize) {
        let board = &self.base.board;
        let level = board.sites[n].level;
        let spare = |m: usize| {
            let site = &board.sites[m];
            let first = site.working() as usize;
            site.queue as usize > first && site.line[first].level() <= level
        };
        let Some(from) = board.mates(n).filter(|&m| m != n && spare(m)).max_by_key(|&m| (board.sites[m].queue, std::cmp::Reverse(m))) else { return };
        let other = &mut self.base.board.sites[from];
        let first = other.working() as usize;
        let kind = other.line[first];
        other.line[first..].rotate_left(1);
        other.queue -= 1;
        if first == 0 {
            other.progress = 0;
        }
        let own = &mut self.base.board.sites[n];
        (own.line[0], own.queue, own.progress) = (kind, 1, 0);
    }

    fn produce(&mut self) {
        for n in 0..self.base.board.sites.len() {
            let site = &self.base.board.sites[n];
            if site.make.shares() && site.queue == 0 && site.working() {
                self.share(n);
            }
            let haste = self.haste(self.base.board.sites[n].army);
            let site = &mut self.base.board.sites[n];
            if !site.alive() {
                continue;
            }
            let plan = site.make.plan();
            if site.make == Make::Quarters && site.built >= plan.ticks && self.tick.is_multiple_of(10) {
                self.base.board.plastic[site.army as usize] += 1;
            }
            let rescue = site.make == Make::Quarters && site.ready() && !site.doomed && !self.base.trucks.iter().any(|t| self.army_of[t.unit as usize] == site.army);
            if site.queue == 0 || !site.working() && !rescue {
                continue;
            }
            let kind = site.line[0];
            site.progress += haste;
            let army = site.army;
            if site.progress < kind.ticks() || self.base.board.count[army as usize] >= self.base.board.most || !self.vacant(army) {
                let site = &mut self.base.board.sites[n];
                site.progress = site.progress.min(kind.ticks());
                continue;
            }
            let site = &mut self.base.board.sites[n];
            site.progress = 0;
            site.queue -= 1;
            site.line.rotate_left(1);
            site.sent += 1;
            let site = *site;
            let sent = match site.rally {
                Some(_) => self.base.board.sites.iter().filter(|s| s.army == site.army && s.make == site.make && s.rally == site.rally).map(|s| s.sent).sum(),
                None => site.sent,
            };
            let door = site.door();
            let Some(u) = self.spawn(site.army, kind, door) else { continue };
            if !matches!(kind, Kind::Truck) && kind.class() != Class::Soldier {
                let place = (sent as i32 - 1) % 12;
                let rally = site.rally.unwrap_or(site.from(door, 9 * ONE, 0));
                self.go(u as u16, rally, site.from(rally, -(place / 4) * WIDE, (place % 4 * 2 - 3) * WIDE / 2));
                self.front[u] = site.front();
            } else if kind != Kind::Truck {
                let place = (sent as i32 - 1) % 48;
                let rally = site.rally.unwrap_or(site.from(door, 7 * ONE, 0));
                let spot = site.from(rally, -(place / 8) * SLOT, (place % 8 * 2 - 7) * SLOT / 2);
                self.go(u as u16, rally, spot);
                self.front[u] = site.front();
            } else if let Some(rally) = site.rally {
                let near = |p: &Pile| p.amount > 0 && length((p.at[0] - rally[0]) as i64, (p.at[1] - rally[1]) as i64) < 9 * ONE as i64;
                let pile = self.base.board.piles.iter().position(near);
                self.base.trucks.last_mut().unwrap().pile = pile;
            }
        }
    }

    fn covet(&mut self, army: u8, collectors: &[(Duty, u16)]) {
        let Some(home) = self.base.board.sites.iter().find(|s| s.army == army && s.ready()).map(|s| s.at) else { return };
        let piles = &self.base.board.piles;
        let far = |p: usize| length((piles[p].at[0] - home[0]) as i64, (piles[p].at[1] - home[1]) as i64);
        let Some(best) = (0..piles.len()).filter(|&p| piles[p].prize && piles[p].amount > 0 && !self.guarded(piles[p].at, army)).min_by_key(|&p| (far(p), p)) else { return };
        let there = |u: u16| self.base.trucks.iter().any(|t| t.unit == u && t.pile.is_some_and(|p| piles[p].prize));
        let sent = collectors.iter().filter(|t| there(t.1)).count();
        if collectors.len() < 3 || sent * 3 >= collectors.len() {
            return;
        }
        let idle = |u: u16| self.base.trucks.iter().any(|t| t.unit == u && t.load == 0 && t.work.is_none());
        let Some(unit) = collectors.iter().map(|t| t.1).find(|&u| !there(u) && idle(u)) else { return };
        self.command(&Order { army, units: vec![unit], act: Act::Gather { pile: best as u16 } });
    }

    fn think(&mut self, army: u8, level: &Level) {
        let sites = self.base.board.sites.clone();
        let mine = |make: Make| sites.iter().filter(|s| s.army == army && s.alive() && s.make == make).count();
        let purse = |w: &World| w.base.board.plastic[army as usize];
        let trucks = self.base.trucks.iter().filter(|t| self.army_of[t.unit as usize] == army).count();
        let coming: usize = sites.iter().filter(|s| s.army == army && s.make == Make::Quarters).map(|s| s.queue as usize).sum();
        let own = self.base.trucks.iter().filter(|t| self.army_of[t.unit as usize] == army);
        let (builders, others): (Vec<_>, Vec<_>) = own.map(|t| (t.duty, t.unit)).partition(|t| t.0 == Duty::Build);
        let more = (trucks * 2 / 3).max(1).saturating_sub(builders.len());
        let units: Vec<u16> = others.iter().take(more).map(|t| t.1).collect();
        if !units.is_empty() {
            self.command(&Order { army, units, act: Act::Duty { what: 1 } });
        }
        self.covet(army, &others);
        let late = (self.tick as usize / 1200).saturating_sub(12) / 3;
        let fleet = (level.trucks.0 + (self.tick as usize / 1200 / level.trucks.1).min(level.trucks.2) + late.min(level.trucks.2)).min(self.base.board.most / if self.waves { 26 } else { 3 });
        let barracks = mine(Make::Barracks);
        let mut saving = 0;
        for (n, _) in sites.iter().enumerate().filter(|(_, s)| s.army == army && s.needy()) {
            saving += self.short(n).max(0);
        }
        let minutes = self.tick / 1200;
        let full = level.gentle.is_some_and(|g| self.fighters().filter(|&i| self.army_of[i] == army).count() >= g.most.min(16 + minutes as usize * 2));
        let idle = sites.iter().any(|s| s.army == army && s.ready() && s.make == Make::Garage && s.queue == 0);
        for (n, s) in sites.iter().enumerate().filter(|(_, s)| s.army == army && (s.working() || s.ready() && trucks == 0)) {
            let site = n as u16;
            match s.make {
                Make::Quarters if trucks + coming < fleet && s.queue < 2 => self.command(&Order { army, units: Vec::new(), act: Act::Train { site, pick: 0 } }),
                Make::Barracks if s.level < s.make.top() && !s.rising && minutes >= level.rise.div_ceil(2) && trucks >= 3 && saving == 0 && purse(self) >= 100 && !sites.iter().any(|o| o.army == army && o.alive() && o.rising) => {
                    self.command(&Order { army, units: Vec::new(), act: Act::Upgrade { site } })
                }
                Make::Barracks if !full && s.queue < 2 && (trucks + coming >= 3 || purse(self) >= 120) && purse(self) >= saving.min(100) && (!idle || purse(self) >= Kind::Tank.cost() || self.chance(if level.gentle.is_some() { 4 } else { 7 }) == 0) => {
                    let better = s.level > 1;
                    let radios = self.base.board.radios.iter().filter(|r| self.army_of[r.unit as usize] == army).count();
                    let pick = match self.chance(12) {
                        0..=6 if better && level.clever && let Some(kind) = self.counter(army) => s.make.trains().iter().position(|k| *k == kind).unwrap_or(0) as u8,
                        9 if better && self.base.board.tier[army as usize] >= 3 && radios < 2 => 6,
                        10 if better && self.menders(army, Kind::Medic) < 1 + self.base.board.count[army as usize] / 40 => 7,
                        0..=5 if better && self.outgunned(army) => 2,
                        4..=8 if better && self.walled(army) => 5,
                        0..=2 if minutes >= 1 => 1,
                        3 | 4 if better => 2,
                        5 | 6 if better => 3,
                        7 if better => 4,
                        8 if better => 5,
                        _ => 0,
                    };
                    self.command(&Order { army, units: Vec::new(), act: Act::Train { site, pick } });
                }
                Make::Garage if !full && !self.motored(army) && s.queue < 1 && purse(self) >= saving.min(100) => {
                    let wheels = self.fighters().filter(|&i| self.army_of[i] == army && self.kind[i].class() != Class::Soldier).count();
                    let fixers = self.menders(army, Kind::Fixer);
                    let top = self.base.board.tier[army as usize] >= 3;
                    let pick = match self.chance(12) {
                        0 | 1 if fixers < wheels.min(8) / 4 => 2,
                        0..=3 => 1,
                        4..=6 if top => 3,
                        7 if top => 4,
                        _ => 0,
                    };
                    self.command(&Order { army, units: Vec::new(), act: Act::Train { site, pick } });
                }
                Make::Quarters if s.level < s.make.top() && !s.rising && minutes >= level.rise * s.level as u64 * s.level as u64 && (s.level == 1 || mine(Make::Garage) > 0) && saving == 0 && purse(self) >= 120 => self.command(&Order { army, units: Vec::new(), act: Act::Upgrade { site } }),
                Make::Tower if s.rises(self.base.board.tier[army as usize]) && !s.rising && s.guard.is_some() && minutes >= level.rise && saving == 0 && purse(self) >= s.price() + 60 => self.command(&Order { army, units: Vec::new(), act: Act::Upgrade { site } }),
                _ => {}
            }
        }
        let better = self.base.board.tier[army as usize] >= 2;
        let next = if mine(Make::Quarters) == 0 {
            Some(Make::Quarters)
        } else if barracks == 0 {
            Some(Make::Barracks)
        } else if mine(Make::Depot) == 0 && minutes >= 1 {
            Some(Make::Depot)
        } else if better && mine(Make::Garage) < 1 + (minutes >= 12) as usize {
            Some(Make::Garage)
        } else if mine(Make::Tower) < (minutes as usize / 2).min(4).min(self.base.board.most / 50) {
            Some(Make::Tower)
        } else if better && mine(Make::Bunker) < (minutes as usize / 6).min(2) {
            Some(Make::Bunker)
        } else if self.base.board.tier[army as usize] >= 3 && self.base.air[army as usize] && mine(Make::Flak) < 2 {
            Some(Make::Flak)
        } else if barracks < 1 + (minutes as usize / level.barracks.0).min(level.barracks.1) {
            Some(Make::Barracks)
        } else {
            None
        };
        if let Some(make) = next
            && purse(self) >= if matches!(make, Make::Garage | Make::Quarters) { 120 } else { make.plan().cost }
            && let Some(home) = sites.iter().find(|s| s.army == army && s.ready())
        {
            for _ in 0..12 {
                let x = home.at[0] + (self.chance(81) as i32 - 40) * ONE;
                let z = home.at[1] + (self.chance(81) as i32 - 40) * ONE;
                let standing = |w: &World| w.base.board.sites.iter().filter(|s| s.alive()).count();
                let before = standing(self);
                if !clears(&self.base.fixed, &self.base.board, make, 0, [x, z], AIRY) {
                    continue;
                }
                self.command(&Order { army, units: Vec::new(), act: Act::Build { make: make as u8, turn: 0, x, z } });
                if standing(self) > before {
                    break;
                }
            }
        }
        self.garrison(army);
        self.radio(army, level);
        if let Some(gentle) = level.gentle {
            self.recall(army, gentle, &sites);
        }
        if self.waves {
            return self.campaign(army, &sites);
        }
        self.lead(army, level, &sites);
    }

    pub(crate) fn away(&self, i: usize, to: [i32; 2]) -> i64 {
        length((self.position[i][0] - to[0]) as i64, (self.position[i][1] - to[1]) as i64)
    }

    pub(crate) fn close(&self, i: usize, sites: &[[i32; 2]], reach: i32) -> bool {
        sites.iter().any(|s| self.away(i, *s) < (reach * ONE) as i64)
    }

    pub(crate) fn charge(&mut self, army: u8, mut units: Vec<usize>, most: usize, to: [i32; 2]) {
        units.sort_by_cached_key(|&i| (self.away(i, to), i));
        units.truncate(most);
        let units = units.into_iter().map(|i| i as u16).collect();
        self.command(&Order { army, units, act: Act::Hunt { x: to[0], z: to[1] } });
    }

    fn take_pity(&mut self) {
        self.base.spared = std::array::from_fn(|a| if self.waves { self.weak(a as u8) } else { self.beaten_enough(a as u8) });
    }

    pub(crate) fn spares(&self, foe: u8) -> bool {
        self.base.spared[foe as usize]
    }

    pub(crate) fn holds_fire(&self, i: usize, target: u16) -> bool {
        target != ALONE && target & SITE != 0 && (self.waves || self.base.ai[self.army_of[i] as usize] == Skill::Easy) && self.spares(self.base.board.sites[(target & !SITE) as usize].army)
    }

    fn beaten_enough(&self, foe: u8) -> bool {
        let left = || self.base.board.sites.iter().filter(|s| s.army == foe && s.ready());
        let sound = left().any(|s| s.make == Make::Quarters && s.health * 2 > s.most());
        self.base.ai[foe as usize] == Skill::Person && (!sound || left().count() <= 2)
    }

    fn recall(&mut self, army: u8, gentle: Gentle, sites: &[Site]) {
        let own: Vec<[i32; 2]> = sites.iter().filter(|s| s.army == army && s.alive()).map(|s| s.at).collect();
        let late = self.tick - self.base.marched[army as usize] > gentle.stay;
        let spared: Vec<[i32; 2]> = sites.iter().filter(|s| s.alive() && self.foes(s.army, army) && self.spares(s.army)).map(|s| s.at).collect();
        let away: Vec<u16> = self.fighters().filter(|&i| self.army_of[i] == army && self.bold[i] && !self.close(i, &own, 60) && (late || self.close(i, &spared, 70))).map(|i| i as u16).collect();
        if let Some(home) = sites.iter().find(|s| s.army == army && s.alive()).filter(|_| !away.is_empty()) {
            let [x, z] = home.edge([0, 0], 16 * ONE);
            self.command(&Order { army, units: away, act: Act::March { x, z } });
        }
    }

    fn lead(&mut self, army: u8, level: &Level, sites: &[Site]) {
        let of = |pick: &dyn Fn(u8) -> bool| sites.iter().filter(|s| s.alive() && pick(s.army)).map(|s| s.at).collect::<Vec<_>>();
        let own = of(&|a| a == army);
        let Some(&home) = own.first() else { return };
        if !self.tick.is_multiple_of(100) {
            return;
        }
        self.reckon(army);
        let soldiers: Vec<usize> = self.fighters().filter(|&i| self.army_of[i] == army).collect();
        if soldiers.is_empty() {
            return;
        }
        let foes: Vec<usize> = self.fighters().filter(|&i| self.foes(self.army_of[i], army) && self.spotted(army, i)).collect();
        let raid: Vec<usize> = foes.iter().copied().filter(|&i| self.close(i, &own, 45)).collect();
        if let Some(&first) = raid.iter().min_by_key(|&&i| (self.away(i, home), i)) {
            let to = self.position[first];
            let need = raid.len() * 2 + 8;
            let all = soldiers.len();
            self.charge(army, soldiers, need, to);
            if need * 2 >= all {
                return;
            }
            return self.advance(army, level, sites, home, need);
        }
        let friends = of(&|a| a != army && !self.foes(a, army));
        let raid: Vec<usize> = foes.iter().copied().filter(|&i| self.close(i, &friends, 45)).collect();
        if raid.len() >= 6 {
            let to = self.position[raid[0]];
            let most = soldiers.len().div_ceil(2).min(raid.len() * 2 + 8);
            self.charge(army, soldiers, most, to);
            return self.advance(army, level, sites, home, most);
        }
        let targets: Vec<[i32; 2]> = sites.iter().filter(|s| self.foes(s.army, army) && self.base.board.knows(army, s) && !(level.gentle.is_some() && self.spares(s.army))).map(|s| s.at).collect();
        let home_by_now = level.gentle.is_some_and(|g| self.tick - self.base.marched[army as usize] > g.stay);
        let idle = |i: usize| self.target[i] == ALONE && self.velocity[i] == [0, 0];
        let front: Vec<usize> = soldiers.iter().copied().filter(|&i| idle(i) && !self.close(i, &own, 60) && (targets.is_empty() || self.close(i, &targets, 70))).collect();
        if self.tick.is_multiple_of(200)
            && !home_by_now
            && front.len() >= if targets.is_empty() { 1 } else { 6 }
        {
            let near = targets.iter().min_by_key(|t| self.away(front[0], **t)).copied();
            let to = near.unwrap_or_else(|| self.seek(army, None));
            self.charge(army, front, usize::MAX, to);
        }
        self.advance(army, level, sites, home, 0);
    }

    fn advance(&mut self, army: u8, level: &Level, sites: &[Site], home: [i32; 2], busy: usize) {
        if self.tick < level.attack * 1200 || !self.tick.is_multiple_of(400) {
            return;
        }
        if level.gentle.is_some_and(|g| self.tick - self.base.marched[army as usize] < g.rest) {
            return;
        }
        let soldiers: Vec<usize> = self.fighters().filter(|&i| self.army_of[i] == army).collect();
        let count = soldiers.len() - busy;
        let wanted = level.wave.0 + self.base.wave[army as usize] as usize * level.wave.1;
        let most = self.base.board.most;
        let ready = wanted.min(level.wave.2 * most.max(500) / 500).min(most * 2 / 3);
        if count < level.wave.0.min(ready) {
            return;
        }
        let Some(foe) = self.rival(army, level, home, sites) else { return };
        let against = self.base.force[army as usize][foe as usize] as usize;
        let waited = self.tick - self.base.marched[army as usize] >= PATIENCE;
        if count < ready && count < against * 2 + 10 && !waited {
            return;
        }
        let prey = sites.iter().filter(|s| s.army == foe && self.base.board.knows(army, s)).min_by_key(|s| length((s.at[0] - home[0]) as i64, (s.at[1] - home[1]) as i64));
        let to = match prey {
            Some(prey) => prey.edge(home, 12 * ONE),
            None => self.seek(army, Some(foe)),
        };
        self.base.wave[army as usize] += 1;
        self.base.marched[army as usize] = self.tick;
        self.charge(army, soldiers, wanted.min(count), to);
    }

    fn radio(&mut self, army: u8, level: &Level) {
        let what = self.chance(2) as u8;
        if self.base.board.plastic[army as usize] < CALLS[what as usize].1 + 150 {
            return;
        }
        let units: Vec<u16> = self.base.board.radios.iter().filter(|r| r.wait == 0 && self.army_of[r.unit as usize] == army).map(|r| r.unit).collect();
        let board = &self.base.board;
        let seen = board.sites.iter().filter(|s| s.alive() && self.foes(s.army, army) && board.sees(army, s.at) && !(level.gentle.is_some() && self.spares(s.army))).map(|s| s.at);
        let (Some(at), false) = (seen.min_by_key(|p| (p[0] as i64).pow(2) + (p[1] as i64).pow(2)), units.is_empty()) else { return };
        self.command(&Order { army, units, act: Act::Call { what, x: at[0], z: at[1] } });
    }

    pub(crate) fn corner(&self, army: u8) -> [i32; 2] {
        [0, 1].map(|i| self.base.home[i] * self.ways(army)[i])
    }

    fn seek(&mut self, army: u8, foe: Option<u8>) -> [i32; 2] {
        let n = army as usize;
        self.base.search[n] += 1;
        if let Some(foe) = foe.filter(|_| self.base.search[n] % 3 == 1) {
            return self.corner(foe);
        }
        let blind: Vec<usize> = (0..WAYPOINTS).filter(|&f| !self.base.board.sees(army, self.fields[f].goal)).collect();
        let pick = self.chance(blind.len().max(1) as u64);
        blind.get(pick).map_or(self.fields[0].goal, |&f| self.fields[f].goal)
    }

    fn reckon(&mut self, army: u8) {
        let (mut force, mut tanks, mut air) = ([0; ARMIES], 0, false);
        for i in self.fighters().filter(|&i| self.foes(self.army_of[i], army) && self.spotted(army, i)) {
            force[self.army_of[i] as usize] += 1;
            tanks += (self.kind[i].class() != Class::Soldier) as i32;
            air |= self.flying(i);
        }
        let n = army as usize;
        let mut mix = [0; Kind::COUNT];
        for i in self.fighters().filter(|&i| self.foes(self.army_of[i], army) && self.spotted(army, i)) {
            mix[self.kind[i] as usize] += self.kind[i].cost();
        }
        for (old, new) in self.base.mix[n].iter_mut().zip(mix) {
            *old = new.max(*old * 24 / 25);
        }
        self.base.air[n] |= air;
        for (old, new) in self.base.force[n].iter_mut().zip(force) {
            *old = new.max(*old * 24 / 25);
        }
        self.base.tanks[n] = tanks.max(self.base.tanks[n] - self.tick.is_multiple_of(1200) as i32);
    }

    pub(crate) fn outgunned(&self, army: u8) -> bool {
        let own = self.fighters().filter(|&i| self.kind[i] == Kind::Bazooka && self.army_of[i] == army).count();
        self.base.tanks[army as usize] * 2 > own as i32
    }

    fn counter(&mut self, army: u8) -> Option<Kind> {
        let mix = self.base.mix[army as usize];
        let all: i32 = mix.iter().sum();
        if all < 100 {
            return None;
        }
        let mut pick = self.chance(all as u64) as i32;
        let seen = mix.iter().position(|v| {
            pick -= v;
            pick < 0
        })?;
        Some(Kind::ALL[seen].bane())
    }

    fn walled(&self, army: u8) -> bool {
        let towers = self.base.board.sites.iter().filter(|s| s.covered() && self.foes(s.army, army) && self.base.board.knows(army, s)).count();
        towers > self.fighters().filter(|&i| self.army_of[i] == army && self.kind[i] == Kind::Mortar).count()
    }

    pub(crate) fn fighters(&self) -> impl Iterator<Item = usize> {
        (0..self.position.len()).filter(|&i| self.alive[i] && self.post[i] == ALONE && self.kind[i].armed())
    }

    fn rival(&mut self, army: u8, level: &Level, home: [i32; 2], sites: &[Site]) -> Option<u8> {
        let foes: Vec<u8> = (0..ARMIES as u8).filter(|&a| self.foes(a, army) && sites.iter().any(|s| s.army == a && s.alive()) && !(level.gentle.is_some() && self.spares(a))).collect();
        if foes.len() < 2 {
            return foes.first().copied();
        }
        let force = self.base.force[army as usize];
        foes.into_iter().min_by_key(|&a| {
            let gap = |p: [i32; 2]| length((p[0] - home[0]) as i64, (p[1] - home[1]) as i64);
            let near = sites.iter().filter(|s| s.army == a && self.base.board.knows(army, s)).map(|s| gap(s.at)).min();
            near.unwrap_or_else(|| gap(self.corner(a))) / ONE as i64 + force[a as usize] as i64 + self.chance(60) as i64
        })
    }

    pub(crate) fn manage(&mut self) {
        if self.base.board.over.is_some() {
            return;
        }
        self.refresh();
        if self.tick.is_multiple_of(10) {
            for army in 0..ARMIES as u8 {
                self.dispatch(army);
            }
        }
        self.haul();
        self.produce();
        for army in 0..ARMIES as u8 {
            let tops = self.base.board.sites.iter().filter(|s| s.army == army && s.ready() && s.make == Make::Quarters).map(|s| s.level);
            self.base.board.tier[army as usize] = tops.max().unwrap_or(1);
        }
        self.tend();
        self.mend();
        self.sail();
        self.guard_sky();
        self.take_pity();
        let first = self.chance(ARMIES as u64);
        for army in (0..ARMIES).map(|k| ((first + k) % ARMIES) as u8) {
            if let Some(level) = self.base.ai[army as usize].level()
                && self.tick.is_multiple_of(level.pause)
            {
                self.think(army, &level);
            }
        }
        let board = &mut self.base.board;
        for army in 0..ARMIES as u8 {
            board.out[army as usize] |= !board.sites.iter().any(|s| s.alive() && !board.foes(s.army, army));
        }
        let mut left = board.sites.iter().filter(|s| s.alive()).map(|s| board.team[s.army as usize]);
        let first = left.next().unwrap_or(0);
        if left.all(|t| t == first) {
            (board.over, board.fog) = (Some(first), false);
        }
    }

    pub(crate) fn tally(&self, add: &mut impl FnMut(i32)) {
        for (v, _) in self.base.board.plastic.iter().zip(&self.base.ai).filter(|a| *a.1 != Skill::Empty) {
            add(*v);
        }
        for s in &self.base.board.sites {
            add(s.health);
            add(s.built);
            add(s.paid);
            add(s.extra + s.level as i32 * 1000 + s.turn as i32 * 100_000);
            add(s.melted * 2 + s.doomed as i32);
            add(s.queue as i32 * 1000 + s.progress);
            add(s.known as i32 + s.reload as i32 * 256);
            s.crew.iter().for_each(|u| add(*u as i32));
            add(s.guard.map_or(-1, |u| u as i32) * 256 + s.climb as i32 * 2 + s.leaving as i32);
        }
        for p in &self.base.board.piles {
            add(p.amount);
        }
        for t in &self.base.trucks {
            add(t.load + t.duty as i32 * 1000);
        }
        for p in &self.base.board.planes {
            add(p.at[0] + p.health);
        }
        for r in &self.base.board.radios {
            add(r.wait as i32);
        }
        for g in &self.base.board.guns {
            add(g.to[0]);
            add(g.to[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn begin() -> World {
        let start = Start { ai: [Skill::Person, Skill::Person, Skill::Empty, Skill::Empty], trucks: 2, soldiers: 0, fog: false, ..Start::default() };
        let mut world = World::with_bases(&[], &[], [-140 * ONE, 0], 3, start);
        world.fight = false;
        world.gift(90000);
        world.step(&[]);
        world
    }

    fn plot(world: &mut World, make: Make, turn: u8, at: [i32; 2]) -> usize {
        let n = world.base.board.sites.len();
        world.base.board.tier[0] = 3;
        world.command(&Order { army: 0, units: vec![0, 1], act: Act::Build { make: make as u8, turn, x: at[0], z: at[1] } });
        assert_eq!(world.base.board.sites.len(), n + 1);
        let done = (0..4000).any(|_| {
            world.step(&[]);
            world.base.board.sites[n].ready()
        });
        assert!(done, "never finished");
        n
    }

    fn walled(world: &mut World, at: [i32; 2], own: [i32; 2], first: usize) {
        for (k, make) in [Make::Tower, Make::Barracks, Make::Tower].into_iter().enumerate() {
            let way = [[1, 0], [0, 1], [-1, 0], [0, -1]][(first + k) % 4];
            plot(world, make, 0, [0, 1].map(|j| at[j] + way[j] * (own[j] + make.half(0)[j] + ONE / 2)));
        }
    }

    #[test]
    fn trucks_go_round_what_is_built_beside_the_depot() {
        for first in 0..4 {
            let mut world = begin();
            let at = [-96 * ONE, 0];
            let depot = plot(&mut world, Make::Depot, 0, at);
            walled(&mut world, at, Make::Depot.half(0), first);
            for way in [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]] {
                let i = world.base.trucks[0].unit as usize;
                let from = world.open_spot([0, 1].map(|j| at[j] + way[j] * if way[0] < 0 { 17 } else { 22 } * ONE), 0);
                (world.position[i], world.previous[i]) = (from, from);
                let t = &mut world.base.trucks[0];
                (t.load, t.job, t.since, t.pile, t.work, t.chore, t.duty) = (LOAD, Job::Returning, 1000, None, None, None, Duty::Collect);
                let done = (0..600).any(|_| {
                    world.step(&[]);
                    world.base.trucks[0].load == 0
                });
                let off = [0, 1].map(|j| (world.position[i][j] - at[j]) / ONE);
                assert!(done, "walls from {first}, coming from {way:?}: stuck {off:?} cm from the depot");
                assert!(way[0] < 0 || world.base.trucks[0].store == Some(depot));
            }
        }
    }

    #[test]
    fn a_tower_and_a_bunker_shoot_at_what_they_are_told_to() {
        for make in [Make::Tower, Make::Bunker] {
            let mut world = begin();
            let at = [-96 * ONE, 0];
            let n = plot(&mut world, make, 0, at);
            let u = world.spawn(0, Kind::Soldier, [at[0] + 9 * ONE, 0]).unwrap();
            world.step(&[Order { army: 0, units: vec![u as u16], act: Act::Enter { site: n as u16 } }]);
            for _ in 0..300 {
                world.step(&[]);
            }
            assert!(world.base.board.sites[n].manned());
            let near = world.spawn(1, Kind::Truck, [at[0] + 14 * ONE, 0]).unwrap();
            let far = world.spawn(1, Kind::Truck, [at[0], 26 * ONE]).unwrap();
            for v in [near, far] {
                world.health[v] = 20000;
            }
            world.fight = true;
            for target in [far, near, far] {
                world.step(&[Order { army: 0, units: vec![], act: Act::Aim { site: n as u16, target: target as u16 } }]);
                for v in [near, far] {
                    world.position[v] = if v == near { [at[0] + 14 * ONE, 0] } else { [at[0], 26 * ONE] };
                }
                for _ in 0..20 {
                    world.step(&[]);
                }
                assert_eq!(world.target[u], target as u16, "{make:?}");
                let p = world.position[target];
                let look = unit((p[0] - at[0]) as i64, (p[1] - at[1]) as i64);
                assert!(look[0] * world.facing[u][0] + look[1] * world.facing[u][1] > ONE * ONE * 9 / 10, "{make:?} looks the wrong way");
            }
            world.step(&[Order { army: 0, units: vec![], act: Act::Rally { site: n as u16, x: 0, z: 0 } }]);
            assert!(world.base.board.sites[n].rally.is_none());
        }
    }

    #[test]
    fn a_medic_goes_to_the_soldier_pointed_at() {
        let mut world = begin();
        let [medic, near, far, well] = [(Kind::Medic, -100), (Kind::Soldier, -96), (Kind::Soldier, -40), (Kind::Soldier, -110)].map(|(kind, x)| world.spawn(0, kind, [x * ONE, 20 * ONE]).unwrap());
        world.health[near] = 40;
        world.health[far] = 40;
        world.step(&[Order { army: 0, units: vec![medic as u16], act: Act::Aid { unit: far as u16 } }]);
        let cured = (0..1200).any(|_| {
            world.step(&[]);
            world.health[far] == world.kind[far].health()
        });
        assert!(cured && world.health[near] == 40 && world.health[well] == 100);
    }

    #[test]
    fn soldiers_walk_round_to_the_ladder_or_the_door() {
        let mut stuck = Vec::new();
        for (make, turn, beside) in [Make::Tower, Make::Bunker].into_iter().flat_map(|m| (0..4).flat_map(move |t| [(m, t, false), (m, t, true)])) {
            let mut world = begin();
            let at = [-96 * ONE, 0];
            let n = plot(&mut world, make, turn, at);
            if beside {
                walled(&mut world, at, make.half(turn), turn as usize);
            }
            for way in [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]] {
                for out in [7, 12, 24] {
                    let from = world.open_spot([0, 1].map(|j| at[j] + way[j] * out * ONE), 0);
                    let i = world.spawn(0, Kind::Soldier, from).unwrap();
                    world.step(&[Order { army: 0, units: vec![i as u16], act: Act::Enter { site: n as u16 } }]);
                    let done = (0..600).any(|_| {
                        world.step(&[]);
                        world.inside(i).is_some()
                    });
                    let off = [0, 1].map(|j| (world.position[i][j] - at[j]) / ONE);
                    if !done {
                        let trucks: Vec<_> = [0, 1].iter().map(|&t| [0, 1].map(|j| (world.position[world.base.trucks[t].unit as usize][j] - at[j]) / ONE)).collect();
                        stuck.push(format!("{make:?}, turn {turn}, walls {beside}, {out} cm out {way:?}: stuck at {off:?}, trucks {trucks:?}, aim {:?}", [0, 1].map(|j| (world.aim[i][j] - at[j]) / ONE)));
                    }
                    world.lost(i);
                    world.bury(i);
                    world.alive[i] = false;
                }
            }
        }
        assert!(stuck.is_empty(), "{} stuck\n{}", stuck.len(), stuck.join("\n"));
    }
}
