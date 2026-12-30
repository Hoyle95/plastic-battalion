use crate::battle::Battle;
use crate::bricks::{Bricks, Strays};
use crate::colors::{USUAL, blend, tints};
use crate::hoses::{Hoses, toward};
use crate::scene::{ANNEX, ANNEX_TOP, BARRACKS_TOP, crown, BLOB, BOMB, BUILDING, FIRST_FIGURE, FIRST_PART, FLAG, GRENADE, Instance, MESHES, PARTS as PIECES, POOL, PUFF, ROCKET, SHARD, TOWERS, TRACK, TURRET, VAT, CAR, CAR_GUN, CHUTE, COPTER, FLAK_GUN, FOOT, KEY, PLANE, PROP, MEDIC, MEDIC_PARTS, RADIO_PARTS, TOP_TALL, ROTOR, TAIL_ROTOR, WINDUP, brim, house, mount, part, tall};
use crate::crane::Crane;
use crate::sound::Noise;
use kit::math::{Quat, Vec3, vec3};
use sim::{CRUISE, HIGH, ARMIES, BEHIND, DECK, Event, HALF_X, HALF_Z, Kind, MOUNTED, Make, ONE, Obstacle, Pile, SITE};

pub const MAX_PIECES: usize = 12288;
pub const FIXTURES: usize = 8192;
pub const MAX_SPARKS: usize = 4096;
const PARTS: usize = 3;
const GRAVITY: f32 = 620.0;
const STEP: f32 = 1.0 / 120.0;
const SPEED: f32 = 260.0;
const FLASH: f32 = 0.07;
const TOUCH: f32 = 1.5;
const MELT: f32 = 1.7;
const RUN: f32 = 1.3;
const SPILLS: usize = 500;
const MAX_PUFFS: usize = 700;
const BUSY: usize = 1400;
const SMOKE: [f32; 4] = [0.0, 0.0, 7.0, 16.0];
const HAND: Vec3 = vec3(-0.5, 4.72, 0.72);
const BARREL: Vec3 = vec3(-0.48, 4.1, 2.1);
const TUBE: Vec3 = vec3(0.0, 2.55, 1.68);
const MOUNTED_TUBE: Vec3 = vec3(0.0, 3.9, 1.0 + BEHIND as f32 / ONE as f32);
const MOUNTED_GUN: Vec3 = vec3(0.0, 3.12, 2.5 + BEHIND as f32 / ONE as f32);
const UP_THERE: f32 = DECK as f32 / ONE as f32;
const RING: Vec3 = vec3(0.0, 2.1, -0.2);
const CAR_RING: Vec3 = vec3(0.0, 2.48, -0.2);
const CAR_MUZZLE: Vec3 = vec3(0.23, 0.5, 2.8);
const NOSE_GUN: Vec3 = vec3(0.0, 0.6, 3.8);
const PISTOL: Vec3 = vec3(-0.3, 3.8, 1.9);
const SLIT: Vec3 = vec3(0.0, 2.72, 1.6);
const HUB: Vec3 = vec3(0.0, 3.6, -0.2);
const TAIL: Vec3 = vec3(0.2, 3.05, -3.85);
const ANKLE: Vec3 = vec3(1.0, 1.72, 0.0);
const KEYHOLE: Vec3 = vec3(0.0, 3.7, -2.15);
const FLAK_RING: Vec3 = vec3(0.0, 2.6, 0.0);
const FLAK_MUZZLE: Vec3 = vec3(0.4, 0.32, 4.31);
const ENGINE: Vec3 = vec3(5.6, 2.1, 6.85);
const CANNON: Vec3 = vec3(0.0, 2.72, 5.0);
const MUZZLES: [Vec3; 4] = [vec3(-0.1, 4.02, 2.53), vec3(-0.16, 3.19, 2.3), vec3(-0.12, 3.07, 2.5), vec3(-0.05, 2.9, 3.11)];

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Spark {
    a: Vec3,
    width: f32,
    b: Vec3,
    strength: f32,
    color: Vec3,
    spare: f32,
}

struct Shape {
    center: Vec3,
    points: Vec<Vec3>,
    turn: f32,
}

struct Body {
    speed: Vec3,
    spin: Vec3,
    place: Vec3,
    slot: usize,
    shape: usize,
    still: f32,
    age: f32,
    size: f32,
}

struct Melt {
    slot: usize,
    from: Vec3,
    heart: Vec3,
    depth: f32,
    size: f32,
    age: f32,
}

#[derive(Default)]
struct Pool {
    at: [i32; 2],
    size: f32,
    wait: f32,
}

struct Drawn {
    slot: usize,
    from: Vec3,
    size: f32,
    age: f32,
    unit: u16,
}

struct Shot {
    army: usize,
    from: Vec3,
    to: Vec3,
    age: f32,
    hit: bool,
}

struct Flier {
    from: Vec3,
    to: Vec3,
    rise: f32,
    life: f32,
    age: f32,
    kind: Kind,
    army: usize,
    smoke: f32,
}

struct Puff {
    at: Vec3,
    speed: Vec3,
    size: f32,
    age: f32,
    life: f32,
    heat: f32,
    weight: f32,
    tint: Vec3,
}

struct Barrel {
    unit: u16,
    army: usize,
    at: Vec3,
    way: Vec3,
    age: f32,
    out: f32,
    kick: f32,
}

const LEVEL: f32 = 2.2;

fn slit(site: &sim::Site, slot: usize, aim: Vec3) -> (Vec3, Vec3) {
    let [x, z] = site.at.map(|v| v as f32 / ONE as f32);
    let front = site.way().map(|v| v as f32);
    let (ahead, across) = (vec3(front[0], 0.0, front[1]), vec3(-front[1], 0.0, front[0]));
    let middle = vec3(x, 2.72, z);
    let gap = aim - middle;
    let (a, b) = (gap.dot(ahead), gap.dot(across));
    let row = slot as f32 - 2.5;
    let (face, hole) = if a.abs() / 4.25 > b.abs() / 3.75 {
        let side = if a > 0.0 { (2.2 + ((slot / 2) as f32 - 1.0) * 0.42) * if slot % 2 == 0 { 1.0 } else { -1.0 } } else { row * 0.56 };
        (ahead * a.signum(), middle + ahead * (4.25 * a.signum()) + across * side)
    } else {
        (across * b.signum(), middle + across * (3.75 * b.signum()) + ahead * (row * 0.62))
    };
    let flat = vec3(aim.x - hole.x, 0.0, aim.z - hole.z).normalize();
    let along = flat - face * flat.dot(face);
    let lean = along * (0.55 / along.length().max(0.55));
    (hole, (face * flat.dot(face).max(0.6) + lean).normalize())
}

struct Flash {
    at: Vec3,
    way: Vec3,
    size: f32,
    age: f32,
}

pub struct Effects {
    shapes: Vec<Shape>,
    bodies: Vec<Body>,
    shots: Vec<Shot>,
    flashes: Vec<Flash>,
    barrels: Vec<Barrel>,
    fliers: Vec<Flier>,
    puffs: Vec<Puff>,
    pub noises: Vec<(Noise, Vec3, f32)>,
    scenery: Vec<Obstacle>,
    obstacles: Vec<Obstacle>,
    tints: [Vec3; ARMIES],
    pub fixtures: Vec<Instance>,
    hoses: Hoses,
    bricks: Bricks,
    strays: Strays,
    crane: Crane,
    called: Vec<(u8, u16, [i32; 2])>,
    healing: f32,
    drawn: Vec<Drawn>,
    melts: Vec<Melt>,
    pools: Vec<Pool>,
    spills: Vec<Pile>,
    spilt: usize,
    pace: f32,
    trails: Vec<(u16, Vec<Vec3>)>,
    trails_key: Vec<(u16, [i32; 2])>,
    march: f32,
    mounts: Vec<[f32; 2]>,
    flak: Vec<[f32; 2]>,
    whirl: f32,
    brims: [f32; sim::ARMIES],
    stir: f32,
    pub chosen: Vec<[f32; 4]>,
    pub pieces: Vec<Instance>,
    pub sparks: Vec<Spark>,
    pub version: u64,
    next: usize,
    clock: f32,
    random: u32,
}

fn shape(data: &[u8]) -> Shape {
    let mesh = kit::mesh::read(data);
    let lod = mesh.lods.last().unwrap();
    let all: Vec<Vec3> = lod.vertices.chunks_exact(kit::mesh::VERTEX_SIZE).map(|v| {
        let axis = |i: usize| i16::from_le_bytes([v[i * 2], v[i * 2 + 1]]) as f32 / 32767.0 * mesh.extent;
        vec3(axis(0), axis(1), axis(2))
    }).collect();
    let middle = all.iter().fold(Vec3::ZERO, |s, p| s + *p) * (1.0 / all.len() as f32);
    let mut points: Vec<Vec3> = Vec::new();
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if (x, y, z) != (0, 0, 0) {
                    let way = vec3(x as f32, y as f32, z as f32);
                    let far = all.iter().max_by(|a, b| a.dot(way).total_cmp(&b.dot(way))).unwrap();
                    let point = *far - middle;
                    if points.iter().all(|p| (*p - point).length() > 0.12) {
                        points.push(point);
                    }
                }
            }
        }
    }
    let turn = all.iter().map(|p| (*p - middle).dot(*p - middle)).sum::<f32>() / all.len() as f32 * 0.7;
    Shape { center: mesh.center + middle, points, turn }
}

fn way_out(o: &Obstacle, p: Vec3, margin: f32) -> Option<(Vec3, f32)> {
    let real = |v: i32| v as f32 / ONE as f32;
    match *o {
        Obstacle::Circle { x, z, radius } => {
            let to = vec3(p.x - real(x), 0.0, p.z - real(z));
            let gap = to.length() - real(radius) - margin;
            (gap < 0.0).then(|| (to.normalize(), -gap))
        }
        Obstacle::Rect { x, z, half_x, half_z, cos, sin } => {
            if half_z < ONE {
                return None;
            }
            let (dx, dz, c, s) = (p.x - real(x), p.z - real(z), real(cos), real(sin));
            let (u, v) = (dx * c - dz * s, dx * s + dz * c);
            let (gu, gv) = (real(half_x) + margin - u.abs(), real(half_z) + margin - v.abs());
            if gu <= 0.0 || gv <= 0.0 {
                return None;
            }
            Some(if gu < gv { (vec3(c, 0.0, -s) * u.signum(), gu) } else { (vec3(s, 0.0, c) * v.signum(), gv) })
        }
    }
}

impl Flier {
    fn at(&self, part: f32) -> Vec3 {
        self.from.lerp(self.to, part) + vec3(0.0, self.rise * 4.0 * part * (1.0 - part), 0.0)
    }
}

impl Spark {
    pub fn new(a: Vec3, b: Vec3, width: f32, strength: f32, color: Vec3) -> Spark {
        Spark { a, width, b, strength, color, spare: 0.0 }
    }
}

impl Effects {
    pub fn new(obstacles: &[Obstacle]) -> Effects {
        Effects {
            shapes: MESHES[FIRST_FIGURE + FIRST_PART..FIRST_FIGURE + FIRST_PART + PIECES].iter().chain([&MESHES[FIRST_FIGURE + SHARD]]).chain(&MESHES[FIRST_FIGURE + RADIO_PARTS as usize..FIRST_FIGURE + RADIO_PARTS as usize + PARTS]).chain(&MESHES[FIRST_FIGURE + MEDIC_PARTS as usize..FIRST_FIGURE + MEDIC_PARTS as usize + PARTS]).map(|m| shape(m)).collect(),
            bodies: Vec::new(),
            shots: Vec::new(),
            flashes: Vec::new(),
            barrels: Vec::new(),
            fliers: Vec::new(),
            puffs: Vec::new(),
            noises: Vec::new(),
            scenery: obstacles.to_vec(),
            obstacles: obstacles.to_vec(),
            tints: tints(USUAL),
            fixtures: Vec::with_capacity(FIXTURES),
            hoses: Hoses::default(),
            bricks: Bricks::default(),
            strays: Strays::default(),
            crane: Crane::new(),
            called: Vec::new(),
            healing: 0.0,
            drawn: Vec::new(),
            melts: Vec::new(),
            pools: Vec::new(),
            spills: Vec::new(),
            spilt: 0,
            pace: 0.0,
            trails: Vec::new(),
            trails_key: Vec::new(),
            march: 0.0,
            mounts: Vec::new(),
            flak: Vec::new(),
            whirl: 0.0,
            brims: [3.0; sim::ARMIES],
            stir: 0.0,
            chosen: Vec::new(),
            pieces: Vec::new(),
            sparks: Vec::with_capacity(MAX_SPARKS),
            version: 1,
            next: 0,
            clock: 0.0,
            random: 0x9E37_79B9,
        }
    }

    pub fn clear(&mut self, obstacles: &[Obstacle]) {
        self.crane.clear();
        self.called.clear();
        self.scenery = obstacles.to_vec();
        self.obstacles = obstacles.to_vec();
        self.strays.forget();
        self.fixtures.clear();
        self.hoses.clear();
        self.drawn.clear();
        self.melts.clear();
        self.pools.clear();
        self.spills.clear();
        self.trails.clear();
        self.trails_key.clear();
        self.mounts.clear();
        self.flak.clear();
        self.brims = [3.0; sim::ARMIES];
        self.bodies.clear();
        self.shots.clear();
        self.flashes.clear();
        self.barrels.clear();
        self.fliers.clear();
        self.puffs.clear();
        self.noises.clear();
        self.pieces.clear();
        self.next = 0;
        self.version += 1;
    }

    pub fn stand(&mut self, battle: &Battle, picked: &[u16], ghost: Option<(sim::Make, u8, [f32; 2], bool)>, flash: Option<(u16, bool, f32)>) {
        self.fixtures.clear();
        self.chosen.clear();
        self.scopes(battle, picked, ghost);
        self.signal(battle, flash);
        let lit = flash.filter(|f| !f.1 && f.0 & SITE != 0 && f.2 < 0.6).map(|f| f.0 & !SITE);
        let dt = std::mem::take(&mut self.pace);
        self.turrets(battle);
        self.gear(battle, dt);
        self.poke(battle, dt);
        self.obstacles.clear();
        self.obstacles.extend_from_slice(&self.scenery);
        if !battle.based {
            self.puddles(battle, dt);
            self.fly();
            self.heaps(&battle.board);
            self.fixtures.truncate(FIXTURES);
            return;
        }
        let real = |v: i32| v as f32 / ONE as f32;
        self.stir = (self.stir + dt) % (std::f32::consts::TAU * 20.0);
        let board = &battle.board;
        for (now, stock) in self.brims.iter_mut().zip(&board.plastic) {
            *now += (brim(*stock as f32) - *now) * (1.0 - (-dt * 0.8).exp());
        }
        for (n, s) in board.sites.iter().enumerate().filter(|(_, s)| s.alive()) {
            let plan = s.make.plan();
            self.obstacles.push(Obstacle::Rect { x: s.at[0], z: s.at[1], half_x: s.half()[0], half_z: s.half()[1], cos: ONE, sin: 0 });
            let left = 1.0 - s.melted as f32 / s.most() as f32;
            let sunk = |tall: f32| ((tall * left.max(0.0) + 0.1) * 100.0) as u32;
            let high = tall(s.make, s.level);
            let height = if s.melted > 0 { sunk(high) } else if s.built < plan.ticks { ((high * s.built as f32 / plan.ticks as f32 + 0.45) * 100.0) as u32 } else { 0 };
            let next = if s.make == Make::Tower { tall(s.make, s.level + 1) } else if s.make == Make::Quarters && s.level > 1 { TOP_TALL } else { crown(s.make) };
            let taller = if s.melted > 0 { sunk(next) } else if s.rising { ((next * s.extra as f32 / s.price() as f32 + 0.45) * 100.0) as u32 } else { 0 };
            if picked.contains(&(n as u16)) {
                self.chosen.push([real(s.at[0]), real(s.at[1]), real(s.half()[0]).hypot(real(s.half()[1])) + 0.9, 0.0]);
            }
            let part = (s.health + s.melted) as f32 / s.most() as f32;
            let stage = if !s.ready() || part >= 0.75 { 0 } else if part >= 0.5 { 1 } else if part >= 0.25 { 2 } else { 3 };
            let half = s.half().map(real);
            let whole = if s.make != Make::Tower && s.level > 1 { crown(s.make) } else { high };
            let broken = |cut: u32| if stage > 0 && cut == 0 { ((whole + 0.5) * 100.0) as u32 } else { cut };
            let (height, taller) = (broken(height), if s.level > 1 { broken(taller) } else { taller });
            let mark = if lit == Some(n as u16) || picked.contains(&(n as u16)) && flash.is_none_or(|f| f.0 != n as u16 | SITE) { 2 } else { 0 } | stage << 2 | if s.make == Make::Tower { 15 } else { (((half[0] + half[1]) * 0.5) as u32).min(14) } << 4;
            if self.chance().abs() < SMOKE[stage as usize] * dt {
                let side = [self.chance(), self.chance()].map(|v| if v < 0.0 { -0.5 } else { 0.5 });
                let at = vec3(real(s.at[0]) + side[0] * half[0], if s.make == Make::Tower { UP_THERE + 1.2 } else { high * (0.95 - 0.2 * stage as f32) }, real(s.at[1]) + side[1] * half[1]);
                let (drift, wide, life) = (self.scatter(1.6), 1.1 + 0.4 * self.chance(), 1.7 + 0.5 * self.chance());
                self.puff(at, vec3(3.0, 9.0, 1.0) + drift, wide, life, if stage == 3 { 1.0 } else { 0.0 }, vec3(0.05, 0.05, 0.05));
            }
            self.fixtures.push(Instance {
                position: vec3(real(s.at[0]), 0.0, real(s.at[1])),
                scale: 1.0,
                rotation: Quat::axis_angle(Vec3::UP, (s.spot as f32 + s.turn as f32 * 0.5) * std::f32::consts::PI),
                tint: battle.tints[s.army as usize],
                kind: if s.make == Make::Tower { TOWERS[s.level as usize - 1] } else { house(s.make) } | mark << 8 | height << 16,
            });
            if s.make == Make::Depot && s.ready() {
                let (army, clock) = (s.army as usize, self.stir);
                let level = self.brims[army].min(high * left - 1.2);
                let swell = 0.05 * (clock * 1.3 + n as f32).sin();
                self.fixtures.push(Instance {
                    position: vec3(real(s.at[0]), level.max(0.3) + swell, real(s.at[1])),
                    scale: 1.0,
                    rotation: Quat::axis_angle(Vec3::UP, clock * 0.5),
                    tint: battle.tints[army] * 3.6 + vec3(0.05, 0.06, 0.02),
                    kind: VAT,
                });
            }
            if s.make == Make::Tower {
                let house = *self.fixtures.last().unwrap();
                if s.rising {
                    self.fixtures.push(Instance { kind: TOWERS[s.level as usize] | mark << 8 | taller << 16, ..house });
                }
                self.mounts.resize(board.sites.len().max(self.mounts.len()), [0.0; 2]);
                if s.mounted() && s.melted == 0 {
                    let man = s.guard.filter(|_| s.manned()).map(|u| &battle.units[u as usize]);
                    let look = man.map_or(s.way().map(|v| v as f32), |u| {
                        let t = battle.blend();
                        let way = [0, 1].map(|k| u.facing_from[k] as f32 + (u.facing_to[k] - u.facing_from[k]) as f32 * t);
                        let l = way[0].hypot(way[1]).max(1.0);
                        way.map(|v| v / l)
                    });
                    let share = if man.is_some() { 1.0 } else { 1.0 - (-dt * 5.0).exp() };
                    let was = self.mounts[n];
                    let now = [0, 1].map(|k| was[k] + (look[k] - was[k]) * share);
                    self.mounts[n] = now;
                    let kick = man.map_or(0.0, |u| ((u.figure >> 4) as f32 / 7.0).powi(2));
                    let rotation = Quat::axis_angle(Vec3::UP, now[0].atan2(now[1]));
                    self.fixtures.push(Instance { position: house.position + vec3(0.0, UP_THERE, 0.0) + rotation.rotate(vec3(0.0, 0.0, -0.09 * kick)), rotation, kind: mount(s.who) | (mark & 3) << 8, ..house });
                }
            } else if matches!(s.make, Make::Quarters | Make::Barracks) && (s.rising || s.level > 1) {
                let house = *self.fixtures.last().unwrap();
                let full = broken(if s.melted > 0 { sunk(crown(s.make)) } else { 0 });
                let tops: &[u32] = if s.make == Make::Barracks { &[BARRACKS_TOP] } else { &[BUILDING + ANNEX, ANNEX_TOP] };
                for (n, kind) in tops.iter().enumerate().take(s.level as usize + s.rising as usize - 1) {
                    let cut = if n + 1 < s.level as usize { full } else { taller };
                    self.fixtures.push(Instance { kind: kind | mark << 8 | cut << 16, ..house });
                }
            } else if s.make == Make::Flak && s.ready() && s.melted == 0 {
                let house = *self.fixtures.last().unwrap();
                self.flak.resize(board.sites.len().max(self.flak.len()), [0.0, 0.0]);
                let goal = s.aim.map(|v| v as f32 / ONE as f32);
                let ease = 1.0 - (-dt * 10.0).exp();
                let was = self.flak[n];
                let look = [0, 1].map(|k| was[k] + (goal[k] - was[k]) * ease);
                self.flak[n] = look;
                let rotation = Quat::axis_angle(Vec3::UP, look[0].atan2(look[1])) * Quat::axis_angle(vec3(1.0, 0.0, 0.0), -0.6);
                self.fixtures.push(Instance { position: house.position + FLAK_RING, rotation, kind: FLAK_GUN | (mark & 3) << 8, ..house });
            }
        }
        for s in board.sites.iter().filter(|s| s.alive() && s.melted > 0) {
            let gone = s.melted as f32 / s.most() as f32;
            let half = s.half().map(real);
            self.fixtures.push(Instance {
                position: vec3(real(s.at[0]), 0.0, real(s.at[1])),
                scale: half[0].hypot(half[1]) * (0.8 + 0.35 * gone),
                rotation: Quat::axis_angle(Vec3::UP, s.at[0] as f32),
                tint: battle.tints[s.army as usize] * 1.25,
                kind: POOL,
            });
        }
        self.heaps(board);
        let walkers = battle.units.iter().enumerate().filter(|(_, u)| u.figure != sim::FALLEN);
        self.strays.update(&self.obstacles, walkers.map(|(i, u)| (battle.place(i), if matches!(u.figure & 15, 7..=10) { 3.4 } else { 0.9 })));
        self.strays.draw(&mut self.fixtures);
        self.point(battle);
        for (_, trail) in self.trails.iter().filter(|t| picked.contains(&t.0)) {
            let end = *trail.last().unwrap();
            self.fixtures.push(Instance {
                position: end,
                scale: 1.0,
                rotation: Quat::axis_angle(Vec3::UP, 0.35),
                tint: battle.tints[battle.side as usize],
                kind: FLAG | 2 << 8,
            });
            for (i, pair) in trail.windows(2).enumerate() {
                let along = (i as f32 - self.march * 7.0).rem_euclid(3.0);
                let fade = (1.0 - (along - 1.0).abs()).max(0.0);
                if fade > 0.0 && self.sparks.len() < MAX_SPARKS {
                    let color = vec3(1.1, 2.1, 0.5);
                    self.sparks.push(Spark { a: pair[0], width: 0.3, b: pair[1], strength: fade, color, spare: 0.0 });
                }
            }
        }
        if let Some((make, turn, at, good)) = ghost {
            self.fixtures.push(Instance {
                position: vec3(at[0], 0.0, at[1]),
                scale: 1.0,
                rotation: Quat::axis_angle(Vec3::UP, (battle.board.spot[battle.side as usize] as f32 + turn as f32 * 0.5) * std::f32::consts::PI),
                tint: if good { vec3(0.12, 0.7, 0.1) } else { vec3(0.9, 0.06, 0.03) },
                kind: house(make) | 3 << 8,
            });
        }
        self.puddles(battle, dt);
        self.hoses.draw(battle, battle.tints, dt, &self.bricks, &mut self.fixtures);
        self.fly();
        self.fixtures.truncate(FIXTURES);
    }

    fn turrets(&mut self, battle: &Battle) {
        let t = battle.blend();
        for g in &battle.board.guns {
            let i = g.unit as usize;
            let Some(u) = battle.units.get(i).filter(|u| u.figure != sim::FALLEN) else { continue };
            let [x, z] = battle.place(i);
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let hull = [0, 1].map(|k| mix(u.facing_from[k] as f32, u.facing_to[k] as f32));
            let gun = [0, 1].map(|k| mix(g.from[k] as f32, g.to[k] as f32));
            let kick = ((u.figure >> 4) as f32 - t).max(0.0) / 7.0;
            let hull = Quat::axis_angle(Vec3::UP, hull[0].atan2(hull[1]));
            let turn = Quat::axis_angle(Vec3::UP, gun[0].atan2(gun[1]));
            let mark = if battle.chosen(g.unit) { 2 } else { 0 };
            let rattle = if u.lift[0] & MOUNTED != 0 {
                let beat = (self.whirl * 15.0).floor();
                let part = |k: f32| ((beat * k).sin() * 43758.55).rem_euclid(1.0) - 0.5;
                vec3(part(12.9), part(78.2).abs(), part(37.7)) * (0.1 * (1.0 - (self.whirl * 15.0).fract()))
            } else {
                Vec3::ZERO
            };
            let (ring, shape) = if u.figure & 15 == CAR { (CAR_RING, CAR_GUN) } else { (RING, (FIRST_PART + TURRET) as u32) };
            self.fixtures.push(Instance {
                position: vec3(x, 0.0, z) + rattle + hull.rotate(ring) + turn.rotate(vec3(0.0, 0.0, -0.55 * kick * kick)),
                scale: 1.0,
                rotation: turn,
                tint: battle.tints[(u.army & 127) as usize],
                kind: shape | mark << 8,
            });
        }
    }

    fn gear(&mut self, battle: &Battle, dt: f32) {
        self.whirl = (self.whirl + dt) % 1000.0;
        let (t, whirl) = (battle.blend(), self.whirl);
        for (i, u) in battle.units.iter().enumerate().filter(|(_, u)| u.figure != sim::FALLEN) {
            let figure = u.figure & 15;
            let high = battle.lift(i);
            if !matches!(figure, COPTER | WINDUP) && (high <= 0.0 || battle.posted(i)) {
                continue;
            }
            let [x, z] = battle.place(i);
            let look = [0, 1].map(|k| u.facing_from[k] as f32 + (u.facing_to[k] - u.facing_from[k]) as f32 * t);
            let turn = Quat::axis_angle(Vec3::UP, look[0].atan2(look[1]));
            let mark = if battle.chosen(i as u16) { 2 } else { 0 };
            let tint = battle.tints[(u.army & 127) as usize];
            let base = vec3(x, high, z);
            let mut add = |at: Vec3, spin: Quat, kind: u32| self.fixtures.push(Instance { position: base + turn.rotate(at), scale: 1.0, rotation: turn * spin, tint, kind: kind | mark << 8 });
            match figure {
                COPTER => {
                    add(HUB, Quat::axis_angle(Vec3::UP, whirl * 23.0 + i as f32), ROTOR);
                    add(TAIL, Quat::axis_angle(vec3(1.0, 0.0, 0.0), whirl * 31.0), TAIL_ROTOR);
                }
                WINDUP => {
                    let pace = (u.to[0] - u.from[0]).hypot(u.to[1] - u.from[1]);
                    let step = if pace > 0.02 { (whirl * 14.0 + i as f32).sin() } else { 0.0 };
                    for side in [-1.0, 1.0] {
                        add(vec3(ANKLE.x * side, ANKLE.y, 0.0), Quat::axis_angle(vec3(1.0, 0.0, 0.0), step * side * 0.6), FOOT);
                    }
                    add(KEYHOLE, Quat::axis_angle(vec3(0.0, 0.0, 1.0), whirl * 3.0), KEY);
                }
                _ => add(Vec3::ZERO, Quat::axis_angle(vec3(0.0, 0.0, 1.0), (whirl * 2.0 + i as f32).sin() * 0.08), CHUTE),
            }
        }
        for p in &battle.board.planes {
            let [x, z] = p.at.map(|v| v as f32 / ONE as f32);
            let x = x - p.way as f32 * sim::GLIDE as f32 / ONE as f32 * (1.0 - t);
            let rotation = Quat::axis_angle(Vec3::UP, p.way as f32 * std::f32::consts::FRAC_PI_2);
            let plane = Instance { position: vec3(x, CRUISE as f32 / ONE as f32, z), scale: 1.0, rotation, tint: battle.tints[p.army as usize], kind: PLANE };
            self.fixtures.push(plane);
            for side in [-1.0, 1.0] {
                let position = plane.position + rotation.rotate(vec3(ENGINE.x * side, ENGINE.y, ENGINE.z));
                self.fixtures.push(Instance { position, rotation: rotation * Quat::axis_angle(vec3(0.0, 0.0, 1.0), whirl * 37.0), kind: PROP, ..plane });
            }
        }
        for f in battle.board.fixers.iter().filter(|f| f.busy) {
            let (Some(patient), Some(u)) = (f.patient, battle.units.get(f.unit as usize)) else { continue };
            if u.figure == sim::FALLEN || battle.units.get(patient as usize).is_none_or(|p| p.figure == sim::FALLEN) || self.chance() > dt * 60.0 - 1.0 {
                continue;
            }
            if u.figure & 15 == MEDIC {
                let [x, z] = battle.place(patient as usize);
                let at = vec3(x, 1.0 + self.chance() * 2.5, z) + self.scatter(1.0);
                if self.puffs.len() < MAX_PUFFS && self.chance() < 0.35 {
                    self.puffs.push(Puff { at, speed: vec3(0.0, 3.5, 0.0), size: 0.22, age: 0.0, life: 0.8, heat: 0.0, weight: 0.0, tint: vec3(1.0, 0.45, 0.5) });
                }
                continue;
            }
        }
        self.crane.draw(battle, dt, &mut self.fixtures, &mut self.sparks, &mut self.noises);
        let fresh: Vec<(u8, u16, [i32; 2])> = battle.board.planes.iter().map(|p| (p.army, p.by, p.goal)).collect();
        for p in fresh.iter().filter(|p| !self.called.contains(p)) {
            self.noises.push((Noise::Plane, vec3(p.2[0] as f32 / ONE as f32, 0.0, p.2[1] as f32 / ONE as f32), 1.0));
            if battle.units.get(p.1 as usize).is_some_and(|u| u.figure != sim::FALLEN) {
                let [x, z] = battle.place(p.1 as usize);
                self.noises.push((Noise::Radio, vec3(x, 3.0, z), 1.0));
            }
        }
        self.called = fresh;
        self.healing -= dt;
        if self.healing <= 0.0 {
            self.healing = 1.7;
            let medics = battle.board.fixers.iter().filter(|f| f.busy && battle.units.get(f.unit as usize).is_some_and(|u| u.figure & 15 == MEDIC));
            self.noises.extend(medics.map(|f| battle.place(f.unit as usize)).map(|[x, z]| (Noise::Heal, vec3(x, 2.0, z), 0.8)));
        }
    }

    fn fly(&mut self) {
        for f in &self.fliers {
            let part = (f.age / f.life).min(1.0);
            let at = f.at(part);
            let way = f.at(part + 0.02) - f.at(part - 0.02);
            let rotation = if f.kind != Kind::Grenadier { toward(way.normalize()) } else { Quat::axis_angle(vec3(way.z, 0.4, -way.x).normalize(), f.age * 13.0) };
            let (kind, scale) = match f.kind {
                Kind::Grenadier => (GRENADE, 0.62),
                Kind::Bazooka => (ROCKET, 0.8),
                Kind::Tank => (BOMB, 0.6),
                _ => (BOMB, 0.85),
            };
            self.fixtures.push(Instance { position: at, scale, rotation, tint: self.tints[f.army] * 1.3, kind });
        }
        for p in &self.puffs {
            let part = p.age / p.life;
            let size = if p.weight > 0.0 { p.size * (1.0 - part * part) } else { p.size * (part * 9.0).min(1.0).sqrt() * (1.0 - part * part * part) };
            let hot = (1.0 - p.age / 0.3).max(0.0).sqrt() * p.heat;
            let tint = p.tint * (1.0 - hot) + vec3(4.5, 1.1, 0.06) * hot;
            self.fixtures.push(Instance { position: p.at, scale: size, rotation: Quat::axis_angle(vec3(p.life - 0.6, 0.8, 0.2).normalize(), p.life * 40.0 + p.age), tint, kind: if p.weight > 0.0 { BLOB } else { PUFF } });
        }
    }

    fn puff(&mut self, at: Vec3, speed: Vec3, size: f32, life: f32, heat: f32, tint: Vec3) {
        if self.puffs.len() < MAX_PUFFS {
            self.puffs.push(Puff { at, speed, size, age: 0.0, life, heat, weight: 0.0, tint });
        }
    }

    fn chips(&mut self, at: Vec3, push: Vec3, force: f32, count: usize, size: f32, army: usize) {
        for _ in 0..if self.bodies.len() < BUSY { count } else { count / 6 } {
            let way = self.scatter(1.0);
            let speed = (way + vec3(0.0, 1.1, 0.0)) * (force * (0.65 + 0.35 * self.chance())) + push;
            let turn = Quat::axis_angle(self.scatter(1.0).normalize(), self.chance() * 3.0);
            let (spin, size) = (self.scatter(26.0), size * (1.0 + 0.45 * self.chance()));
            self.throw(at + way * 0.6, turn, speed, spin, PIECES, size, army);
        }
    }

    fn drops(&mut self, at: Vec3, force: f32, count: usize, tint: Vec3) {
        for _ in 0..count {
            if self.puffs.len() >= MAX_PUFFS {
                return;
            }
            let speed = (self.scatter(1.0) + vec3(0.0, 1.2, 0.0)) * force;
            let (size, life) = (0.3 + 0.14 * self.chance(), 0.9 + 0.3 * self.chance());
            self.puffs.push(Puff { at, speed, size, age: 0.0, life, heat: 0.0, weight: 0.75, tint });
        }
    }

    fn blast(&mut self, at: Vec3, army: usize, rocket: bool, size: f32) {
        let up = vec3(0.0, 1.0, 0.0);
        for i in 0..(30.0 * size) as usize {
            let way = (self.scatter(1.0) + up * 0.6).normalize();
            let (near, long) = if i < 6 { (0.0, 0.7) } else { (1.5 + 1.2 * self.chance(), 2.2 + 1.6 * self.chance()) };
            let wide = if i < 6 { 2.6 } else { 0.3 };
            self.flashes.push(Flash { at: at + way * (near * size), way: way * (long / wide), size: size * wide, age: -0.03 });
        }
        for _ in 0..(13.0 * size) as usize {
            let way = self.scatter(1.0) + up * 0.55;
            let gray = 0.5 + 0.14 * self.chance();
            let (wide, life) = (size * (1.35 + 0.6 * self.chance()), 0.75 + 0.3 * self.chance());
            self.puff(at + way * (1.3 * size), way * (13.0 * size), wide, life, 1.0, vec3(gray, gray * 0.95, gray * 0.86));
        }
        let from = at + up;
        self.chips(from, Vec3::ZERO, 105.0 * size, (if rocket { 16.0 } else { 20.0 } * size) as usize, 0.62, army);
        self.drops(from, 70.0 * size, (12.0 * size) as usize, self.tints[army] * 1.7);
        let reach = 9.0 * size;
        let mut loose = Vec::new();
        self.melts.retain(|m| {
            let near = m.age < MELT * 0.25 && (m.heart - at).length() < reach;
            if near {
                loose.push((m.slot, m.from, m.heart, m.size));
            }
            !near
        });
        for (slot, position, place, size) in loose {
            self.pieces[slot].position = position;
            let shape = crate::scene::shape(self.pieces[slot].kind);
            self.bodies.push(Body { speed: Vec3::ZERO, spin: Vec3::ZERO, place, slot, shape, still: 0.0, age: 0.0, size });
        }
        for k in 0..self.bodies.len() {
            let away = self.bodies[k].place - at;
            let far = away.length();
            if far < reach && self.bodies[k].age > 0.02 || far < reach && self.bodies[k].speed.length() < 1.0 {
                let force = (1.0 - far / reach) * 120.0 * size;
                let (wild, spin) = (self.scatter(0.3), self.scatter(20.0));
                let body = &mut self.bodies[k];
                body.speed += (vec3(away.x, 0.0, away.z).normalize() + up * 1.1 + wild) * force;
                body.spin += spin;
                (body.still, body.age) = (0.0, 0.0);
            }
        }
        self.version += 1;
    }

    fn heaps(&mut self, board: &sim::Board) {
        for (n, p) in board.piles.iter().enumerate().filter(|(_, p)| !p.scrap && p.amount > 0) {
            self.obstacles.push(Obstacle::Circle { x: p.at[0], z: p.at[1], radius: p.radius() });
            let at = p.at.map(|v| v as f32 / ONE as f32);
            self.bricks.draw(n, p.prize, vec3(at[0], 0.0, at[1]), p.amount as f32 / p.full as f32, &mut self.fixtures);
        }
    }

    fn puddles(&mut self, battle: &Battle, dt: f32) {
        let piles = if battle.based { &battle.board.piles } else { &self.spills };
        let real = |p: [i32; 2]| vec3(p[0] as f32 / ONE as f32, 0.0, p[1] as f32 / ONE as f32);
        let wide = |p: &Pile| (0.6 * (p.amount as f32).sqrt()).min(7.5);
        self.pools.resize_with(piles.len(), Pool::default);
        for (n, (pool, pile)) in self.pools.iter_mut().zip(piles).enumerate().filter(|(_, (_, p))| p.scrap) {
            if pile.amount == 0 {
                *pool = Pool { at: pile.at, size: 0.0, wait: 1.8 };
                continue;
            }
            if pool.at != pile.at {
                let melted = battle.board.sites.iter().rev().find(|s| s.at == pile.at && !s.alive() && s.melted > 0);
                let size = melted.map_or(0.0, |s| real(s.half()).length() * 1.1);
                *pool = Pool { at: pile.at, size, wait: if melted.is_some() { 0.0 } else { 1.8 } };
            }
            pool.wait -= dt;
            if pool.wait > 0.0 {
                continue;
            }
            let goal = wide(pile);
            pool.size += (goal - pool.size) * (1.0 - (-dt * 1.6).exp());
            self.fixtures.push(Instance {
                position: real(pile.at),
                scale: pool.size,
                rotation: Quat::axis_angle(Vec3::UP, n as f32 * 2.4),
                tint: blend(pile.mix, battle.tints) * 1.25,
                kind: POOL,
            });
        }
        let heaps: Vec<(Vec3, f32)> = piles.iter().filter(|p| p.scrap && p.amount > 0).map(|p| (real(p.at), wide(p))).collect();
        for m in self.melts.iter().filter(|m| m.age > 0.0) {
            let run = ((m.age - MELT) / RUN).clamp(0.0, 1.0);
            let run = run * run * (3.0 - 2.0 * run);
            let close = |h: &&(Vec3, f32)| (h.0.x - m.heart.x).abs().max((h.0.z - m.heart.z).abs()) < h.1 + TOUCH;
            let gaps = heaps.iter().filter(|_| run > 0.0).filter(close).map(|(at, wide)| ((*at - m.heart).length() - wide, *at));
            let near = gaps.filter(|g| g.0 < TOUCH).min_by(|a, b| a.0.total_cmp(&b.0));
            let goal = near.map_or(m.heart, |g| g.1);
            let grown = (m.age / MELT).min(1.0).sqrt();
            let at = m.heart.lerp(goal, run);
            self.fixtures.push(Instance {
                position: vec3(at.x, 0.0, at.z),
                scale: m.size * 1.35 * grown * (1.0 - if near.is_some() { 0.75 } else { 1.0 } * run),
                rotation: Quat::axis_angle(Vec3::UP, m.slot as f32),
                tint: self.pieces[m.slot].tint * 1.25,
                kind: POOL,
            });
        }
        self.fixtures.truncate(FIXTURES);
    }

    fn spill(&mut self, at: [f32; 2], army: usize) {
        let at = at.map(|v| (v * ONE as f32) as i32);
        let near = |p: &&mut Pile| p.amount > 0 && (p.at[0] - at[0]).abs().max((p.at[1] - at[1]).abs()) < sim::MERGE;
        let worth = sim::SCRAP;
        let mut mix = [0; ARMIES];
        mix[army] = worth;
        if let Some(p) = self.spills.iter_mut().find(near) {
            p.amount = (p.amount + worth).min(70);
            p.mix[army] += worth;
            return;
        }
        let new = Pile { at, amount: worth, full: worth, scrap: true, prize: false, mix, ripe: 0, known: 0 };
        if let Some(p) = self.spills.iter_mut().find(|p| p.amount == 0) {
            *p = new;
        } else if self.spills.len() < SPILLS {
            self.spills.push(new);
        } else {
            self.spills[self.spilt % SPILLS] = new;
            self.spilt += 1;
        }
    }

    fn point(&mut self, battle: &Battle) {
        let board = &battle.board;
        let own = |s: &sim::Site| s.alive() && s.army == battle.side && !battle.watching;
        let mut key: Vec<(u16, [i32; 2])> = Vec::new();
        for (n, s) in board.sites.iter().enumerate().filter(|(_, s)| own(s)) {
            if let Some(rally) = s.rally {
                key.push((n as u16, rally));
            }
        }
        if !key.is_empty() {
            let whole = board.piles.iter().filter(|p| !p.scrap && p.amount > 0).count();
            key.push((board.sites.iter().filter(|s| s.alive()).count() as u16, [board.sites.len() as i32, whole as i32]));
        }
        if key == self.trails_key {
            return;
        }
        self.trails.clear();
        let real = |p: &[i32; 2]| vec3(p[0] as f32 / ONE as f32, 0.12, p[1] as f32 / ONE as f32);
        for (n, _) in key.iter().take(key.len().saturating_sub(1)) {
            let trail = sim::walk(&self.scenery, board, &board.sites[*n as usize]);
            self.trails.push((*n, trail.iter().map(real).collect()));
        }
        self.trails_key = key;
    }

    fn chance(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    fn scatter(&mut self, size: f32) -> Vec3 {
        vec3(self.chance(), self.chance(), self.chance()) * size
    }

    fn signal(&mut self, battle: &Battle, flash: Option<(u16, bool, f32)>) {
        let Some((target, hostile, part)) = flash else { return };
        let real = |v: i32| v as f32 / ONE as f32;
        let (at, wide) = if target & SITE != 0 {
            let Some(s) = battle.board.sites.get((target & !SITE) as usize) else { return };
            (s.at.map(real), real(s.half()[0]).hypot(real(s.half()[1])) + 0.9)
        } else {
            if battle.units.get(target as usize).is_none_or(|u| u.figure == sim::FALLEN) {
                return;
            }
            (battle.place(target as usize), if matches!(battle.units[target as usize].figure & 15, 7..=11) { 4.6 } else { 2.2 })
        };
        let kind = if hostile { 3.0 } else { 4.0 };
        self.chosen.push([at[0], at[1], wide + 1.6 * (1.0 - part), kind + 0.95 * (1.0 - part)]);
    }

    fn poke(&mut self, battle: &Battle, dt: f32) {
        self.barrels.retain_mut(|b| {
            b.age += dt;
            b.out = (b.out + dt * if b.age > LEVEL { -3.0 } else { 6.0 }).min(1.0);
            b.kick = (b.kick - dt * 7.0).max(0.0);
            b.out > 0.0 && battle.board.sites.iter().any(|s| s.alive() && s.crew.contains(&b.unit))
        });
        for b in &self.barrels {
            let position = b.at - b.way * (2.55 + 1.3 * (1.0 - b.out) + 0.28 * b.kick * b.kick) - vec3(0.0, 3.13, 0.0);
            self.fixtures.push(Instance { position, scale: 1.0, rotation: Quat::axis_angle(Vec3::UP, b.way.x.atan2(b.way.z)), tint: self.tints[b.army], kind: mount(Kind::Sniper) });
        }
    }

    fn scopes(&mut self, battle: &Battle, picked: &[u16], ghost: Option<(sim::Make, u8, [f32; 2], bool)>) {
        let real = |v: i32| v as f32 / ONE as f32;
        let mut ring = |at: [f32; 2], reach: i32, sort: f32| {
            if reach > 0 {
                self.chosen.push([at[0], at[1], real(reach), sort + 0.8]);
            }
        };
        if let Some((make, _, at, _)) = ghost {
            let [range, sight] = make.promise();
            ring(at, range, 1.0);
            ring(at, sight, 2.0);
        }
        for s in picked.iter().filter_map(|&n| battle.board.sites.get(n as usize)).filter(|s| s.alive() && s.army == battle.side) {
            let [range, sight] = s.scope(s.guard.map(|_| s.who));
            let at = s.at.map(real);
            ring(at, s.nurses(), 1.0);
            if battle.fogged() && s.guard.is_some() && s.who == Kind::Radio {
                ring(at, s.hears(), 4.0);
            }
            ring(at, range, 1.0);
            ring(at, sight, 2.0);
        }
        let chosen = (0..battle.units.len()).filter(|&i| battle.chosen(i as u16) && battle.units[i].figure != sim::FALLEN);
        let chosen: Vec<([f32; 2], [i32; 2], Kind)> = chosen.filter_map(|i| Kind::of(battle.units[i].figure).map(|k| (battle.place(i), k.scope(), k))).collect();
        if chosen.len() > 3 {
            for n in 0..2 {
                if let Some(far) = chosen.iter().rev().max_by_key(|c| c.1[n]) {
                    ring(far.0, far.1[n], n as f32 + 1.0);
                }
            }
        } else {
            for (at, [range, sight], kind) in &chosen {
                ring(*at, *range, 1.0);
                ring(*at, *sight, 2.0);
                if *kind == Kind::Radio && battle.fogged() {
                    ring(*at, sim::LISTEN, 4.0);
                }
            }
        }
        if !battle.fogged() {
            return;
        }
        let part = ((battle.board.now.saturating_sub(battle.board.pinged)) as f32 + battle.blend()) / sim::PING as f32;
        for r in &battle.board.radios {
            let [x, z] = battle.place(r.unit as usize);
            if part < 0.5 {
                self.chosen.push([x, z, real(sim::LISTEN) * part * 2.0, 4.0 + 0.5 * (1.0 - part * 2.0)]);
            }
        }
        for b in &battle.board.blips {
            let [x, z] = b.at.map(real);
            self.chosen.push([x, z, 1.8 + part, 3.0 + (0.9 - 0.55 * part).clamp(0.0, 0.9)]);
        }
    }

    pub fn take(&mut self, event: Event, battle: &Battle) {
        self.tints = battle.tints;
        let spot = |u: u16| {
            if u & SITE != 0 {
                let site = &battle.board.sites[(u & !SITE) as usize];
                let [x, z] = site.at.map(|v| v as f32 / ONE as f32);
                return (vec3(x, 0.0, z), 0.0, 1.0);
            }
            let v = &battle.units[u as usize];
            let [x, z] = v.from;
            let (sin, cos) = (v.facing_to[0] as f32, v.facing_to[1] as f32);
            let l = sin.hypot(cos).max(1.0);
            (vec3(x, v.high()[1], z), sin / l, cos / l)
        };
        let raised = |p: [i32; 2]| {
            let over = |s: &&sim::Site| s.exposed() && (p[0] - s.at[0]).abs().max((p[1] - s.at[1]).abs()) < 3 * ONE;
            if battle.board.sites.iter().any(|s| over(&s)) { UP_THERE } else { 0.0 }
        };
        match event {
            Event::Shot { from, to, hit } => {
                let (at, mut sin, mut cos) = spot(from);
                if let Some(g) = battle.board.guns.iter().find(|g| g.unit == from) {
                    let l = (g.to[0] as f32).hypot(g.to[1] as f32).max(1.0);
                    (sin, cos) = (g.to[0] as f32 / l, g.to[1] as f32 / l);
                }
                let aim = spot(to).0;
                let unit = &battle.units[from as usize];
                let (muzzle, noise, loud, bright) = match unit.figure & 15 {
                    _ if unit.lift[1] & MOUNTED != 0 => (MOUNTED_GUN, Noise::Shot, 0.6, 1.7),
                    4 => (MUZZLES[2], Noise::Shot, 0.42, 1.25),
                    CAR => (CAR_RING + CAR_MUZZLE, Noise::CarGun, 0.5, 1.25),
                    COPTER => (NOSE_GUN, Noise::CarGun, 0.5, 1.25),
                    13 => (PISTOL, Noise::Shot, 0.5, 0.9),
                    15 => (SLIT, Noise::Shot, 0.6, 1.1),
                    5 => (MUZZLES[3], Noise::Crack, 1.0, 1.5),
                    n => (MUZZLES[(n == 1) as usize], Noise::Shot, 0.7, 1.0),
                };
                self.noises.push((noise, at, loud));
                let mut from_at = at + vec3(muzzle.x * cos + muzzle.z * sin, muzzle.y, muzzle.z * cos - muzzle.x * sin);
                if let Some((s, slot)) = battle.board.sites.iter().filter(|s| s.make == Make::Bunker).find_map(|s| Some((s, s.crew.iter().position(|u| *u == from)?))) {
                    let (hole, way) = slit(s, slot, aim);
                    self.barrels.retain(|b| b.unit != from || b.way.dot(way) > 0.5);
                    match self.barrels.iter_mut().find(|b| b.unit == from) {
                        Some(b) => (b.at, b.way, b.age, b.kick) = (hole, way, 0.0, 1.0),
                        None => self.barrels.push(Barrel { unit: from, army: s.army as usize, at: hole, way, age: 0.0, out: 0.4, kick: 1.0 }),
                    }
                    from_at = hole + way;
                }
                let from = from_at;
                let army = if to & SITE != 0 { battle.board.sites[(to & !SITE) as usize].army } else { battle.units[to as usize].army } as usize & 127;
                let mut to = if to & SITE != 0 {
                    let site = &battle.board.sites[(to & !SITE) as usize];
                    let half = site.half().map(|v| v as f32 / ONE as f32);
                    let spread = self.scatter(1.0);
                    let near = vec3((from.x - aim.x).clamp(-half[0], half[0]), 0.0, (from.z - aim.z).clamp(-half[1], half[1]));
                    aim + near * 0.8 + vec3(spread.x * 1.5, 2.4 + spread.y * 1.6, spread.z * 1.5)
                } else {
                    aim + vec3(0.0, 3.0, 0.0) + self.scatter(0.4)
                };
                let way = (to - from).normalize();
                if !hit {
                    to = to + way * (14.0 + self.chance() * 8.0) + self.scatter(2.2);
                    to.y = to.y.max(0.1);
                }
                self.shots.push(Shot { army, from, to, age: 0.0, hit });
                self.flashes.push(Flash { at: from, way, size: bright, age: 0.0 });
            }
            Event::Lob { from, to, ticks, kind, high } => {
                let (at, mut sin, mut cos) = spot(from);
                if let Some(g) = battle.board.guns.iter().find(|g| g.unit == from) {
                    let l = (g.to[0] as f32).hypot(g.to[1] as f32).max(1.0);
                    (sin, cos) = (g.to[0] as f32 / l, g.to[1] as f32 / l);
                }
                let rocket = kind == Kind::Bazooka;
                let (hand, noise) = match kind {
                    Kind::Bazooka => (BARREL, Noise::Rocket),
                    Kind::Tank => (CANNON, Noise::Cannon),
                    Kind::Mortar => (TUBE, Noise::Thump),
                    _ => (HAND, Noise::Throw),
                };
                let hand = if battle.units[from as usize].lift[1] & MOUNTED != 0 { if kind == Kind::Mortar { MOUNTED_TUBE } else { MOUNTED_GUN } } else { hand };
                let start = at + vec3(hand.x * cos + hand.z * sin, hand.y, hand.z * cos - hand.x * sin);
                let to = vec3(to[0] as f32 / ONE as f32, if high { HIGH as f32 / ONE as f32 + 2.0 } else { 0.4 + raised(to) }, to[1] as f32 / ONE as f32);
                let far = (to - start).length();
                let army = (battle.units[from as usize].army & 127) as usize;
                let rise = match kind {
                    Kind::Bazooka => far * 0.03,
                    Kind::Tank => far * 0.01,
                    Kind::Mortar => 16.0 + far * 0.45,
                    _ => 5.0 + far * 0.36,
                };
                self.fliers.push(Flier { from: start, to, rise, life: ticks as f32 / sim::TICKS_PER_SECOND as f32, age: 0.0, kind, army, smoke: 0.0 });
                self.noises.push((noise, at, 1.0));
                if matches!(kind, Kind::Tank | Kind::Mortar) {
                    let tank = kind == Kind::Tank;
                    let way = if tank { vec3(sin, 0.05, cos) } else { vec3(sin * 0.3, 1.0, cos * 0.3) };
                    self.flashes.push(Flash { at: start, way: way * 1.6, size: if tank { 2.4 } else { 1.3 }, age: 0.0 });
                    for i in 0..if tank { 9 } else { 5 } {
                        let side = vec3(cos, 0.0, -sin) * if i % 2 == 0 { 0.7 } else { -0.7 };
                        let out = if tank && i < 6 { side + way * 0.4 } else { way } + self.scatter(0.25);
                        let (size, life) = (0.6 + 0.25 * self.chance(), 0.55 + 0.2 * self.chance());
                        self.puff(start + way * 0.4, out * 17.0, size, life, 0.5, vec3(0.62, 0.6, 0.55));
                    }
                }
                if rocket {
                    let back = (start - to).normalize();
                    self.flashes.push(Flash { at: start, way: back * -2.0, size: 1.8, age: 0.0 });
                    for _ in 0..7 {
                        let way = back + self.scatter(0.35);
                        let (size, life) = (0.7 + 0.3 * self.chance(), 0.5 + 0.2 * self.chance());
                        self.puff(start + back * 3.8, way * 26.0, size, life, 0.6, vec3(0.62, 0.6, 0.55));
                    }
                }
            }
            Event::Blast { at, army, kind, high } => {
                let at = vec3(at[0] as f32 / ONE as f32, if high { HIGH as f32 / ONE as f32 + 2.0 } else { 0.3 + raised(at) }, at[1] as f32 / ONE as f32);
                self.blast(at, army as usize, kind != Kind::Grenadier, match kind {
                    Kind::Bazooka => 0.85,
                    Kind::Tank => 0.75,
                    Kind::Mortar => 1.2,
                    Kind::Windup => 2.4,
                    _ => 1.0,
                });
                self.noises.push((Noise::Boom, at, 1.0));
            }
            Event::Drop { at, army, ticks } => {
                let to = vec3(at[0] as f32 / ONE as f32, 0.3 + raised(at), at[1] as f32 / ONE as f32);
                let way = battle.board.planes.iter().find(|p| p.army == army).map_or(1.0, |p| p.way as f32);
                let from = vec3(to.x - way * 14.0, CRUISE as f32 / ONE as f32 - 2.0, to.z);
                self.fliers.push(Flier { from, to, rise: 3.0, life: ticks as f32 / sim::TICKS_PER_SECOND as f32, age: 0.0, kind: Kind::Mortar, army: army as usize, smoke: 0.0 });
            }
            Event::Flak { site, at, plane } => {
                let s = &battle.board.sites[site as usize];
                let turn = Quat::axis_angle(Vec3::UP, (s.aim[0] as f32).atan2(s.aim[1] as f32)) * Quat::axis_angle(vec3(1.0, 0.0, 0.0), -0.6);
                let base = vec3(s.at[0] as f32 / ONE as f32, 0.0, s.at[1] as f32 / ONE as f32) + FLAK_RING;
                let to = vec3(at[0] as f32 / ONE as f32, if plane { CRUISE } else { HIGH } as f32 / ONE as f32 + 2.0, at[1] as f32 / ONE as f32);
                for side in [-1.0, 1.0] {
                    let from = base + turn.rotate(vec3(FLAK_MUZZLE.x * side, FLAK_MUZZLE.y, FLAK_MUZZLE.z));
                    let to = to + self.scatter(2.0);
                    self.shots.push(Shot { army: s.army as usize, from, to, age: 0.0, hit: false });
                    self.flashes.push(Flash { at: from, way: (to - from).normalize(), size: 1.5, age: 0.0 });
                    let drift = self.scatter(3.0);
                    self.puff(to, drift, 1.1, 0.9, 0.5, vec3(0.1, 0.1, 0.1));
                }
                self.noises.push((Noise::Flak, base, 1.0));
            }
            Event::Down { at, army } => {
                let at = vec3(at[0] as f32 / ONE as f32, CRUISE as f32 / ONE as f32, at[1] as f32 / ONE as f32);
                self.blast(at, army as usize, true, 2.2);
                self.noises.push((Noise::Boom, at, 1.0));
                for _ in 0..34 {
                    let (way, spin, from) = (self.scatter(50.0), self.scatter(16.0), at + self.scatter(5.0));
                    self.throw(from, Quat::axis_angle(Vec3::UP, 0.0), way, spin, PIECES, 1.0, army as usize);
                }
                self.version += 1;
            }
            Event::Fall { unit, by, kind, blast } => {
                let burst = blast.map(|b| vec3(b[0] as f32 / ONE as f32, 0.0, b[1] as f32 / ONE as f32));
                self.noises.push((Noise::Break, spot(unit).0, 1.0));
                if kind == Kind::Windup {
                    return;
                }
                if kind.class() != sim::Class::Soldier {
                    let tank = kind == Kind::Tank;
                    let (at, sin, cos) = spot(unit);
                    let army = (battle.units[unit as usize].army & 127) as usize;
                    self.blast(at + vec3(0.0, 1.5, 0.0), army, true, if tank { 1.5 } else { 1.0 });
                    if tank {
                        let turn = Quat::axis_angle(Vec3::UP, sin.atan2(cos));
                        let (up, spin) = (self.scatter(24.0) + vec3(0.0, 150.0, 0.0), self.scatter(9.0));
                        self.throw(at + turn.rotate(RING), turn, up, spin, TURRET, 1.0, army);
                        for side in [-1.0, 1.0] {
                            let out = turn.rotate(vec3(side, 0.0, 0.0));
                            let (way, spin) = (out * 48.0 + self.scatter(16.0) + vec3(0.0, 62.0, 0.0), self.scatter(10.0));
                            self.throw(at + out * 1.72 + vec3(0.0, 0.85, 0.0), turn, way, spin, TRACK, 1.0, army);
                        }
                    }
                    self.drops(at + vec3(0.0, 2.5, 0.0), 55.0, 26, self.tints[army] * 1.9);
                    self.noises.push((Noise::Boom, at, 0.8));
                    for _ in 0..if tank { 26 } else { 16 } {
                        let (way, spin) = (self.scatter(38.0) + vec3(0.0, 60.0, 0.0), self.scatter(16.0));
                        let from = at + self.scatter(1.0) + vec3(0.0, 1.8, 0.0);
                        self.throw(from, Quat::axis_angle(Vec3::UP, sin.atan2(cos)), way, spin, PIECES, 0.7, army);
                    }
                    self.version += 1;
                    return;
                }
                let (at, sin, cos) = spot(unit);
                let away = at - burst.unwrap_or_else(|| spot(by).0);
                let push = away.normalize();
                let army = (battle.units[unit as usize].army & 127) as usize;
                let first = match kind {
                    Kind::Radio => PIECES + 1,
                    Kind::Medic => PIECES + 1 + PARTS,
                    _ => kind.figure(unit as usize) as usize * PARTS,
                };
                let (hard, high) = if burst.is_some() { (1.9 - (away.length() * 0.12).min(0.8), 2.1) } else { (1.0, 1.0) };
                let turn = Quat::axis_angle(Vec3::UP, sin.atan2(cos));
                for part in 0..PARTS {
                    let shape = first + part;
                    let (forward, lift, tumble) = [(34.0, 26.0, 11.0), (46.0, 52.0, 11.0), (62.0, 92.0, 18.0)][part];
                    let speed = push * (forward * hard * (1.0 + self.chance() * 0.4)) + vec3(0.0, lift * high * (1.0 + self.chance() * 0.4), 0.0) + self.scatter(forward * 0.4);
                    let spin = Vec3::UP.cross(push) * (tumble * hard) + self.scatter(tumble * 0.6);
                    self.throw(at, turn, speed, spin, shape, 1.0, army);
                }
                let middle = at + vec3(0.0, 2.6, 0.0);
                self.chips(middle, push * (30.0 * hard), 42.0 * hard, if burst.is_some() { 6 } else { 3 }, 0.42, army);
                self.drops(middle, 34.0 * hard, if burst.is_some() { 5 } else { 2 }, self.tints[army] * 1.7);
                if !battle.based {
                    self.spill([at.x, at.z], army);
                }
                self.version += 1;
            }
            Event::Crash { site, by } => {
                let s = battle.board.sites[site as usize];
                let half = s.half().map(|v| v as f32 / ONE as f32);
                let at = spot(site | SITE).0;
                let push = (at - spot(by).0).normalize();
                if s.melted > 0 && by & SITE == 0 && battle.units[by as usize].army & 127 == s.army {
                    self.drops(at + vec3(0.0, 1.0, 0.0), 40.0, 26, self.tints[(s.army & 127) as usize] * 1.7);
                    return;
                }
                let count = (half[0] * half[1] * 3.4) as usize;
                self.noises.push((Noise::Crash, at, 1.0));
                self.blast(at + vec3(0.0, 3.0, 0.0), (s.army & 127) as usize, true, 2.6);
                for _ in 0..4 {
                    let c = self.scatter(0.8);
                    self.blast(at + vec3(c.x * half[0], 2.0, c.z * half[1]), (s.army & 127) as usize, true, 1.5);
                }
                for i in 0..26 {
                    let c = self.scatter(0.5);
                    let rise = vec3(c.x * 8.0, 9.0 + i as f32 * 1.1, c.z * 8.0);
                    let (wide, life) = (2.0 + 0.8 * self.chance(), 2.0 + 0.7 * self.chance());
                    self.puff(at + vec3(c.x * half[0], 2.0 + i as f32 * 0.25, c.z * half[1]), rise, wide, life, 1.0, vec3(0.06, 0.055, 0.05));
                }
                for _ in 0..count {
                    let c = self.scatter(1.0);
                    let from = at + vec3(c.x * half[0] * 0.9, (c.y * 0.5 + 0.5) * tall(s.make, s.level) * 0.8 + 0.4, c.z * half[1] * 0.9);
                    let turn = Quat::axis_angle(self.scatter(1.0).normalize(), self.chance() * 3.0);
                    let out = vec3(c.x, 0.0, c.z) * 46.0 + push * 22.0 + vec3(0.0, 50.0 + c.y * 45.0, 0.0) + self.scatter(20.0);
                    let spin = self.scatter(16.0);
                    let size = 0.75 + 0.45 * self.chance();
                    self.throw(from, turn, out, spin, PIECES, size, (s.army & 127) as usize);
                }
                self.version += 1;
            }
            Event::Swept { x, z, worth, by } => {
                let at = vec3(x as f32 / ONE as f32, 0.0, z as f32 / ONE as f32);
                let mut near: Vec<(f32, usize)> = (0..self.pieces.len())
                    .filter(|&i| self.pieces[i].scale > 0.0 && self.drawn.iter().all(|d| d.slot != i))
                    .map(|i| ((self.pieces[i].position - at).length(), i))
                    .filter(|n| n.0 < 14.0)
                    .collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                for &(_, i) in near.iter().take(worth as usize * PARTS / 8 + 1) {
                    self.drawn.push(Drawn { slot: i, from: self.pieces[i].position, size: self.pieces[i].scale, age: 0.0, unit: by });
                    self.bodies.retain(|b| b.slot != i);
                    self.melts.retain(|m| m.slot != i);
                }
                self.version += 1;
            }
        }
    }

    fn throw(&mut self, at: Vec3, turn: Quat, speed: Vec3, spin: Vec3, shape: usize, size: f32, army: usize) {
        let figure = part(shape);
        let place = at + turn.rotate(self.shapes[shape].center * size);
        let piece = Instance { position: at, scale: size, rotation: turn, tint: self.tints[army], kind: figure };
        let slot = self.next % MAX_PIECES;
        self.next += 1;
        if slot < self.pieces.len() {
            self.bodies.retain(|b| b.slot != slot);
            self.drawn.retain(|d| d.slot != slot);
            self.melts.retain(|m| m.slot != slot);
            self.pieces[slot] = piece;
        } else {
            self.pieces.push(piece);
        }
        self.bodies.push(Body { speed, spin, place, slot, shape, still: 0.0, age: 0.0, size });
    }

    fn step(&mut self) {
        let mut k = 0;
        while k < self.bodies.len() {
            let body = &mut self.bodies[k];
            let shape = &self.shapes[body.shape];
            let piece = &mut self.pieces[body.slot];
            body.speed.y -= GRAVITY * STEP;
            body.place += body.speed * STEP;
            let angle = body.spin.length() * STEP;
            let size = body.size;
            let inertia = shape.turn * size * size;
            if angle > 1e-5 {
                piece.rotation = (Quat::axis_angle(body.spin.normalize(), angle) * piece.rotation).normalize();
            }
            let over_table = body.place.x.abs() < HALF_X as f32 && body.place.z.abs() < HALF_Z as f32;
            let mut deepest = 0.0f32;
            if over_table && body.place.y > -1.0 {
                for point in &shape.points {
                    let arm = piece.rotation.rotate(*point * size);
                    let low = body.place.y + arm.y;
                    if low >= 0.0 {
                        continue;
                    }
                    deepest = deepest.max(-low);
                    let v = body.speed + body.spin.cross(arm);
                    if v.y >= 0.0 {
                        continue;
                    }
                    let lever = arm.cross(Vec3::UP);
                    let bounce = if v.y < -24.0 { 1.38 } else { 1.0 };
                    if v.y < -55.0 && self.noises.len() < 160 {
                        self.noises.push((Noise::Clatter, body.place, (-v.y / 260.0).min(1.0) * (0.35 + size * 0.5).min(1.0)));
                    }
                    let up = -v.y * bounce / (1.0 + lever.dot(lever) / inertia);
                    let slide = vec3(v.x, 0.0, v.z);
                    let rate = slide.length();
                    let grip = if rate > 1e-4 { slide * (-(up * 0.55).min(rate * 0.4) / rate) } else { Vec3::ZERO };
                    let impulse = vec3(grip.x, up, grip.z);
                    body.speed += impulse;
                    body.spin += arm.cross(impulse) * (1.0 / inertia);
                }
                body.place.y += deepest * 0.5;
                for o in &self.obstacles {
                    if let Some((out, depth)) = way_out(o, body.place, 0.5).filter(|_| body.place.y < 5.0 || body.age > 0.3) {
                        body.place += out * depth;
                        let into = body.speed.dot(out);
                        if into < 0.0 {
                            body.speed += out * (-1.3 * into);
                        }
                    }
                }
            }
            body.spin = body.spin * 0.996;
            let calm = deepest > 0.0 && body.speed.dot(body.speed) < 60.0 && body.spin.dot(body.spin) < 6.0;
            body.still = if calm { body.still + STEP } else { (body.still - STEP * 0.5).max(0.0) };
            body.age += STEP;
            let slow = body.speed.dot(body.speed) < 150.0 && body.place.y < 4.0;
            let rested = over_table && (body.still > 0.3 || body.age > 6.0 || (body.age > 2.2 && slow));
            piece.position = body.place - piece.rotation.rotate(shape.center * size);
            if body.place.y < -80.0 {
                piece.scale = 0.0;
            }
            if rested {
                let top = shape.points.iter().map(|p| piece.rotation.rotate(*p * size).y).fold(0.0, f32::max);
                let wait = (body.slot * 37 % 100) as f32 * 0.012;
                self.melts.push(Melt { slot: body.slot, from: piece.position, heart: body.place, depth: body.place.y + top + 0.15, size, age: -0.5 - wait });
            }
            if rested || body.place.y < -80.0 {
                self.bodies.swap_remove(k);
            } else {
                k += 1;
            }
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.march = (self.march + dt) % 3000.0;
        self.pace += dt;
        self.version += !(self.drawn.is_empty() && self.melts.is_empty()) as u64;
        self.melts.retain_mut(|m| {
            m.age += dt;
            let part = (m.age / MELT).clamp(0.0, 1.0);
            let piece = &mut self.pieces[m.slot];
            let sunk = part * part * (3.0 - 2.0 * part);
            piece.position = m.from - vec3(0.0, m.depth * sunk, 0.0);
            if part >= 1.0 {
                piece.scale = 0.0;
            }
            m.age < MELT + RUN
        });
        self.drawn.retain_mut(|d| {
            d.age += dt;
            let part = (d.age / 0.45).min(1.0);
            let piece = &mut self.pieces[d.slot];
            let Some(tip) = self.hoses.tip(d.unit).filter(|_| part < 1.0) else {
                piece.scale = 0.0;
                return false;
            };
            piece.position = d.from.lerp(tip, part * part);
            piece.scale = d.size * (1.0 - 0.8 * part * part);
            piece.rotation = (Quat::axis_angle(vec3(0.3, 0.9, 0.2).normalize(), dt * 14.0) * piece.rotation).normalize();
            true
        });
        self.clock = (self.clock + dt).min(0.05);
        while self.clock >= STEP {
            self.clock -= STEP;
            if !self.bodies.is_empty() {
                self.step();
                self.version += 1;
            }
        }
        self.sparks.clear();
        let mut landed = Vec::new();
        let mut struck: Vec<(Vec3, Vec3, usize)> = Vec::new();
        let mut smoke: Vec<(Vec3, Vec3)> = Vec::new();
        self.fliers.retain_mut(|f| {
            f.age += dt;
            let part = f.age / f.life;
            if f.kind == Kind::Bazooka && part < 1.0 {
                let at = f.at(part);
                let back = (f.from - f.to).normalize();
                landed.push(Flash { at: at + back * 0.6, way: back * 1.6, size: 0.8, age: FLASH * 0.3 });
                f.smoke += dt;
                while f.smoke > 0.012 {
                    f.smoke -= 0.012;
                    smoke.push((f.at(part - f.smoke / f.life) + back * 1.2, back));
                }
            }
            part < 1.0
        });
        for (at, back) in smoke {
            let drift = back * 5.0 + self.scatter(3.0);
            let (size, life) = (0.42 + 0.12 * self.chance(), 0.5 + 0.15 * self.chance());
            self.puff(at, drift, size, life, 0.25, vec3(0.62, 0.6, 0.55));
        }
        let noises = &mut self.noises;
        self.puffs.retain_mut(|p| {
            p.age += dt;
            if p.weight > 0.0 {
                p.speed.y -= GRAVITY * p.weight * dt;
            } else {
                p.speed = p.speed * (-dt * 4.0).exp() + vec3(0.0, 9.0 * dt, 0.0);
            }
            p.at += p.speed * dt;
            let down = p.weight > 0.0 && p.at.y < 0.0;
            if down && noises.len() < 160 {
                noises.push((Noise::Splat, p.at, 0.35));
            }
            p.age < p.life && !down
        });
        self.shots.retain_mut(|s| {
            s.age += dt;
            let way = s.to - s.from;
            let length = way.length();
            let gone = s.age * SPEED;
            if gone > length {
                if s.hit {
                    struck.push((s.to, way * (1.0 / length), s.army));
                    landed.push(Flash { at: s.to, way: -way.normalize(), size: 0.45, age: 0.0 });
                }
                return false;
            }
            let way = way * (1.0 / length);
            if self.sparks.len() < MAX_SPARKS {
                let tail = (gone - 5.0).max(0.0);
                let color = vec3(9.0, 5.6, 1.6);
                self.sparks.push(Spark { a: s.from + way * tail, width: 0.09, b: s.from + way * gone, strength: 0.95, color, spare: 0.0 });
            }
            true
        });
        self.flashes.append(&mut landed);
        for (at, way, army) in struck {
            self.noises.push((Noise::Chip, at, 0.6));
            if self.bodies.len() < BUSY / 2 {
                self.chips(at, way * 24.0, 30.0, 2, 0.26, army);
                self.version += 1;
            }
        }
        self.flashes.retain_mut(|f| {
            f.age += dt;
            let left = 1.0 - f.age.max(0.0) / FLASH;
            if left > 0.0 && self.sparks.len() < MAX_SPARKS {
                let color = vec3(16.0, 8.5, 2.4);
                self.sparks.push(Spark { a: f.at, width: 0.42 * f.size * left, b: f.at + f.way * (1.1 * f.size), strength: left, color, spare: 0.0 });
            }
            left > 0.0
        });
    }
}
