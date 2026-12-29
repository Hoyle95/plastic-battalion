use crate::mesher;
use kit::math::{Vec3, vec3};
use kit::mesh::{Vertex, encode_normal};
use std::f32::consts::{PI, TAU};

const FLOOR: f32 = -75.0;
const CEILING: f32 = 300.0;
const DADO: f32 = 20.0;
const LEFT: f32 = -450.0;
const RIGHT: f32 = 450.0;
const BACK: f32 = -400.0;
const FRONT: f32 = 440.0;
const PANE: [f32; 4] = [-21.5, 278.5, -184.8, -4.8];
const DEEP: f32 = 16.0;
const EXTENT: f32 = 480.0;
const SUN: Vec3 = vec3(-0.85, 0.42, -0.31);
const SUN_COLOR: Vec3 = vec3(9.6, 7.3, 4.9);
const SKY: Vec3 = vec3(20.0, 22.0, 26.0);
const FILL: Vec3 = vec3(0.62, 0.58, 0.54);
const BRIGHTEST: f32 = 8.0;
const LAMPS: [(Vec3, f32); 2] = [(vec3(212.0, 48.0, -376.0), 9000.0), (vec3(408.0, 92.0, 398.0), 15000.0)];
const LAMP_COLOR: Vec3 = vec3(1.0, 0.62, 0.3);
const LEG: [f32; 2] = [152.0, 101.3];
const UP: Vec3 = Vec3::UP;

const PLAIN: u8 = 0;
const BOARDS: u8 = 1;
const RUG: u8 = 2;
const PAPER: u8 = 3;
const OUTSIDE: u8 = 4;
const WOOD: u8 = 5;
const GLOW: u8 = 6;
const PICTURE: u8 = 7;
const PANEL: u8 = 8;

const CREAM: [u8; 3] = [226, 218, 200];
const WHITE: [u8; 3] = [236, 232, 222];
const OAK: [u8; 3] = [150, 100, 58];
const WALNUT: [u8; 3] = [104, 66, 40];
const PINE: [u8; 3] = [190, 142, 90];
const SOFA: [u8; 3] = [48, 92, 88];
const CUSHION: [u8; 3] = [204, 146, 56];
const CURTAIN: [u8; 3] = [188, 112, 54];
const BRASS: [u8; 3] = [186, 146, 72];
const BOOKS: [[u8; 3]; 8] = [[150, 44, 36], [36, 72, 112], [44, 98, 62], [196, 142, 48], [204, 192, 164], [96, 46, 84], [60, 58, 62], [176, 92, 48]];

#[derive(Clone, Copy)]
struct Point {
    at: Vec3,
    normal: Vec3,
    sample: Vec3,
    color: [u8; 3],
    kind: u8,
    uv: [f32; 2],
}

struct Solid {
    low: Vec3,
    high: Vec3,
    color: Vec3,
}

struct House {
    points: Vec<Point>,
    faces: Vec<[u32; 3]>,
    solids: Vec<Solid>,
    chance: u32,
}

fn linear(c: [u8; 3]) -> Vec3 {
    let f = |v: u8| (v as f32 / 255.0).powf(2.2);
    vec3(f(c[0]), f(c[1]), f(c[2]))
}

impl House {
    fn random(&mut self) -> f32 {
        self.chance = self.chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.chance >> 8) as f32 / 16_777_216.0
    }

    fn face(&mut self, from: Vec3, u: Vec3, v: Vec3, normal: Vec3, cell: f32, color: [u8; 3], kind: u8) {
        let count = |edge: Vec3| (edge.length() / cell).ceil().clamp(1.0, 120.0) as u32;
        let (wide, tall) = (count(u), count(v));
        let first = self.points.len() as u32;
        let middle = from + (u + v) * 0.5;
        for j in 0..=tall {
            for i in 0..=wide {
                let uv = [i as f32 / wide as f32, j as f32 / tall as f32];
                let at = from + u * uv[0] + v * uv[1];
                let inward = middle - at;
                let sample = at + normal * 0.6 + inward * (1.5 / inward.length().max(3.0));
                self.points.push(Point { at, normal, sample, color, kind, uv });
            }
        }
        let right = u.cross(v).dot(normal) > 0.0;
        for j in 0..tall {
            for i in 0..wide {
                let a = first + i + j * (wide + 1);
                let (b, c, d) = (a + 1, a + wide + 1, a + wide + 2);
                self.faces.extend(if right { [[a, b, d], [a, d, c]] } else { [[a, d, b], [a, c, d]] });
            }
        }
    }

    fn sides(&mut self, low: Vec3, high: Vec3, color: [u8; 3], kind: u8, cell: f32) {
        let size = high - low;
        let (x, y, z) = (vec3(size.x, 0.0, 0.0), vec3(0.0, size.y, 0.0), vec3(0.0, 0.0, size.z));
        let (east, south) = (vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0));
        let faces = [
            (low.x > LEFT + 0.1, low, z, y, -east),
            (high.x < RIGHT - 0.1, low + x, z, y, east),
            (low.z > BACK + 0.1, low, x, y, -south),
            (high.z < FRONT - 0.1, low + z, x, y, south),
            (low.y > FLOOR + 0.1, low, x, z, -UP),
            (high.y < CEILING - 0.1, low + y, x, z, UP),
        ];
        for (_, from, u, v, normal) in faces.into_iter().filter(|f| f.0) {
            self.face(from, u, v, normal, cell, color, kind);
        }
    }

    fn block(&mut self, low: [f32; 3], high: [f32; 3], color: [u8; 3], kind: u8) {
        let (low, high) = (vec3(low[0], low[1], low[2]), vec3(high[0], high[1], high[2]));
        self.sides(low, high, color, kind, 22.0);
        self.solids.push(Solid { low, high, color: linear(color) });
    }

    fn trim(&mut self, low: [f32; 3], high: [f32; 3], color: [u8; 3], kind: u8) {
        self.sides(vec3(low[0], low[1], low[2]), vec3(high[0], high[1], high[2]), color, kind, 45.0);
    }

    fn lathe(&mut self, middle: [f32; 3], profile: &[[f32; 2]], sides: u32, color: [u8; 3], kind: u8) {
        let first = self.points.len() as u32;
        let middle = vec3(middle[0], middle[1], middle[2]);
        for (n, [r, y]) in profile.iter().enumerate() {
            let (a, b) = (profile[n.saturating_sub(1)], profile[(n + 1).min(profile.len() - 1)]);
            for s in 0..=sides {
                let (sin, cos) = (s as f32 / sides as f32 * TAU).sin_cos();
                let normal = vec3(cos * (b[1] - a[1]), a[0] - b[0], sin * (b[1] - a[1])).normalize();
                let at = middle + vec3(cos * r, *y, sin * r);
                self.points.push(Point { at, normal, sample: at + normal * 0.6, color, kind, uv: [s as f32 / sides as f32, 0.5] });
            }
        }
        for n in 0..profile.len() as u32 - 1 {
            for s in 0..sides {
                let a = first + n * (sides + 1) + s;
                let c = a + sides + 1;
                self.faces.extend([[a, c, a + 1], [a + 1, c, c + 1]]);
            }
        }
    }

    fn ball(&mut self, middle: [f32; 3], r: f32, color: [u8; 3]) {
        let profile: Vec<[f32; 2]> = (0..=8).map(|n| (n as f32 / 8.0 * PI).sin_cos()).map(|(s, c)| [s * r, -c * r]).collect();
        self.lathe(middle, &profile, 14, color, PLAIN);
    }

    fn leaf(&mut self, from: Vec3, turn: f32, long: f32, rise: f32, color: [u8; 3]) {
        let along = vec3(turn.cos(), 0.0, turn.sin());
        let across = vec3(-turn.sin(), 0.0, turn.cos()) * (long * 0.16);
        let spine = [from, from + along * (long * 0.45) + UP * rise, from + along * long + UP * (rise * 0.55)];
        for flip in [1.0, -1.0] {
            let first = self.points.len() as u32;
            let normal = (UP - along * 0.3).normalize() * flip;
            for at in [spine[0], spine[1] + across, spine[1] - across, spine[2]] {
                self.points.push(Point { at, normal, sample: at + normal, color, kind: PLAIN, uv: [0.5; 2] });
            }
            let turned = (spine[1] + across - spine[0]).cross(spine[1] - across - spine[0]).dot(normal) > 0.0;
            for [a, b, c] in [[0, 1, 2], [1, 3, 2]] {
                self.faces.push(if turned { [first + a, first + b, first + c] } else { [first + a, first + c, first + b] });
            }
        }
    }

    fn wall(&mut self, from: Vec3, along: Vec3, normal: Vec3, cuts: &[f32], levels: &[f32], hole: impl Fn(f32, f32) -> bool) {
        for a in cuts.windows(2) {
            for y in levels.windows(2) {
                if hole((a[0] + a[1]) * 0.5, (y[0] + y[1]) * 0.5) {
                    continue;
                }
                let start = from + along * a[0] + UP * y[0];
                let (color, kind) = if y[1] > DADO + 0.1 { ([150, 184, 200], PAPER) } else { (CREAM, PANEL) };
                self.face(start, along * (a[1] - a[0]), UP * (y[1] - y[0]), normal, 20.0, color, kind);
            }
        }
    }

    fn shell(&mut self) {
        let (east, south) = (vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0));
        let (wide, deep) = (RIGHT - LEFT, FRONT - BACK);
        self.face(vec3(LEFT, FLOOR, BACK), east * wide, south * deep, UP, 10.0, [158, 108, 66], BOARDS);
        self.face(vec3(LEFT, CEILING, BACK), east * wide, south * deep, -UP, 45.0, WHITE, PLAIN);
        let levels = [FLOOR, DADO, CEILING];
        let never = |_: f32, _: f32| false;
        self.wall(vec3(0.0, 0.0, BACK), east, south, &[LEFT, RIGHT], &levels, never);
        self.wall(vec3(0.0, 0.0, FRONT), east, -south, &[LEFT, RIGHT], &levels, never);
        self.wall(vec3(RIGHT, 0.0, 0.0), south, -east, &[BACK, FRONT], &levels, never);
        let [low, high, near, far] = PANE;
        let pane = |z: f32, y: f32| y > low && y < high && z > near && z < far;
        self.wall(vec3(LEFT, 0.0, 0.0), south, east, &[BACK, near, far, FRONT], &[FLOOR, low, DADO, high, CEILING], pane);

        for (a, b) in [([LEFT, BACK], [RIGHT, BACK + 2.0]), ([LEFT, FRONT - 2.0], [RIGHT, FRONT]), ([LEFT, BACK], [LEFT + 2.0, FRONT]), ([RIGHT - 2.0, BACK], [RIGHT, FRONT])] {
            self.trim([a[0], FLOOR, a[1]], [b[0], FLOOR + 14.0, b[1]], WHITE, PLAIN);
        }
        for (a, b) in [([LEFT, BACK], [RIGHT, BACK + 9.0]), ([LEFT, FRONT - 9.0], [RIGHT, FRONT]), ([LEFT, BACK], [LEFT + 9.0, FRONT]), ([RIGHT - 9.0, BACK], [RIGHT, FRONT])] {
            self.trim([a[0], CEILING - 9.0, a[1]], [b[0], CEILING, b[1]], WHITE, PLAIN);
        }
        let rail = [DADO - 2.5, DADO + 2.5];
        self.trim([LEFT, rail[0], BACK], [RIGHT, rail[1], BACK + 3.5], WHITE, PLAIN);
        self.trim([LEFT, rail[0], FRONT - 3.5], [RIGHT, rail[1], FRONT], WHITE, PLAIN);
        for (a, b) in [(BACK, near - 9.0), (far + 9.0, FRONT)] {
            self.trim([LEFT, rail[0], a], [LEFT + 3.5, rail[1], b], WHITE, PLAIN);
        }
        for (a, b) in [(BACK, 141.0), (249.0, FRONT)] {
            self.trim([RIGHT - 3.5, rail[0], a], [RIGHT, rail[1], b], WHITE, PLAIN);
        }
        self.block([-255.0, FLOOR, -195.0], [255.0, FLOOR + 1.2, 195.0], [116, 44, 38], RUG);
    }

    fn window(&mut self) {
        let [low, high, near, far] = PANE;
        let (east, south) = (vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0));
        let out = LEFT - DEEP;
        let (wide, tall) = (south * (far - near), UP * (high - low));
        self.face(vec3(out, low, near), wide, tall, east, 60.0, WHITE, OUTSIDE);
        self.face(vec3(out, low, near), east * DEEP, tall, south, 45.0, WHITE, PLAIN);
        self.face(vec3(out, low, far), east * DEEP, tall, -south, 45.0, WHITE, PLAIN);
        self.face(vec3(out, low, near), east * DEEP, wide, UP, 45.0, WHITE, PLAIN);
        self.face(vec3(out, high, near), east * DEEP, wide, -UP, 45.0, WHITE, PLAIN);
        for n in 0..=4 {
            let z = near + (far - near) * n as f32 / 4.0;
            self.trim([out + 3.0, low, z - 2.5], [out + 8.0, high, z + 2.5], WHITE, PLAIN);
        }
        for n in 0..=6 {
            let y = low + (high - low) * n as f32 / 6.0;
            self.trim([out + 3.5, y - 2.5, near], [out + 7.5, y + 2.5, far], WHITE, PLAIN);
        }
        self.trim([LEFT, low - 6.0, near - 12.0], [LEFT + 9.0, low, far + 12.0], WHITE, PLAIN);
        self.trim([LEFT, low, near - 9.0], [LEFT + 3.0, high + 8.0, near], WHITE, PLAIN);
        self.trim([LEFT, low, far], [LEFT + 3.0, high + 8.0, far + 9.0], WHITE, PLAIN);
        self.trim([LEFT, high, near - 9.0], [LEFT + 3.0, high + 8.0, far + 9.0], WHITE, PLAIN);
        self.trim([LEFT + 11.0, 287.0, near - 72.0], [LEFT + 14.0, 290.0, far + 72.0], BRASS, PLAIN);
        for start in [near - 66.0, far + 6.0] {
            for n in 0..10 {
                let z = start + n as f32 * 6.0;
                let fold = if n % 2 == 0 { 0.0 } else { 5.0 };
                self.trim([LEFT + 5.0, FLOOR + 3.0, z], [LEFT + 12.0 + fold, 287.0, z + 6.0], CURTAIN, PLAIN);
            }
            self.solids.push(Solid { low: vec3(LEFT, FLOOR, start), high: vec3(LEFT + 14.0, 287.0, start + 60.0), color: linear(CURTAIN) });
        }
        self.block([LEFT, FLOOR + 10.0, -160.0], [LEFT + 6.0, low - 14.0, -30.0], WHITE, PLAIN);
        for n in 0..16 {
            let z = -158.0 + n as f32 * 8.0;
            self.trim([LEFT + 6.0, FLOOR + 12.0, z], [LEFT + 10.0, low - 16.0, z + 5.0], WHITE, PLAIN);
        }
    }

    fn books(&mut self, from: f32, to: f32, y: f32, tall: f32, front: f32) {
        let mut x = from;
        while x < to {
            let wide = 2.6 + self.random() * 3.4;
            if x + wide > to {
                break;
            }
            if self.random() < 0.05 {
                x += 5.0 + self.random() * 9.0;
                continue;
            }
            let high = tall * (0.62 + self.random() * 0.3);
            let color = BOOKS[(self.random() * 7.99) as usize].map(|c| (c as f32 * (0.8 + 0.2 * ((x * 1.7).sin() + 1.0) * 0.5)) as u8);
            let back = self.random() * 5.0;
            self.sides(vec3(x, y, front - 24.0), vec3(x + wide - 0.25, y + high, front - 4.0 - back), color, PLAIN, 60.0);
            x += wide;
        }
    }

    fn bookcase(&mut self) {
        let (left, right, front) = (-200.0, 120.0, BACK + 34.0);
        let levels = [-5.0, 31.0, 67.0, 101.0, 135.0, 167.0];
        self.block([left, FLOOR, BACK], [right, -5.0, front + 6.0], OAK, WOOD);
        for n in 0..8 {
            let x = left + n as f32 * 40.0;
            self.trim([x + 2.0, FLOOR + 10.0, front + 6.0], [x + 38.0, -9.0, front + 8.0], [164, 112, 66], WOOD);
            let knob = if n % 2 == 0 { x + 33.0 } else { x + 7.0 };
            self.trim([knob - 1.2, -32.0, front + 8.0], [knob + 1.2, -29.5, front + 10.5], BRASS, PLAIN);
        }
        self.block([left, -5.0, BACK], [right, 170.0, BACK + 3.0], WALNUT, WOOD);
        for n in 0..=4 {
            let x = left + n as f32 * 80.0;
            self.block([x - 1.8, -5.0, BACK], [x + 1.8, 170.0, front], OAK, WOOD);
        }
        for y in levels {
            self.block([left, y, BACK], [right, y + 3.0, front], OAK, WOOD);
        }
        self.trim([left - 5.0, 170.0, BACK], [right + 5.0, 176.0, front + 5.0], OAK, WOOD);
        for (row, pair) in levels.windows(2).enumerate() {
            for bay in 0..4 {
                let from = left + bay as f32 * 80.0 + 2.5;
                let base = pair[0] + 3.0;
                match (row, bay) {
                    (1, 2) => {
                        self.ball([from + 18.0, base + 11.0, front - 14.0], 11.0, [186, 52, 40]);
                        self.trim([from + 38.0, base, front - 26.0], [from + 68.0, base + 18.0, front - 4.0], [58, 104, 140], PLAIN);
                    }
                    (2, 0) => {
                        self.books(from, from + 40.0, base, pair[1] - base, front);
                        self.lathe([from + 58.0, base, front - 14.0], &[[0.0, 0.0], [7.0, 0.0], [9.0, 8.0], [5.0, 18.0], [6.0, 23.0], [0.0, 23.0]], 14, [214, 206, 188], PLAIN);
                    }
                    (3, 3) => {
                        for (n, color) in [[196, 60, 44], [230, 178, 52], [50, 112, 168], [62, 138, 82]].into_iter().enumerate() {
                            let x = from + 8.0 + n as f32 * 15.0;
                            self.trim([x, base, front - 20.0], [x + 11.0, base + 11.0, front - 9.0], color, PLAIN);
                        }
                    }
                    _ => self.books(from, from + 75.0, base, pair[1] - base, front),
                }
            }
        }
    }

    fn picture(&mut self, low: [f32; 3], high: [f32; 3], normal: Vec3, frame: [u8; 3], color: [u8; 3]) {
        self.trim(low, high, frame, WOOD);
        let (low, high) = (vec3(low[0], low[1], low[2]), vec3(high[0], high[1], high[2]));
        let along = UP.cross(normal);
        let size = high - low;
        let wide = along.abs().dot(size);
        let middle = (low + high) * 0.5 + normal * (normal.abs().dot(size) * 0.5 + 0.3);
        let (u, v) = (along * (wide - 9.0), UP * (size.y - 9.0));
        self.face(middle - (u + v) * 0.5, u, v, normal, 60.0, color, PICTURE);
    }

    fn sideboard(&mut self) {
        let front = BACK + 42.0;
        self.block([165.0, FLOOR + 12.0, BACK], [335.0, 5.0, front], WALNUT, WOOD);
        self.trim([161.0, 5.0, BACK], [339.0, 9.0, front + 3.0], WALNUT, WOOD);
        for x in [170.0, 322.0] {
            self.trim([x, FLOOR, front - 12.0], [x + 7.0, FLOOR + 12.0, front - 5.0], WALNUT, WOOD);
        }
        for n in 0..3 {
            let x = 168.0 + n as f32 * 55.0;
            for (a, b) in [(-20.0, 2.0), (-60.0, -23.0)] {
                self.trim([x, a, front], [x + 53.0, b, front + 1.8], [122, 78, 48], WOOD);
                self.trim([x + 24.0, (a + b) * 0.5 - 1.0, front + 1.8], [x + 30.0, (a + b) * 0.5 + 1.0, front + 4.0], BRASS, PLAIN);
            }
        }
        self.lathe([212.0, 9.0, BACK + 24.0], &[[0.0, 0.0], [9.0, 0.0], [9.0, 2.0], [4.0, 5.0], [9.0, 14.0], [7.0, 22.0], [1.5, 26.0], [1.5, 34.0]], 16, [52, 104, 122], PLAIN);
        self.lathe([212.0, 34.0, BACK + 24.0], &[[17.0, 0.0], [11.0, 26.0]], 20, [250, 214, 150], GLOW);
        self.lathe([285.0, 9.0, BACK + 22.0], &[[0.0, 0.0], [8.0, 0.0], [7.0, 2.0], [1.4, 3.0], [1.4, 9.0]], 14, BRASS, PLAIN);
        self.ball([285.0, 31.0, BACK + 22.0], 14.0, [58, 116, 150]);
        self.books(302.0, 330.0, 9.0, 26.0, BACK + 34.0);
        let south = vec3(0.0, 0.0, 1.0);
        self.picture([222.0, 92.0, BACK], [318.0, 160.0, BACK + 3.0], south, WALNUT, [214, 178, 120]);
        self.picture([-330.0, 70.0, BACK], [-250.0, 170.0, BACK + 3.0], south, BRASS, [150, 190, 206]);
    }

    fn plant(&mut self, x: f32, z: f32) {
        self.lathe([x, FLOOR, z], &[[0.0, 0.0], [15.0, 0.0], [20.0, 34.0], [22.0, 34.0], [22.0, 38.0], [19.0, 38.0], [18.0, 34.0], [0.0, 34.0]], 18, [190, 98, 62], PLAIN);
        self.solids.push(Solid { low: vec3(x - 17.0, FLOOR, z - 17.0), high: vec3(x + 17.0, FLOOR + 36.0, z + 17.0), color: linear([190, 98, 62]) });
        self.lathe([x, FLOOR + 34.0, z], &[[2.4, 0.0], [1.8, 60.0], [1.0, 100.0]], 8, [96, 74, 46], PLAIN);
        for n in 0..26 {
            let turn = n as f32 * 2.399_963;
            let up = 34.0 + n as f32 * 3.0;
            let long = 44.0 - n as f32 * 0.7 + self.random() * 8.0;
            let shade = 0.8 + self.random() * 0.3;
            let color = [58.0, 116.0, 58.0].map(|c: f32| (c * shade) as u8);
            self.leaf(vec3(x, FLOOR + 34.0 + up, z), turn, long.min(40.0), 14.0 + n as f32 * 0.5, color);
        }
    }

    fn right_side(&mut self) {
        let west = vec3(-1.0, 0.0, 0.0);
        self.trim([RIGHT - 5.0, FLOOR, 141.0], [RIGHT, 139.0, 150.0], WHITE, PLAIN);
        self.trim([RIGHT - 5.0, FLOOR, 240.0], [RIGHT, 139.0, 249.0], WHITE, PLAIN);
        self.trim([RIGHT - 5.0, 130.0, 141.0], [RIGHT, 139.0, 249.0], WHITE, PLAIN);
        self.trim([RIGHT - 3.0, FLOOR, 150.0], [RIGHT, 130.0, 240.0], [206, 200, 186], PLAIN);
        for (y0, y1) in [(-62.0, 10.0), (26.0, 118.0)] {
            for z in [160.0, 200.0] {
                self.trim([RIGHT - 4.6, y0, z], [RIGHT - 3.0, y1, z + 30.0], WHITE, PLAIN);
            }
        }
        self.ball([RIGHT - 8.0, 18.0, 156.0], 3.4, BRASS);

        let (front, from, to) = (RIGHT - 40.0, -210.0, 70.0);
        self.block([RIGHT - 3.0, FLOOR, from], [RIGHT, 5.0, to], PINE, WOOD);
        for y in [FLOOR, -36.0, 3.0] {
            self.block([front, y, from], [RIGHT, y + 3.0, to], PINE, WOOD);
        }
        for n in 0..=5 {
            let z = from + n as f32 * 55.4;
            self.block([front, FLOOR, z], [RIGHT, 5.0, z + 3.0], PINE, WOOD);
        }
        let bins = [[196, 66, 48], [232, 180, 60], [54, 116, 168], [70, 142, 90], [226, 214, 188]];
        for row in 0..2 {
            for n in 0..5 {
                if (row, n) == (1, 1) || (row, n) == (0, 3) {
                    continue;
                }
                let (z, y) = (from + n as f32 * 55.4 + 6.0, [FLOOR + 3.0, -33.0][row]);
                self.trim([front + 3.0, y, z], [RIGHT - 5.0, y + 29.0, z + 46.0], bins[(n + row * 2) % 5], PLAIN);
                self.trim([front + 2.0, y + 18.0, z + 17.0], [front + 3.0, y + 22.0, z + 29.0], WHITE, PLAIN);
            }
        }
        self.ball([front + 20.0, -21.0, from + 85.0], 12.0, [226, 120, 46]);
        for (n, color) in [[54, 116, 168], [196, 66, 48], [232, 180, 60]].into_iter().enumerate() {
            let shift = n as f32 * 1.6;
            self.trim([front + 10.0 + shift, 6.0 + n as f32 * 13.0, -150.0 - shift], [front + 23.0 + shift, 19.0 + n as f32 * 13.0, -137.0 - shift], color, PLAIN);
        }
        self.trim([front + 8.0, 6.0, -60.0], [front + 26.0, 20.0, -14.0], [70, 142, 90], PLAIN);
        self.trim([front + 8.0, 20.0, -48.0], [front + 26.0, 33.0, -28.0], [226, 214, 188], PLAIN);
        self.ball([front + 18.0, 19.0, 34.0], 13.0, [150, 60, 110]);
        self.picture([RIGHT - 3.0, 62.0, -126.0], [RIGHT, 172.0, -46.0], west, OAK, [226, 128, 70]);
        self.picture([RIGHT - 3.0, 86.0, -24.0], [RIGHT, 150.0, 30.0], west, WHITE, [120, 176, 160]);
    }

    fn seat(&mut self, x: [f32; 2], z: [f32; 2], places: usize, color: [u8; 3]) {
        let light = color.map(|c| (c as f32 * 1.14).min(255.0) as u8);
        self.block([x[0] + 4.0, FLOOR + 8.0, z[0] + 4.0], [x[1] - 4.0, FLOOR + 26.0, z[1]], color, PLAIN);
        self.block([x[0] + 14.0, FLOOR + 26.0, z[1] - 24.0], [x[1] - 14.0, FLOOR + 84.0, z[1]], color, PLAIN);
        for side in [x[0], x[1] - 17.0] {
            self.block([side, FLOOR + 8.0, z[0] + 2.0], [side + 17.0, FLOOR + 60.0, z[1]], color, PLAIN);
            self.trim([side + 5.0, FLOOR, z[0] + 8.0], [side + 11.0, FLOOR + 8.0, z[0] + 14.0], WALNUT, WOOD);
        }
        let wide = (x[1] - x[0] - 36.0) / places as f32;
        for n in 0..places {
            let from = x[0] + 18.0 + n as f32 * wide;
            self.trim([from + 0.7, FLOOR + 26.0, z[0]], [from + wide - 0.7, FLOOR + 43.0, z[1] - 24.0], light, PLAIN);
            self.trim([from + 1.5, FLOOR + 43.0, z[1] - 36.0], [from + wide - 1.5, FLOOR + 78.0, z[1] - 24.0], light, PLAIN);
        }
    }

    fn front_side(&mut self) {
        let north = vec3(0.0, 0.0, -1.0);
        self.seat([-125.0, 115.0], [352.0, FRONT], 3, SOFA);
        self.trim([-104.0, FLOOR + 44.0, 392.0], [-68.0, FLOOR + 78.0, 403.0], CUSHION, PLAIN);
        self.trim([62.0, FLOOR + 44.0, 392.0], [96.0, FLOOR + 76.0, 403.0], [176, 62, 46], PLAIN);
        self.picture([-120.0, 74.0, FRONT - 3.0], [-52.0, 152.0, FRONT], north, WALNUT, [132, 172, 196]);
        self.picture([-36.0, 74.0, FRONT - 3.0], [32.0, 152.0, FRONT], north, WALNUT, [226, 186, 110]);
        self.picture([48.0, 74.0, FRONT - 3.0], [116.0, 152.0, FRONT], north, WALNUT, [196, 128, 110]);
        self.block([-340.0, FLOOR, 398.0], [-190.0, -14.0, FRONT], PINE, WOOD);
        for n in 0..3 {
            let x = -338.0 + n as f32 * 49.5;
            self.trim([x, FLOOR + 6.0, 396.5], [x + 47.0, -18.0, 398.0], [204, 156, 102], WOOD);
        }
        self.trim([-300.0, -14.0, 404.0], [-250.0, 4.0, 432.0], WALNUT, WOOD);
        self.lathe([-215.0, -14.0, 418.0], &[[0.0, 0.0], [6.0, 0.0], [10.0, 12.0], [4.0, 26.0], [5.0, 30.0], [0.0, 30.0]], 14, [54, 110, 130], PLAIN);
        self.block([170.0, FLOOR, 384.0], [270.0, FLOOR + 46.0, FRONT], PINE, WOOD);
        self.trim([167.0, FLOOR + 46.0, 381.0], [273.0, FLOOR + 51.0, FRONT], [204, 156, 102], WOOD);
        self.lathe([408.0, FLOOR, 398.0], &[[0.0, 0.0], [16.0, 0.0], [16.0, 3.0], [1.4, 4.0], [1.4, 152.0]], 18, BRASS, PLAIN);
        self.lathe([408.0, 74.0, 398.0], &[[26.0, 0.0], [17.0, 34.0]], 22, [250, 214, 150], GLOW);
    }

    fn table(&mut self) {
        let wood = linear([198, 142, 88]);
        let mut solid = |low: [f32; 3], high: [f32; 3]| self.solids.push(Solid { low: vec3(low[0], low[1], low[2]), high: vec3(high[0], high[1], high[2]), color: wood });
        solid([-168.0, -4.0, -114.0], [168.0, 0.0, 114.0]);
        solid([-LEG[0], -17.0, -LEG[1]], [LEG[0], -4.0, LEG[1]]);
        for x in [-LEG[0], LEG[0]] {
            for z in [-LEG[1], LEG[1]] {
                solid([x - 5.0, FLOOR, z - 5.0], [x + 5.0, -4.0, z + 5.0]);
            }
        }
    }

    fn strike(&self, from: Vec3, way: Vec3) -> Vec3 {
        let part = |o: f32, w: f32| if w.abs() < 1e-6 { f32::INFINITY } else { o / w };
        let shell = [
            part(if way.x > 0.0 { RIGHT } else { LEFT } - from.x, way.x),
            part(if way.y > 0.0 { CEILING } else { FLOOR } - from.y, way.y),
            part(if way.z > 0.0 { FRONT } else { BACK } - from.z, way.z),
        ];
        let mut near = shell[0].min(shell[1]).min(shell[2]).max(0.0);
        let mut normal = UP;
        let at = from + way * near;
        let mut color = if near == shell[1] {
            normal = if way.y > 0.0 { -UP } else { UP };
            let rug = at.x.abs() < 255.0 && at.z.abs() < 195.0;
            linear(if way.y > 0.0 { WHITE } else if rug { [116, 44, 38] } else { [158, 108, 66] })
        } else {
            normal.y = 0.0;
            if near == shell[0] && way.x < 0.0 && open(at.y, at.z) {
                return Vec3::ZERO;
            }
            linear(if at.y > DADO { [150, 184, 200] } else { CREAM })
        };
        for s in &self.solids {
            let (mut enter, mut leave, mut side) = (0.0f32, near, None);
            for (o, w, low, high, axis) in [
                (from.x, way.x, s.low.x, s.high.x, vec3(1.0, 0.0, 0.0)),
                (from.y, way.y, s.low.y, s.high.y, UP),
                (from.z, way.z, s.low.z, s.high.z, vec3(0.0, 0.0, 1.0)),
            ] {
                let (a, b) = (part(low - o, w), part(high - o, w));
                if w.abs() < 1e-6 {
                    if o < low || o > high {
                        leave = -1.0;
                    }
                    continue;
                }
                if a.min(b) > enter {
                    enter = a.min(b);
                    side = Some(axis * -w.signum());
                }
                leave = leave.min(a.max(b));
            }
            if enter < leave {
                near = enter;
                color = s.color;
                normal = side.unwrap_or(Vec3::ZERO);
            }
        }
        let at = from + way * near + normal * 0.5;
        let sun = SUN.normalize();
        let facing = normal.dot(sun).max(0.0);
        let direct = if facing > 0.0 && sunlit(at) { SUN_COLOR * facing } else { Vec3::ZERO };
        color.times(FILL * PI + direct)
    }

    fn blocked(&self, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        self.solids.iter().any(|s| {
            let (mut enter, mut leave) = (0.0f32, 0.999f32);
            for (o, w, low, high) in [(from.x, way.x, s.low.x, s.high.x), (from.y, way.y, s.low.y, s.high.y), (from.z, way.z, s.low.z, s.high.z)] {
                let w = if w.abs() < 1e-6 { 1e-6 } else { w };
                let (a, b) = ((low - o) / w, (high - o) / w);
                enter = enter.max(a.min(b));
                leave = leave.min(a.max(b));
            }
            enter < leave
        })
    }

    fn light(&self, p: &Point) -> Vec3 {
        let (from, n) = (p.sample, p.normal);
        let mut sum = Vec3::ZERO;
        let [low, high, near, far] = PANE;
        let (rows, columns) = (10, 6);
        let part = (high - low) * (far - near) / (rows * columns) as f32;
        for j in 0..rows {
            for i in 0..columns {
                let to = vec3(LEFT - 1.0, low + (high - low) * (j as f32 + 0.5) / rows as f32, near + (far - near) * (i as f32 + 0.5) / columns as f32);
                let way = to - from;
                let long = way.length().max(12.0);
                let share = way.dot(n).max(0.0) * -way.x.min(0.0) / long.powi(4) * part;
                if share > 0.0 && !self.blocked(from, to) {
                    sum += SKY * share.min(PI / (rows * columns) as f32 * 2.0);
                }
            }
        }
        for (at, power) in LAMPS {
            let way = at - from;
            let long = way.length().max(14.0);
            let share = (way.dot(n) / long).max(0.0) / (long * long) * power;
            if share > 0.0 && !self.blocked(from, at) {
                sum += LAMP_COLOR * share;
            }
        }
        let side = if n.y.abs() < 0.9 { UP } else { vec3(1.0, 0.0, 0.0) };
        let t = side.cross(n).normalize();
        let b = n.cross(t);
        let rays = 320;
        let mut bounced = Vec3::ZERO;
        for i in 0..rays {
            let u = (i as f32 + 0.5) / rays as f32;
            let (sin, cos) = (i as f32 * 2.399_963_1).sin_cos();
            let way = t * (u.sqrt() * cos) + b * (u.sqrt() * sin) + n * (1.0 - u).sqrt();
            bounced += self.strike(from, way);
        }
        sum + bounced * (1.0 / rays as f32)
    }
}

fn open(y: f32, z: f32) -> bool {
    y > PANE[0] && y < PANE[1] && z > PANE[2] && z < PANE[3]
}

fn sunlit(p: Vec3) -> bool {
    let sun = SUN.normalize();
    let out = p + sun * ((LEFT - p.x) / sun.x).max(0.0);
    let up = p + sun * ((-4.0 - p.y) / sun.y);
    open(out.y, out.z) && !(p.y < -4.0 && up.x.abs() < 168.0 && up.z.abs() < 114.0)
}

pub fn room() -> (Vec3, f32, (Vec<Vertex>, Vec<u16>)) {
    let mut house = House { points: Vec::new(), faces: Vec::new(), solids: Vec::new(), chance: 7 };
    house.shell();
    house.window();
    house.bookcase();
    house.sideboard();
    house.plant(-408.0, -362.0);
    house.right_side();
    house.front_side();
    house.seat([-440.0, -352.0], [350.0, 434.0], 1, [150, 74, 50]);
    house.table();
    let middle = vec3(0.0, 100.0, 0.0);
    let threads = std::thread::available_parallelism().map_or(4, |v| v.get());
    let mut vertices = vec![Vertex::default(); house.points.len()];
    let step = vertices.len().div_ceil(threads * 4);
    let house = &house;
    std::thread::scope(|s| {
        for (out, points) in vertices.chunks_mut(step).zip(house.points.chunks(step)) {
            s.spawn(move || {
                for (v, p) in out.iter_mut().zip(points) {
                    let q = (p.at - middle) * (32767.0 / EXTENT);
                    let light = house.light(p);
                    let deep = |v: f32| ((v / BRIGHTEST).clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
                    *v = Vertex {
                        position: [q.x, q.y, q.z].map(|c| c.round() as i16),
                        thickness: (p.uv[0] * 65535.0) as u16,
                        normal: encode_normal(p.normal),
                        color: [p.color[0], p.color[1], p.color[2], (p.uv[1] * 255.0) as u8],
                        surface: [deep(light.x), deep(light.y), deep(light.z), p.kind],
                    };
                }
            });
        }
    });
    assert!(vertices.len() < 65536, "{} points in the room", vertices.len());
    (middle, EXTENT, (vertices, house.faces.iter().flatten().map(|&i| i as u16).collect()))
}

struct Joiner {
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
}

const WIDE: f32 = 168.0;

impl Joiner {
    fn beam(&mut self, middle: Vec3, half: Vec3, upright: bool, shade: f32) {
        let (vertices, indices) = mesher::bevel_box(half, 0.35, [255; 3], 0.4);
        let first = self.vertices.len() as u16;
        let grow = half.max_element() / WIDE;
        self.vertices.extend(vertices.into_iter().map(|v| {
            let [x, y, z] = v.position.map(|c| c as f32 * grow);
            let m = middle * (32767.0 / WIDE);
            let position = [x + m.x, y + m.y, z + m.z].map(|c| c.round() as i16);
            Vertex { position, color: [255, 255, 255, (shade * 255.0) as u8], surface: [102, 0, 255, upright as u8 * 255], ..v }
        }));
        self.indices.extend(indices.into_iter().map(|i| i + first));
    }

    fn turned(&mut self, x: f32, z: f32, profile: &[[f32; 2]], shade: f32) {
        let first = self.vertices.len() as u16;
        let sides = 28u16;
        for (n, [r, y]) in profile.iter().enumerate() {
            let (a, b) = (profile[n.saturating_sub(1)], profile[(n + 1).min(profile.len() - 1)]);
            for s in 0..=sides {
                let (sin, cos) = (s as f32 / sides as f32 * TAU).sin_cos();
                let q = vec3(x + cos * r, *y, z + sin * r) * (32767.0 / WIDE);
                self.vertices.push(Vertex {
                    position: [q.x, q.y, q.z].map(|c| c.round() as i16),
                    thickness: 65535,
                    normal: encode_normal(vec3(cos * (b[1] - a[1]), a[0] - b[0], sin * (b[1] - a[1])).normalize()),
                    color: [255, 255, 255, (shade * 255.0) as u8],
                    surface: [102, 0, 255, 255],
                });
            }
        }
        for n in 0..profile.len() as u16 - 1 {
            for s in 0..sides {
                let a = first + n * (sides + 1) + s;
                let c = a + sides + 1;
                self.indices.extend([a, c, a + 1, a + 1, c, c + 1]);
            }
        }
    }
}

pub fn table() -> (Vec<Vertex>, Vec<u16>) {
    let (vertices, indices) = mesher::bevel_box(vec3(WIDE, 2.0, 114.0), 0.35, [255; 3], 0.4);
    let vertices = vertices.into_iter().map(|v| Vertex { surface: [v.surface[0], 0, 255, 0], ..v }).collect();
    let mut table = Joiner { vertices, indices };
    let [x, z] = LEG;
    for side in [-1.0, 1.0] {
        table.beam(vec3(0.0, -7.9, side * (z + 2.5)), vec3(x - 6.4, 5.9, 1.5), false, 0.8);
        table.beam(vec3(side * (x + 2.5), -7.9, 0.0), vec3(1.5, 5.9, z - 6.4), false, 0.8);
        table.beam(vec3(side * x, -58.0, 0.0), vec3(2.4, 3.4, z - 3.0), false, 0.75);
        for end in [-1.0, 1.0] {
            let (x, z) = (side * x, end * z);
            table.beam(vec3(x, -12.0, z), vec3(6.5, 10.0, 6.5), true, 0.8);
            let neck = [
                [5.6, -52.2], [5.6, -51.0], [4.9, -50.0], [4.4, -48.5], [5.4, -43.0], [6.2, -37.0], [6.1, -33.0], [5.2, -28.0], [4.6, -26.0], [6.3, -24.4], [6.3, -23.2], [5.6, -21.9],
            ];
            table.turned(x, z, &neck, 0.8);
            table.beam(vec3(x, -58.0, z), vec3(5.6, 6.0, 5.6), true, 0.75);
            table.turned(x, z, &[[3.4, -73.0], [4.8, -72.0], [5.4, -69.5], [4.6, -66.6], [3.4, -65.4], [4.4, -63.8]], 0.65);
        }
    }
    table.beam(vec3(0.0, -58.0, 0.0), vec3(x - 2.4, 3.0, 2.6), false, 0.75);
    (table.vertices, table.indices)
}
