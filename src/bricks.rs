use crate::hoses::{COLORS, odd};
use crate::scene::{BRICK, DINO, Instance, ODDS, PAIL, POOL};
use kit::math::{Quat, Vec3, vec3};
use sim::{HALF_X, HALF_Z, ONE, Obstacle};
use std::f32::consts::{FRAC_PI_2, PI};

const UNIT: f32 = 0.9;
const TALL: f32 = 1.08;
const STUD: f32 = 0.2;
const REACH: f32 = 5.8;
const HALVES: [Vec3; 12] = [
    vec3(0.88, 0.54, 0.43),
    vec3(0.43, 0.54, 0.43),
    vec3(0.88, 0.54, 0.88),
    vec3(1.78, 0.54, 0.88),
    vec3(1.78, 0.18, 0.88),
    vec3(0.88, 0.54, 0.88),
    vec3(0.88, 0.54, 0.88),
    vec3(1.08, 0.31, 1.08),
    vec3(1.38, 0.39, 0.66),
    vec3(0.98, 0.18, 0.98),
    vec3(0.6, 0.6, 0.6),
    vec3(1.15, 0.36, 0.36),
];
const MELTS: f32 = 4.0;
const PAIR: usize = 0;
const SINGLE: usize = 1;
const SQUARE: usize = 2;
const LONG: usize = 3;
const FLAT: usize = 4;
const ROOF: usize = 5;
const ROUND: usize = 6;
const CAP: usize = 7;
const PEG: usize = 8;
const BUTTON: usize = 9;
const DIE: usize = 10;
const STRAW: usize = 11;
const WIDE: f32 = HALF_X as f32;
const DEEP: f32 = HALF_Z as f32;
const PRIZES: [(u32, Vec3, f32, f32); 2] = [(DINO, vec3(0.05, 0.36, 0.1), 0.7, 11.0), (PAIL, vec3(0.62, 0.05, 0.03), -0.5, 12.0)];
const X: Vec3 = vec3(1.0, 0.0, 0.0);
const Z: Vec3 = vec3(0.0, 0.0, 1.0);

#[derive(Clone, Copy)]
struct Piece {
    at: Vec3,
    turn: Quat,
    shape: usize,
    tint: Vec3,
    order: f32,
    low: f32,
    group: usize,
    goes: f32,
}

#[derive(Clone, Copy)]
struct Spot {
    x: f32,
    z: f32,
    half: [f32; 2],
    yaw: f32,
}

impl Spot {
    fn axes(&self) -> [[f32; 2]; 2] {
        let (s, c) = self.yaw.sin_cos();
        [[c, -s], [s, c]]
    }

    fn hits(&self, o: &Spot) -> bool {
        let gap = [o.x - self.x, o.z - self.z];
        let dot = |a: [f32; 2], b: [f32; 2]| a[0] * b[0] + a[1] * b[1];
        let wide = |s: &Spot, way: [f32; 2]| s.axes().iter().zip(s.half).map(|(a, h)| dot(*a, way).abs() * h).sum::<f32>();
        self.axes().into_iter().chain(o.axes()).all(|way| dot(gap, way).abs() < wide(self, way) + wide(o, way))
    }

    fn reach(&self) -> f32 {
        self.x.hypot(self.z) + self.half[0].hypot(self.half[1])
    }
}

struct Maker {
    seed: u32,
    spots: Vec<Spot>,
    pieces: Vec<Piece>,
}

impl Maker {
    fn roll(&mut self) -> f32 {
        self.seed = self.seed.wrapping_add(1);
        odd(self.seed)
    }

    fn pick(&mut self, n: usize) -> usize {
        ((self.roll() * n as f32) as usize).min(n - 1)
    }

    fn piece(&mut self, shape: usize, at: Vec3, turn: Quat) -> Piece {
        Piece { at, turn, shape, tint: COLORS[self.pick(COLORS.len())], order: at.y, low: 0.0, group: 0, goes: 0.0 }
    }

    fn put(&mut self, group: Vec<Piece>, near: f32) {
        let half = group.iter().fold([0.0f32; 2], |most, p| {
            let h = HALVES[p.shape] + vec3(0.0, if p.shape < CAP && p.turn.rotate(Vec3::UP).y.abs() < 0.8 { STUD } else { 0.0 }, 0.0);
            let turn = if matches!(p.shape, CAP | BUTTON) { Quat::axis_angle(Vec3::UP, 0.0) } else { p.turn };
            let (x, y, z) = (turn.rotate(X * h.x), turn.rotate(Vec3::UP * h.y), turn.rotate(Z * h.z));
            [most[0].max(p.at.x.abs() + x.x.abs() + y.x.abs() + z.x.abs()), most[1].max(p.at.z.abs() + x.z.abs() + y.z.abs() + z.z.abs())]
        });
        for _ in 0..60 {
            let (away, round) = (self.roll().sqrt() * near, self.roll() * 2.0 * PI);
            let yaw = self.roll() * 2.0 * PI;
            let spot = Spot { x: away * round.cos(), z: away * round.sin(), half: half.map(|h| h + 0.04), yaw };
            if spot.reach() > REACH || self.spots.iter().any(|s| s.hits(&spot)) {
                continue;
            }
            let turn = Quat::axis_angle(Vec3::UP, yaw);
            let early = self.roll();
            for p in group {
                let at = turn.rotate(p.at) + vec3(spot.x, 0.0, spot.z);
                let low = p.at.y - half_high(&p);
                self.pieces.push(Piece { at, turn: (turn * p.turn).normalize(), order: p.order / TALL + early + spot.x.hypot(spot.z) * 2.0, low: if low < 0.3 { 0.0 } else { low }, group: self.spots.len(), ..p });
            }
            self.spots.push(spot);
            return;
        }
    }

    fn block(&mut self, layers: usize) -> Vec<Piece> {
        let mut out = Vec::new();
        for l in 0..layers {
            let y = (l as f32 + 0.5) * TALL;
            let turn = Quat::axis_angle(Vec3::UP, l as f32 * FRAC_PI_2);
            for side in [-UNIT, UNIT] {
                if l + 1 == layers && self.roll() < 0.4 {
                    continue;
                }
                let at = turn.rotate(vec3(0.0, 0.0, side)) + vec3(0.0, y, 0.0);
                out.push(self.piece(LONG, at, turn));
            }
        }
        out
    }

    fn wall(&mut self, layers: usize) -> Vec<Piece> {
        let mut out = Vec::new();
        for l in 0..layers {
            let y = (l as f32 + 0.5) * TALL;
            let row: &[(usize, f32)] = if l % 2 == 0 { &[(LONG, -2.0), (LONG, 2.0)] } else { &[(SQUARE, -3.0), (LONG, 0.0), (SQUARE, 3.0)] };
            for &(shape, x) in row {
                if l + 1 == layers && self.roll() < 0.35 {
                    continue;
                }
                out.push(self.piece(shape, vec3(x * UNIT, y, 0.0), Quat::axis_angle(Vec3::UP, 0.0)));
            }
        }
        out
    }

    fn stairs(&mut self, steps: usize) -> Vec<Piece> {
        let mut out = Vec::new();
        for l in 0..steps {
            for k in 0..steps - l {
                let x = (k as f32 * 2.0 - (steps as f32 - 1.0)) * UNIT;
                let top = k + 1 == steps - l;
                let shape = if top && self.roll() < 0.35 { ROOF } else { SQUARE };
                out.push(self.piece(shape, vec3(x, (l as f32 + 0.5) * TALL, 0.0), Quat::axis_angle(Vec3::UP, 0.0)));
            }
        }
        out
    }

    fn tower(&mut self, layers: usize) -> Vec<Piece> {
        let mut out = Vec::new();
        let mut y = 0.0;
        for l in 0..layers {
            let shape = if l + 1 == layers { [ROOF, ROUND, SINGLE][self.pick(3)] } else { [SQUARE, LONG, LONG, FLAT, ROUND][self.pick(5)] };
            let turn = Quat::axis_angle(Vec3::UP, self.pick(4) as f32 * FRAC_PI_2);
            let slide = if matches!(shape, LONG | FLAT) { (self.pick(3) as f32 - 1.0) * UNIT } else if shape == SINGLE { UNIT * 0.5 } else { 0.0 };
            let side = if shape == SINGLE { UNIT * 0.5 } else { 0.0 };
            let half = HALVES[shape].y;
            out.push(self.piece(shape, turn.rotate(vec3(slide, 0.0, side)) + vec3(0.0, y + half, 0.0), turn));
            y += half * 2.0;
        }
        out
    }

    fn fallen(&mut self, layers: usize) -> Vec<Piece> {
        let tip = Quat::axis_angle(Z, FRAC_PI_2);
        let middle = layers as f32 * 0.5;
        (0..layers).map(|l| {
            let shape = if l + 1 == layers { [ROOF, SQUARE][self.pick(2)] } else { SQUARE };
            let at = tip.rotate(vec3(0.0, (l as f32 + 0.5 - middle) * TALL, 0.0)) + vec3(0.0, HALVES[SQUARE].x, 0.0);
            self.piece(shape, at, tip)
        }).collect()
    }

    fn ramp(&mut self) -> Vec<Piece> {
        let half = HALVES[LONG];
        let rise = TALL + STUD;
        let lean = 0.46f32;
        let (s, c) = lean.sin_cos();
        let under = -half.x * c + rise / lean.tan() + half.y * s;
        let long = [LONG, FLAT][self.pick(2)];
        let deep = HALVES[long].y;
        let mut out = vec![self.piece(PAIR, vec3(under + 0.45, TALL * 0.5, 0.0), Quat::axis_angle(Vec3::UP, FRAC_PI_2))];
        out.push(self.piece(long, vec3(0.0, half.x * s + deep * c, 0.0), Quat::axis_angle(Z, lean)));
        out
    }

    fn loose(&mut self) -> Vec<Piece> {
        let shape = [PAIR, PAIR, SINGLE, SINGLE, SINGLE, SQUARE, SQUARE, LONG, FLAT, ROOF, ROUND][self.pick(11)];
        vec![self.rest(shape)]
    }

    fn rest(&mut self, shape: usize) -> Piece {
        let half = HALVES[shape];
        let (turn, y) = match self.pick(if shape == FLAT { 3 } else { 5 }) {
            0 | 1 => (Quat::axis_angle(Vec3::UP, 0.0), half.y),
            2 if shape != ROOF => (Quat::axis_angle(X, PI), half.y + STUD),
            3 if shape != ROUND => (Quat::axis_angle(X, FRAC_PI_2), half.z),
            _ if shape != ROUND => (Quat::axis_angle(Z, FRAC_PI_2), half.x),
            _ => (Quat::axis_angle(Vec3::UP, 0.0), half.y),
        };
        Piece { order: 0.0, ..self.piece(shape, vec3(0.0, y, 0.0), turn) }
    }

    fn stack(&mut self, shape: usize, layers: usize) -> Vec<Piece> {
        let tall = HALVES[shape].y * 2.0;
        (0..layers).map(|l| {
            let turn = Quat::axis_angle(Vec3::UP, self.roll() * if shape == DIE { 0.5 } else { 6.0 });
            self.piece(shape, vec3(0.0, (l as f32 + 0.5) * tall, 0.0), turn)
        }).collect()
    }

    fn bundle(&mut self, rows: usize) -> Vec<Piece> {
        let round = HALVES[STRAW].y;
        let mut out = Vec::new();
        for l in 0..rows {
            for k in 0..rows - l {
                let z = (k as f32 * 2.0 - (rows - l) as f32 + 1.0) * round;
                out.push(self.piece(STRAW, vec3(0.0, round + l as f32 * round * 1.733, z), Quat::axis_angle(Vec3::UP, 0.0)));
            }
        }
        out
    }

    fn odds(&mut self) {
        for (shape, least, near) in [(CAP, 6, 1.5), (DIE, 5, 2.5), (BUTTON, 9, 3.0), (DIE, 3, 4.0), (CAP, 3, 4.5)] {
            let layers = least + self.pick(3);
            let group = self.stack(shape, layers);
            self.put(group, near);
        }
        for rows in [4, 3] {
            let group = self.bundle(rows);
            self.put(group, 4.8);
        }
        for _ in 0..90 {
            let shape = [CAP, CAP, PEG, PEG, PEG, BUTTON, BUTTON, DIE, DIE, STRAW][self.pick(10)];
            let turn = if shape != STRAW && self.pick(3) == 0 { Quat::axis_angle(X, PI) } else { Quat::axis_angle(Vec3::UP, 0.0) };
            let piece = Piece { order: 0.0, ..self.piece(shape, vec3(0.0, HALVES[shape].y, 0.0), turn) };
            self.put(vec![piece], REACH);
        }
    }

    fn make(&mut self) {
        let group = match self.pick(3) {
            0 => {
                let layers = 4 + self.pick(3);
                self.block(layers)
            }
            1 => {
                let layers = 4 + self.pick(2);
                self.wall(layers)
            }
            _ => self.stairs(4),
        };
        self.put(group, 2.2);
        for _ in 0..4 {
            let layers = 4 + self.pick(3);
            let group = self.tower(layers);
            self.put(group, 5.0);
        }
        let layers = 3 + self.pick(2);
        let group = self.fallen(layers);
        self.put(group, 4.5);
        let group = self.ramp();
        self.put(group, 4.8);
        let group = self.stairs(2);
        self.put(group, 4.8);
        for _ in 0..2 {
            let group = self.block(2);
            self.put(group, 5.0);
        }
        for _ in 0..90 {
            let group = self.loose();
            self.put(group, REACH);
        }
    }
}

#[derive(Default)]
pub struct Bricks {
    piles: Vec<Vec<Piece>>,
}

fn build(n: usize) -> Vec<Piece> {
    let mut maker = Maker { seed: n as u32 * 7919 + 11, spots: Vec::new(), pieces: Vec::new() };
    if n % 4 == 1 { maker.odds() } else { maker.make() }
    let mut pile = maker.pieces;
    pile.sort_by(|a, b| b.order.total_cmp(&a.order));
    for k in 0..pile.len() {
        let above = pile[..k].iter().filter(|p| p.group == pile[k].group && p.low > pile[k].low + 0.1).map(|p| p.goes + MELTS);
        pile[k].goes = above.fold(k as f32, f32::max);
    }
    pile
}

fn half_high(p: &Piece) -> f32 {
    let half = HALVES[p.shape];
    [X * half.x, Vec3::UP * half.y, Z * half.z].map(|v| p.turn.rotate(v).y.abs()).iter().sum()
}

fn ends(pile: &[Piece]) -> f32 {
    pile.iter().map(|p| p.goes).fold(0.0, f32::max) + MELTS
}

fn whole(end: f32, p: &Piece, left: f32) -> f32 {
    (1.0 - ((1.0 - left.clamp(0.0, 1.0)) * end - p.goes) / MELTS).clamp(0.0, 1.0)
}

fn kind(shape: usize) -> u32 {
    if shape < CAP { BRICK + shape as u32 } else { ODDS + (shape - CAP) as u32 }
}

impl Bricks {
    pub fn near(&self, n: usize, prize: bool, left: f32, from: Vec3) -> [Option<(Vec3, Vec3)>; 3] {
        if prize {
            let (_, tint, _, tall) = PRIZES[n % 2];
            let way = vec3(from.x, 0.0, from.z).normalize();
            let side = vec3(way.z, 0.0, -way.x);
            let high = (tall * left * 0.4).clamp(0.5, 3.0);
            return [0.0, 1.1, -1.1].map(|s| Some((way * 4.2 + side * s + vec3(0.0, high, 0.0), tint)));
        }
        let Some(pile) = self.piles.get(n) else { return [None; 3] };
        let end = ends(pile);
        let mut top: Vec<&Piece> = pile.iter().filter(|p| whole(end, p, left) > 0.0).take(16).collect();
        let far = |p: &Piece| (vec3(p.at.x, 0.0, p.at.z) - vec3(from.x, 0.0, from.z)).length();
        top.sort_by(|a, b| far(a).total_cmp(&far(b)));
        [0, 1, 2].map(|k| top.get(k).map(|p| (p.at, p.tint)))
    }

    pub fn draw(&mut self, n: usize, prize: bool, at: Vec3, left: f32, out: &mut Vec<Instance>) {
        if prize {
            let (kind, tint, yaw, tall) = PRIZES[n % 2];
            let gone = 1.0 - left.clamp(0.0, 1.0);
            let rotation = Quat::axis_angle(Vec3::UP, yaw);
            out.push(Instance { position: at - vec3(0.0, gone * tall, 0.0), scale: 1.0, rotation, tint, kind });
            if gone > 0.0 {
                out.push(Instance { position: at, scale: 5.0 + 3.0 * gone.sqrt(), rotation, tint: tint * 1.25, kind: POOL });
            }
            return;
        }
        while self.piles.len() <= n {
            self.piles.push(build(self.piles.len()));
        }
        let pile = &self.piles[n];
        let end = ends(pile);
        for p in pile {
            let size = whole(end, p, left);
            if size <= 0.0 {
                continue;
            }
            let place = vec3(p.at.x, p.low + (p.at.y - p.low) * size, p.at.z);
            out.push(Instance { position: at + place, scale: size, rotation: p.turn, tint: p.tint, kind: kind(p.shape) });
        }
    }
}

const LOST: usize = 120;

struct Stray {
    x: f32,
    z: f32,
    y: f32,
    yaw: f32,
    size: f32,
    turn: Quat,
    shape: usize,
    tint: Vec3,
}

impl Stray {
    fn shove(&mut self, x: f32, z: f32, room: f32) {
        let (dx, dz) = (self.x - x, self.z - z);
        let away = dx.hypot(dz);
        let room = room + self.size;
        if away < room {
            let (dx, dz) = if away > 0.01 { (dx / away, dz / away) } else { (1.0, 0.0) };
            let push = (room - away).min(0.6);
            self.x = (self.x + dx * push).clamp(3.0 - WIDE, WIDE - 3.0);
            self.z = (self.z + dz * push).clamp(3.0 - DEEP, DEEP - 3.0);
            self.yaw += push * if dx * dz > 0.0 { 0.7 } else { -0.7 };
        }
    }

    fn clear(&mut self, obstacle: &Obstacle) -> bool {
        let real = |v: i32| v as f32 / ONE as f32;
        let before = [self.x, self.z];
        match *obstacle {
            Obstacle::Circle { x, z, radius } => self.shove(real(x), real(z), real(radius) + 0.6),
            Obstacle::Rect { x, z, half_x, half_z, cos, sin } => {
                let (cos, sin) = (real(cos), real(sin));
                let (dx, dz) = (self.x - real(x), self.z - real(z));
                let (a, b) = (dx * cos - dz * sin, dx * sin + dz * cos);
                let (over_a, over_b) = (real(half_x) + self.size - a.abs(), real(half_z) + self.size - b.abs());
                if over_a > 0.0 && over_b > 0.0 {
                    let (a, b) = if over_a < over_b { (over_a.copysign(a), 0.0) } else { (0.0, over_b.copysign(b)) };
                    self.x += a * cos + b * sin;
                    self.z += b * cos - a * sin;
                }
            }
        }
        before != [self.x, self.z]
    }
}

#[derive(Default)]
pub struct Strays {
    list: Vec<Stray>,
    turn: usize,
}

impl Strays {
    pub fn forget(&mut self) {
        self.list.clear();
    }

    fn scatter(&mut self, obstacles: &[Obstacle]) {
        self.turn += 1;
        let mut maker = Maker { seed: self.turn as u32 * 5003 + 77, spots: Vec::new(), pieces: Vec::new() };
        while self.list.len() < LOST {
            let (x, z) = ((maker.roll() - 0.5) * (WIDE * 2.0 - 14.0), (maker.roll() - 0.5) * (DEEP * 2.0 - 14.0));
            for _ in 0..[1, 1, 1, 2, 3][maker.pick(5)] {
                let shape = [SINGLE, SINGLE, SINGLE, PAIR, PAIR, SQUARE, FLAT, LONG, ROOF, ROUND][maker.pick(10)];
                let p = maker.rest(shape);
                let mut stray = Stray { x: x + (maker.roll() - 0.5) * 9.0, z: z + (maker.roll() - 0.5) * 9.0, y: p.at.y, yaw: maker.roll() * 2.0 * PI, size: HALVES[shape].x, turn: p.turn, shape, tint: p.tint };
                if !obstacles.iter().any(|o| stray.clear(o)) && self.list.iter().all(|s| (s.x - stray.x).hypot(s.z - stray.z) > s.size + stray.size + 0.5) {
                    self.list.push(stray);
                }
            }
        }
    }

    pub fn update(&mut self, obstacles: &[Obstacle], walkers: impl Iterator<Item = ([f32; 2], f32)>) {
        if self.list.is_empty() {
            self.scatter(obstacles);
        }
        for ([x, z], room) in walkers {
            for s in &mut self.list {
                if (s.x - x).abs() < 6.0 {
                    s.shove(x, z, room);
                }
            }
        }
        for s in &mut self.list {
            for o in obstacles {
                s.clear(o);
            }
        }
    }

    pub fn draw(&self, out: &mut Vec<Instance>) {
        out.extend(self.list.iter().map(|s| Instance {
            position: vec3(s.x, s.y, s.z),
            scale: 1.0,
            rotation: (Quat::axis_angle(Vec3::UP, s.yaw) * s.turn).normalize(),
            tint: s.tint,
            kind: BRICK + s.shape as u32,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piles_stand_on_the_table() {
        for n in 0..40 {
            let pile = build(n);
            assert!((22..=110).contains(&pile.len()), "pile {n} has {}", pile.len());
            for p in &pile {
                let half = HALVES[p.shape];
                let low = (0..8).map(|c| {
                    let sign = |b: usize| if c >> b & 1 == 0 { -1.0 } else { 1.0 };
                    p.at.y + p.turn.rotate(half.times(vec3(sign(0), sign(1), sign(2)))).y
                });
                assert!(low.fold(f32::MAX, f32::min) > -0.02, "pile {n} sinks");
                assert!(p.at.x.hypot(p.at.z) < REACH);
            }
        }
    }

    #[test]
    fn the_top_goes_first() {
        for n in 0..40 {
            let pile = build(n);
            for (k, p) in pile.iter().enumerate() {
                for q in &pile[..k] {
                    let same = (p.at.x - q.at.x).hypot(p.at.z - q.at.z) < 0.2;
                    assert!(!same || q.at.y > p.at.y - 0.01 && p.goes >= q.goes + MELTS, "pile {n} loses a brick from below");
                }
            }
        }
    }

    #[test]
    fn piles_shrink_as_they_run_out() {
        for n in 0..40 {
            let pile = build(n);
            let end = ends(&pile);
            assert!(pile.iter().all(|p| whole(end, p, 1.0) == 1.0 && whole(end, p, 0.0) == 0.0));
            let things = |left| pile.iter().filter(|p| whole(end, p, left) > 0.0).map(|p| p.group).collect::<std::collections::BTreeSet<_>>().len();
            let (all, half, few, last) = (things(1.0), things(0.5), things(0.2), things(0.01));
            assert!(half * 3 <= all * 2 && few * 3 <= all && last > 0, "pile {n} has {all} things, then {half}, {few} and {last}");
            for left in 1..100 {
                let all = |left: i32| pile.iter().map(|p| whole(end, p, left as f32 / 100.0)).sum::<f32>();
                assert!(all(left + 1) - all(left) > 0.03, "pile {n} looks the same at {left}%");
                let some = pile.iter().filter(|p| (0.01..0.99).contains(&whole(end, p, left as f32 / 100.0))).count();
                assert!(some <= 24, "pile {n} has {some} melting at {left}%");
            }
            let mut bricks = Bricks { piles: vec![pile] };
            for left in 1..=100 {
                let left = left as f32 / 100.0;
                let mut out = Vec::new();
                bricks.draw(0, false, Vec3::ZERO, left, &mut out);
                assert!(!out.is_empty() && bricks.near(0, false, left, vec3(9.0, 0.0, 0.0))[0].is_some());
            }
        }
    }

    #[test]
    fn every_pile_is_different() {
        assert!((1..10).all(|n| build(n).len() != build(0).len() || build(n)[0].at.x != build(0)[0].at.x));
        assert!(build(3).len() == build(3).len());
    }

    #[test]
    fn lost_bricks_keep_out_of_turned_things() {
        for scene in [crate::scene::Scene::corners(), crate::scene::Scene::tabletop()] {
            let mut strays = Strays::default();
            for _ in 0..20 {
                strays.update(&scene.obstacles, std::iter::empty());
            }
            let inside = strays.list.iter().filter(|s| scene.obstacles.iter().any(|o| o.covers((s.x * ONE as f32) as i32, (s.z * ONE as f32) as i32, 0))).count();
            assert_eq!(inside, 0);
        }
    }

    #[test]
    fn lost_bricks_keep_out_of_the_way() {
        let wall = [Obstacle::Rect { x: 20 * ONE, z: 0, half_x: 10 * ONE, half_z: 4 * ONE, cos: ONE, sin: 0 }];
        let mut strays = Strays::default();
        strays.update(&wall, std::iter::empty());
        assert!(strays.list.len() >= LOST);
        let at = [strays.list[0].x, strays.list[0].z];
        for _ in 0..20 {
            strays.update(&wall, std::iter::once((at, 1.1)));
        }
        let s = &strays.list[0];
        assert!((s.x - at[0]).hypot(s.z - at[1]) > 1.0);
        for s in &strays.list {
            assert!(s.x.abs() < WIDE && s.z.abs() < DEEP);
            assert!((s.x - 20.0).abs() > 10.0 || s.z.abs() > 4.0);
        }
    }
}
