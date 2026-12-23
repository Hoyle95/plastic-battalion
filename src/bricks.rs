use crate::hoses::{COLORS, odd};
use crate::scene::{BRICK, Instance};
use kit::math::{Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI};

const UNIT: f32 = 0.9;
const TALL: f32 = 0.84;
const STUD: f32 = 0.2;
const REACH: f32 = 5.8;
const HALVES: [Vec3; 7] = [
    vec3(0.88, 0.42, 0.43),
    vec3(0.43, 0.42, 0.43),
    vec3(0.88, 0.42, 0.88),
    vec3(1.78, 0.42, 0.88),
    vec3(1.78, 0.14, 0.88),
    vec3(0.88, 0.42, 0.88),
    vec3(0.95, 0.42, 0.95),
];
const PAIR: usize = 0;
const SINGLE: usize = 1;
const SQUARE: usize = 2;
const LONG: usize = 3;
const FLAT: usize = 4;
const ROOF: usize = 5;
const ROUND: usize = 6;
const X: Vec3 = vec3(1.0, 0.0, 0.0);
const Z: Vec3 = vec3(0.0, 0.0, 1.0);

#[derive(Clone, Copy)]
struct Piece {
    at: Vec3,
    turn: Quat,
    scale: f32,
    shape: usize,
    tint: Vec3,
    order: f32,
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
        Piece { at, turn, scale: 1.0, shape, tint: COLORS[self.pick(COLORS.len())], order: at.y }
    }

    fn put(&mut self, group: Vec<Piece>, scale: f32, near: f32) {
        let half = group.iter().fold([0.0f32; 2], |most, p| {
            let h = HALVES[p.shape] + vec3(0.0, if p.turn.rotate(Vec3::UP).y.abs() < 0.8 { STUD } else { 0.0 }, 0.0);
            let (x, y, z) = (p.turn.rotate(X * h.x), p.turn.rotate(Vec3::UP * h.y), p.turn.rotate(Z * h.z));
            [most[0].max(p.at.x.abs() + x.x.abs() + y.x.abs() + z.x.abs()), most[1].max(p.at.z.abs() + x.z.abs() + y.z.abs() + z.z.abs())]
        });
        for _ in 0..60 {
            let (away, round) = (self.roll().sqrt() * near, self.roll() * 2.0 * PI);
            let yaw = self.roll() * 2.0 * PI;
            let spot = Spot { x: away * round.cos(), z: away * round.sin(), half: half.map(|h| h * scale + 0.04), yaw };
            if spot.reach() > REACH || self.spots.iter().any(|s| s.hits(&spot)) {
                continue;
            }
            let turn = Quat::axis_angle(Vec3::UP, yaw);
            let early = self.roll();
            for p in group {
                let at = turn.rotate(p.at * scale) + vec3(spot.x, 0.0, spot.z);
                self.pieces.push(Piece { at, turn: (turn * p.turn).normalize(), scale, order: p.order / TALL + early, ..p });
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
        let lean = 0.36f32;
        let (s, c) = lean.sin_cos();
        let under = -half.x * c + rise / lean.tan() + half.y * s;
        let long = [LONG, FLAT][self.pick(2)];
        let deep = HALVES[long].y;
        let mut out = vec![self.piece(PAIR, vec3(under + 0.45, TALL * 0.5, 0.0), Quat::axis_angle(Vec3::UP, FRAC_PI_2))];
        out.push(self.piece(long, vec3(0.0, half.x * s + deep * c, 0.0), Quat::axis_angle(Z, lean)));
        out
    }

    fn loose(&mut self) -> Vec<Piece> {
        let shape = [PAIR, PAIR, SINGLE, SQUARE, SQUARE, LONG, LONG, FLAT, ROOF, ROUND][self.pick(10)];
        let half = HALVES[shape];
        let (turn, y) = match self.pick(5) {
            0 | 1 => (Quat::axis_angle(Vec3::UP, 0.0), half.y),
            2 if shape != ROOF => (Quat::axis_angle(X, PI), half.y + STUD),
            3 if shape != ROUND => (Quat::axis_angle(X, FRAC_PI_2), half.z),
            _ if shape != ROUND => (Quat::axis_angle(Z, FRAC_PI_2), half.x),
            _ => (Quat::axis_angle(Vec3::UP, 0.0), half.y),
        };
        let mut out = vec![self.piece(shape, vec3(0.0, y, 0.0), turn)];
        out[0].order = 0.0;
        out
    }

    fn make(&mut self) {
        let (big, size) = (self.pick(3), 1.0 + 0.25 * self.roll());
        match big {
            0 => {
                let layers = 4 + self.pick(3);
                let group = self.block(layers);
                self.put(group, size, 2.4);
            }
            1 => {
                let layers = 4 + self.pick(2);
                let group = self.wall(layers);
                self.put(group, size * 0.9, 2.4);
            }
            _ => {
                let group = self.stairs(4);
                self.put(group, size * 0.9, 2.4);
            }
        }
        for _ in 0..3 {
            let (layers, size) = (4 + self.pick(3), 1.0 + 0.4 * self.roll());
            let group = self.tower(layers);
            self.put(group, size, 5.0);
        }
        let layers = 3 + self.pick(2);
        let (group, size) = (self.fallen(layers), 0.9 + 0.5 * self.roll());
        self.put(group, size, 4.5);
        let (group, size) = (self.ramp(), 0.9 + 0.5 * self.roll());
        self.put(group, size, 4.8);
        let (group, size) = (self.stairs(2), 0.9 + 0.4 * self.roll());
        self.put(group, size, 4.8);
        for _ in 0..2 {
            let (group, size) = (self.block(2), 0.7 + 0.4 * self.roll());
            self.put(group, size, 5.0);
        }
        for k in 0..90 {
            let group = self.loose();
            let size = if k < 14 { 1.0 + 0.8 * self.roll() } else { 0.6 + 0.6 * self.roll() };
            self.put(group, size, REACH);
        }
        self.pieces.sort_by(|a, b| a.order.total_cmp(&b.order));
    }
}

#[derive(Default)]
pub struct Bricks {
    piles: Vec<Vec<Piece>>,
}

fn build(n: usize) -> Vec<Piece> {
    let mut maker = Maker { seed: n as u32 * 7919 + 11, spots: Vec::new(), pieces: Vec::new() };
    maker.make();
    maker.pieces
}

impl Bricks {
    pub fn draw(&mut self, n: usize, at: Vec3, left: f32, out: &mut Vec<Instance>) {
        while self.piles.len() <= n {
            self.piles.push(build(self.piles.len()));
        }
        let pile = &self.piles[n];
        let count = pile.len() as f32 * left.clamp(0.0, 1.0);
        for (k, p) in pile.iter().enumerate().take(count.ceil() as usize) {
            let size = ((count - k as f32) * 6.0).min(1.0);
            let place = vec3(p.at.x, p.at.y * size, p.at.z);
            out.push(Instance { position: at + place, scale: p.scale * size, rotation: p.turn, tint: p.tint, kind: BRICK + p.shape as u32 });
        }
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
                    p.at.y + p.turn.rotate(half.times(vec3(sign(0), sign(1), sign(2)))).y * p.scale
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
                    let same = (p.at.x - q.at.x).hypot(p.at.z - q.at.z) < 0.2 && p.scale == q.scale;
                    assert!(!same || q.at.y < p.at.y + 0.01, "pile {n} loses a brick from below");
                }
            }
        }
    }

    #[test]
    fn every_pile_is_different() {
        assert!((1..10).all(|n| build(n).len() != build(0).len() || build(n)[0].at.x != build(0)[0].at.x));
        assert!(build(3).len() == build(3).len());
    }
}
