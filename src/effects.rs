use crate::battle::Battle;
use crate::scene::{FIGURES, FIRST_FIGURE, Instance, MESHES};
use kit::math::{Quat, Vec3, vec3};
use sim::{Event, ONE, Obstacle};

pub const MAX_PIECES: usize = 12288;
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
    obstacles: Vec<Obstacle>,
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
            shapes: MESHES[FIRST_FIGURE + 2..FIRST_FIGURE + FIGURES].iter().map(|m| shape(m)).collect(),
            bodies: Vec::new(),
            shots: Vec::new(),
            flashes: Vec::new(),
            obstacles: obstacles.to_vec(),
            pieces: Vec::new(),
            sparks: Vec::with_capacity(MAX_SPARKS),
            version: 1,
            next: 0,
            clock: 0.0,
            random: 0x9E37_79B9,
        }
    }

    pub fn clear(&mut self) {
        self.bodies.clear();
        self.shots.clear();
        self.flashes.clear();
        self.pieces.clear();
        self.next = 0;
        self.version += 1;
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
            let v = &battle.units[u as usize];
            let [x, z] = v.from;
            let (sin, cos) = (v.facing_to[0] as f32, v.facing_to[1] as f32);
            let l = sin.hypot(cos).max(1.0);
            (vec3(x, 0.0, z), sin / l, cos / l)
        };
        match event {
            Event::Shot { from, to, hit } => {
                let (at, sin, cos) = spot(from);
                let muzzle = MUZZLES[(from as usize * 7 % 5 < 2) as usize];
                let from = at + vec3(muzzle.x * cos + muzzle.z * sin, muzzle.y, muzzle.z * cos - muzzle.x * sin);
                let mut to = spot(to).0 + vec3(0.0, 3.0, 0.0) + self.scatter(0.4);
                let way = (to - from).normalize();
                if !hit {
                    to = to + way * (14.0 + self.chance() * 8.0) + self.scatter(2.2);
                    to.y = to.y.max(0.1);
                }
                self.shots.push(Shot { from, to, age: 0.0, hit });
                self.flashes.push(Flash { at: from, way, size: 1.0, age: 0.0 });
            }
            Event::Fall { unit, by } => {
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
                    let place = at + turn.rotate(self.shapes[shape].center);
                    let piece = Instance { position: at, scale: 1.0, rotation: turn, tint: TINTS[army.min(1)], kind: 2 + shape as u32 };
                    let slot = self.next % MAX_PIECES;
                    self.next += 1;
                    if slot < self.pieces.len() {
                        self.bodies.retain(|b| b.slot != slot);
                        self.pieces[slot] = piece;
                    } else {
                        self.pieces.push(piece);
                    }
                    self.bodies.push(Body { speed, spin, place, slot, shape, still: 0.0 });
                }
                self.version += 1;
            }
        }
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
            if angle > 1e-5 {
                piece.rotation = (Quat::axis_angle(body.spin.normalize(), angle) * piece.rotation).normalize();
            }
            let over_table = body.place.x.abs() < 150.0 && body.place.z.abs() < 90.0;
            let mut deepest = 0.0f32;
            if over_table && body.place.y > -1.0 {
                for point in &shape.points {
                    let arm = piece.rotation.rotate(*point);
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
                    let up = -v.y * bounce / (1.0 + lever.dot(lever) / shape.turn);
                    let slide = vec3(v.x, 0.0, v.z);
                    let rate = slide.length();
                    let grip = if rate > 1e-4 { slide * (-(up * 0.55).min(rate * 0.4) / rate) } else { Vec3::ZERO };
                    let impulse = vec3(grip.x, up, grip.z);
                    body.speed += impulse;
                    body.spin += arm.cross(impulse) * (1.0 / shape.turn);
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
            piece.position = body.place - piece.rotation.rotate(shape.center);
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
