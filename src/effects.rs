use crate::battle::Battle;
use crate::scene::{BUILDING, FIRST_FIGURE, FLAG, HEAP, Instance, MESHES, PARTS as PIECES, SHARD, TALL};
use kit::math::{Quat, Vec3, vec3};
use sim::{Event, HALF_X, HALF_Z, ONE, Obstacle, Pile, SITE};

pub const MAX_PIECES: usize = 12288;
pub const FIXTURES: usize = 512;
pub const MAX_SPARKS: usize = 4096;
const PARTS: usize = 3;
const GRAVITY: f32 = 620.0;
const STEP: f32 = 1.0 / 120.0;
const SPEED: f32 = 260.0;
const FLASH: f32 = 0.07;
const TINTS: [Vec3; 2] = [vec3(0.075, 0.17, 0.04), vec3(0.56, 0.36, 0.165)];
const MUZZLES: [Vec3; 2] = [vec3(-0.1, 4.01, 2.5), vec3(-0.25, 3.2, 2.42)];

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
    size: f32,
}

struct Shot {
    from: Vec3,
    to: Vec3,
    age: f32,
    hit: bool,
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
    scenery: Vec<Obstacle>,
    obstacles: Vec<Obstacle>,
    pub fixtures: Vec<Instance>,
    trails: Vec<(u16, Vec<Vec3>)>,
    trails_key: Vec<(u16, [i32; 2])>,
    march: f32,
    pub chosen: [f32; 3],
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

impl Effects {
    pub fn new(obstacles: &[Obstacle]) -> Effects {
        Effects {
            shapes: MESHES[FIRST_FIGURE + 2..FIRST_FIGURE + 2 + PIECES].iter().chain([&MESHES[FIRST_FIGURE + SHARD]]).map(|m| shape(m)).collect(),
            bodies: Vec::new(),
            shots: Vec::new(),
            flashes: Vec::new(),
            scenery: obstacles.to_vec(),
            obstacles: obstacles.to_vec(),
            fixtures: Vec::with_capacity(FIXTURES),
            trails: Vec::new(),
            trails_key: Vec::new(),
            march: 0.0,
            chosen: [0.0; 3],
            pieces: Vec::new(),
            sparks: Vec::with_capacity(MAX_SPARKS),
            version: 1,
            next: 0,
            clock: 0.0,
            random: 0x9E37_79B9,
        }
    }

    pub fn clear(&mut self, obstacles: &[Obstacle]) {
        self.scenery = obstacles.to_vec();
        self.obstacles = obstacles.to_vec();
        self.fixtures.clear();
        self.trails.clear();
        self.trails_key.clear();
        self.bodies.clear();
        self.shots.clear();
        self.flashes.clear();
        self.pieces.clear();
        self.next = 0;
        self.version += 1;
    }

    pub fn stand(&mut self, battle: &Battle, picked: Option<u16>, ghost: Option<(sim::Make, [f32; 2], bool)>) {
        self.fixtures.clear();
        self.chosen = [0.0; 3];
        if !battle.based {
            return;
        }
        let real = |v: i32| v as f32 / ONE as f32;
        self.obstacles.clear();
        self.obstacles.extend_from_slice(&self.scenery);
        let board = &battle.board;
        for (n, s) in board.sites.iter().enumerate().filter(|(_, s)| s.alive()) {
            let plan = s.make.plan();
            let make = s.make as usize;
            self.obstacles.push(Obstacle::Rect { x: s.at[0], z: s.at[1], half_x: plan.half[0], half_z: plan.half[1], cos: ONE, sin: 0 });
            let height = if s.built < plan.ticks { ((TALL[make] * s.built as f32 / plan.ticks as f32 + 0.45) * 100.0) as u32 } else { 0 };
            if picked == Some(n as u16) {
                self.chosen = [real(s.at[0]), real(s.at[1]), real(plan.half[0]).hypot(real(plan.half[1])) + 0.9];
            }
            let mark = if picked == Some(n as u16) { 2 } else { 0 };
            self.fixtures.push(Instance {
                position: vec3(real(s.at[0]), 0.0, real(s.at[1])),
                scale: 1.0,
                rotation: Quat::axis_angle(Vec3::UP, s.army as f32 * std::f32::consts::PI),
                tint: TINTS[(s.army & 1) as usize],
                kind: BUILDING + make as u32 | mark << 8 | height << 16,
            });
        }
        for (n, p) in board.piles.iter().enumerate().filter(|(_, p)| !p.scrap && p.amount > 0) {
            self.obstacles.push(Obstacle::Circle { x: p.at[0], z: p.at[1], radius: Pile::RADIUS });
            self.fixtures.push(Instance {
                position: vec3(real(p.at[0]), 0.0, real(p.at[1])),
                scale: 0.45 + 0.6 * (p.amount as f32 / p.full as f32).sqrt(),
                rotation: Quat::axis_angle(Vec3::UP, n as f32 * 2.1),
                tint: vec3(1.0, 1.0, 1.0),
                kind: HEAP,
            });
        }
        self.point(battle);
        for (n, trail) in &self.trails {
            let end = *trail.last().unwrap();
            self.fixtures.push(Instance {
                position: end,
                scale: 1.0,
                rotation: Quat::axis_angle(Vec3::UP, 0.35),
                tint: TINTS[(battle.side & 1) as usize],
                kind: FLAG | if picked == Some(*n) { 2 << 8 } else { 0 },
            });
            let bright = if picked == Some(*n) { 1.0 } else { 0.45 };
            for (i, pair) in trail.windows(2).enumerate() {
                let along = (i as f32 - self.march * 7.0).rem_euclid(3.0);
                let fade = (1.0 - (along - 1.0).abs()).max(0.0);
                if fade > 0.0 && self.sparks.len() < MAX_SPARKS {
                    let color = vec3(1.1, 2.1, 0.5);
                    self.sparks.push(Spark { a: pair[0], width: 0.3, b: pair[1], strength: fade * bright, color, spare: 0.0 });
                }
            }
        }
        if let Some((make, at, good)) = ghost {
            self.fixtures.push(Instance {
                position: vec3(at[0], 0.0, at[1]),
                scale: 1.0,
                rotation: Quat::axis_angle(Vec3::UP, battle.side as f32 * std::f32::consts::PI),
                tint: if good { vec3(0.12, 0.7, 0.1) } else { vec3(0.9, 0.06, 0.03) },
                kind: BUILDING + make as u32 | 3 << 8,
            });
        }
        self.fixtures.truncate(FIXTURES);
    }

    fn point(&mut self, battle: &Battle) {
        let board = &battle.board;
        let own = |s: &sim::Site| s.alive() && s.army == battle.side;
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

    pub fn take(&mut self, event: Event, battle: &Battle) {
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
            (vec3(x, 0.0, z), sin / l, cos / l)
        };
        match event {
            Event::Shot { from, to, hit } => {
                let (at, sin, cos) = spot(from);
                let aim = spot(to).0;
                let tower = from & SITE != 0;
                let muzzle = MUZZLES[(from as usize * 7 % 5 < 2) as usize];
                let from = if tower {
                    let way = (aim - at).normalize();
                    at + way * 2.6 + vec3(0.0, 10.2, 0.0)
                } else {
                    at + vec3(muzzle.x * cos + muzzle.z * sin, muzzle.y, muzzle.z * cos - muzzle.x * sin)
                };
                let mut to = if to & SITE != 0 {
                    let site = &battle.board.sites[(to & !SITE) as usize];
                    let half = site.make.plan().half.map(|v| v as f32 / ONE as f32);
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
                self.shots.push(Shot { from, to, age: 0.0, hit });
                self.flashes.push(Flash { at: from, way, size: 1.0, age: 0.0 });
            }
            Event::Fall { unit, by, truck } => {
                if truck {
                    let (at, sin, cos) = spot(unit);
                    let army = (battle.units[unit as usize].army & 1) as usize;
                    for _ in 0..7 {
                        let (way, spin) = (self.scatter(38.0) + vec3(0.0, 60.0, 0.0), self.scatter(16.0));
                        let from = at + self.scatter(1.0) + vec3(0.0, 1.8, 0.0);
                        self.throw(from, Quat::axis_angle(Vec3::UP, sin.atan2(cos)), way, spin, PIECES, 0.7, army);
                    }
                    self.version += 1;
                    return;
                }
                let (at, sin, cos) = spot(unit);
                let push = (at - spot(by).0).normalize();
                let army = (battle.units[unit as usize].army & 127) as usize;
                let first = (unit as usize * 7 % 5 < 2) as usize * PARTS;
                let turn = Quat::axis_angle(Vec3::UP, sin.atan2(cos));
                for part in 0..PARTS {
                    let shape = first + part;
                    let (forward, lift, tumble) = [(34.0, 26.0, 11.0), (46.0, 52.0, 11.0), (62.0, 92.0, 18.0)][part];
                    let speed = push * (forward * (1.0 + self.chance() * 0.4)) + vec3(0.0, lift * (1.0 + self.chance() * 0.4), 0.0) + self.scatter(forward * 0.4);
                    let spin = Vec3::UP.cross(push) * tumble + self.scatter(tumble * 0.6);
                    self.throw(at, turn, speed, spin, shape, 1.0, army.min(1));
                }
                self.version += 1;
            }
            Event::Crash { site, by } => {
                let s = battle.board.sites[site as usize];
                let half = s.make.plan().half.map(|v| v as f32 / ONE as f32);
                let at = spot(site | SITE).0;
                let push = (at - spot(by).0).normalize();
                let count = (half[0] * half[1] * 2.2) as usize;
                for _ in 0..count {
                    let c = self.scatter(1.0);
                    let from = at + vec3(c.x * half[0] * 0.9, (c.y * 0.5 + 0.5) * TALL[s.make as usize] * 0.8 + 0.4, c.z * half[1] * 0.9);
                    let turn = Quat::axis_angle(self.scatter(1.0).normalize(), self.chance() * 3.0);
                    let out = vec3(c.x, 0.0, c.z) * 46.0 + push * 22.0 + vec3(0.0, 50.0 + c.y * 45.0, 0.0) + self.scatter(20.0);
                    let spin = self.scatter(16.0);
                    let size = 0.75 + 0.45 * self.chance();
                    self.throw(from, turn, out, spin, PIECES, size, (s.army & 1) as usize);
                }
                self.version += 1;
            }
            Event::Swept { x, z, worth } => {
                let at = vec3(x as f32 / ONE as f32, 0.0, z as f32 / ONE as f32);
                let mut near: Vec<(f32, usize)> = (0..self.pieces.len())
                    .filter(|&i| self.pieces[i].scale > 0.0)
                    .map(|i| ((self.pieces[i].position - at).length(), i))
                    .filter(|n| n.0 < 14.0)
                    .collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                for &(_, i) in near.iter().take(worth as usize * PARTS / 8 + 1) {
                    self.pieces[i].scale = 0.0;
                    self.bodies.retain(|b| b.slot != i);
                }
                self.version += 1;
            }
        }
    }

    fn throw(&mut self, at: Vec3, turn: Quat, speed: Vec3, spin: Vec3, shape: usize, size: f32, army: usize) {
        let figure = if shape < PIECES { 2 + shape } else { SHARD };
        let place = at + turn.rotate(self.shapes[shape].center * size);
        let piece = Instance { position: at, scale: size, rotation: turn, tint: TINTS[army], kind: figure as u32 };
        let slot = self.next % MAX_PIECES;
        self.next += 1;
        if slot < self.pieces.len() {
            self.bodies.retain(|b| b.slot != slot);
            self.pieces[slot] = piece;
        } else {
            self.pieces.push(piece);
        }
        self.bodies.push(Body { speed, spin, place, slot, shape, still: 0.0, size });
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
                    if let Some((out, depth)) = way_out(o, body.place, 0.5) {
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
            body.still = if calm { body.still + STEP } else { 0.0 };
            piece.position = body.place - piece.rotation.rotate(shape.center * size);
            if body.place.y < -80.0 {
                piece.scale = 0.0;
            }
            if body.still > 0.3 || body.place.y < -80.0 {
                self.bodies.swap_remove(k);
            } else {
                k += 1;
            }
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.march = (self.march + dt) % 3000.0;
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
        self.shots.retain_mut(|s| {
            s.age += dt;
            let way = s.to - s.from;
            let length = way.length();
            let gone = s.age * SPEED;
            if gone > length {
                if s.hit {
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
        self.flashes.retain_mut(|f| {
            f.age += dt;
            let left = 1.0 - f.age / FLASH;
            if left > 0.0 && self.sparks.len() < MAX_SPARKS {
                let color = vec3(16.0, 8.5, 2.4);
                self.sparks.push(Spark { a: f.at, width: 0.42 * f.size * left, b: f.at + f.way * (1.1 * f.size), strength: left, color, spare: 0.0 });
            }
            left > 0.0
        });
    }
}
