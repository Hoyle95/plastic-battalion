mod field;

use field::Field;

pub const ONE: i32 = 1024;
pub const TICKS_PER_SECOND: u32 = 20;
pub const HALF_X: i32 = 150;
pub const HALF_Z: i32 = 90;
pub const MAX_UNITS: usize = 16384;
pub const SPACING: i32 = 2662;

const EDGE: i32 = 2 * ONE;
const SPEED: i32 = 400;
const SQUAD: usize = 48;
const FILE: usize = 8;
const SLOT: i32 = 2870;
const NEAR: i64 = (33 * ONE) as i64;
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

#[derive(Clone, Copy)]
pub struct Order {
    pub army: u8,
    pub x: i32,
    pub z: i32,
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
}

struct Squad {
    army: u8,
    field: usize,
    goal: [i32; 2],
    facing: [i32; 2],
    first: usize,
    count: usize,
    wait: u32,
    held: bool,
}

pub struct World {
    tick: u64,
    random: u64,
    obstacles: Vec<Obstacle>,
    fields: Vec<Field>,
    squads: Vec<Squad>,
    position: Vec<[i32; 2]>,
    previous: Vec<[i32; 2]>,
    velocity: Vec<[i32; 2]>,
    facing: Vec<[i32; 2]>,
    facing_before: Vec<[i32; 2]>,
    stride: Vec<[i32; 2]>,
    gait: Vec<[i32; 2]>,
    squad_of: Vec<u16>,
    bins: Vec<u32>,
    sorted: Vec<u32>,
    packed: Vec<[i32; 2]>,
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
    pub fn new(count: usize, obstacles: &[Obstacle], seed: u64) -> World {
        let count = count.min(MAX_UNITS);
        let mut world = World {
            tick: 0,
            random: seed | 1,
            obstacles: obstacles.to_vec(),
            fields: Vec::new(),
            squads: Vec::new(),
            position: Vec::with_capacity(count),
            previous: Vec::new(),
            velocity: vec![[0; 2]; count],
            facing: Vec::with_capacity(count),
            facing_before: Vec::new(),
            stride: Vec::with_capacity(count),
            gait: vec![[0; 2]; count],
            squad_of: Vec::with_capacity(count),
            bins: vec![0; (BINS_X * BINS_Z + 1) as usize],
            sorted: vec![0; count],
            packed: vec![[0; 2]; count],
        };
        for i in 0..WAYPOINTS {
            let (column, row) = (i as i32 % 8, i as i32 / 8);
            let goal = world.open_spot([(column * 2 - 7) * 17 * ONE, (row - 1) * 56 * ONE], ROOM);
            world.fields.push(Field::new(&world.obstacles, goal));
        }
        let squads = count.div_ceil(SQUAD);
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
            let here = (count - placed).min(SQUAD);
            let squad = Squad {
                army,
                field: world.nearest(centre),
                goal: centre,
                facing: [-side * ONE, 0],
                first: placed,
                count: here,
                wait: 10 + (s as u32 * 7) % 60,
                held: false,
            };
            for i in 0..here {
                let slot = Self::slot(&squad, i);
                let spot = [centre[0] + slot[0], centre[1] + slot[1]];
                world.position.push(world.open_spot(spot, 0));
                world.facing.push(squad.facing);
                world.stride.push([(i * 397 % 2048) as i32; 2]);
                world.squad_of.push(s as u16);
            }
            placed += here;
            world.squads.push(squad);
        }
        world.previous = world.position.clone();
        world.facing_before = world.facing.clone();
        world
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
            && !self.obstacles.iter().any(|o| o.covers(p[0], p[1], margin))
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
        (0..self.fields.len()).min_by_key(|&i| gap(&self.fields[i])).unwrap_or(0)
    }

    fn command(&mut self, order: &Order) {
        let mine: Vec<usize> = (0..self.squads.len()).filter(|&s| self.squads[s].army == order.army).collect();
        let (mut sum, mut total) = ([0i64; 2], 0i64);
        for &s in &mine {
            for p in &self.position[self.squads[s].first..self.squads[s].first + self.squads[s].count] {
                sum = [sum[0] + p[0] as i64, sum[1] + p[1] as i64];
                total += 1;
            }
        }
        let total = total.max(1);
        let mut facing = unit(order.x as i64 - sum[0] / total, order.z as i64 - sum[1] / total);
        if facing == [0, 0] {
            facing = [ONE, 0];
        }
        let step = 13 * ONE;
        let mut spots = Vec::new();
        for z in -2 * HALF_Z / 13..=2 * HALF_Z / 13 {
            for x in -2 * HALF_X / 13..=2 * HALF_X / 13 {
                let p = [order.x + x * step, order.z + z * step];
                if self.free(p, ROOM) {
                    spots.push((length((p[0] - order.x) as i64, (p[1] - order.z) as i64), p));
                }
            }
        }
        spots.sort_unstable();
        let mut taken: Vec<[i32; 2]> = Vec::new();
        for (_, p) in spots {
            if taken.len() == mine.len() {
                break;
            }
            if taken.iter().all(|t| length((t[0] - p[0]) as i64, (t[1] - p[1]) as i64) >= APART) {
                taken.push(p);
            }
        }
        let depth = |p: &[i32; 2]| p[0] as i64 * facing[0] as i64 + p[1] as i64 * facing[1] as i64;
        taken.sort_by_key(|p| -depth(p));
        let mut order_of = mine;
        order_of.sort_by_key(|&s| -depth(&self.position[self.squads[s].first]));
        for (&s, &goal) in order_of.iter().zip(&taken) {
            let field = self.nearest(goal);
            let squad = &mut self.squads[s];
            *squad = Squad { goal, facing, field, held: true, wait: 0, ..*squad };
        }
    }

    fn wander(&mut self) {
        for s in 0..self.squads.len() {
            let squad = &self.squads[s];
            if squad.held {
                continue;
            }
            if squad.wait > 0 {
                self.squads[s].wait -= 1;
                continue;
            }
            let lead = self.position[squad.first + squad.count / 2];
            let gap = length((squad.goal[0] - lead[0]) as i64, (squad.goal[1] - lead[1]) as i64);
            if gap > 14 * ONE as i64 && !self.tick.is_multiple_of(900) {
                continue;
            }
            let mut found = None;
            for _ in 0..8 {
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
        }
    }

    fn sort(&mut self) {
        self.bins.fill(0);
        for p in &self.position {
            let (x, z) = bin(*p);
            self.bins[(x + z * BINS_X) as usize] += 1;
        }
        let mut sum = 0;
        for b in &mut self.bins {
            sum += *b;
            *b = sum;
        }
        for i in (0..self.position.len()).rev() {
            let (x, z) = bin(self.position[i]);
            let b = &mut self.bins[(x + z * BINS_X) as usize];
            *b -= 1;
            self.sorted[*b as usize] = i as u32;
            self.packed[*b as usize] = self.position[i];
        }
    }

    pub fn step(&mut self, orders: &[Order]) {
        self.tick += 1;
        for order in orders {
            self.command(order);
        }
        self.wander();
        self.sort();
        std::mem::swap(&mut self.previous, &mut self.position);
        let one = ONE as i64;
        for i in 0..self.previous.len() {
            let here = self.previous[i];
            let squad = &self.squads[self.squad_of[i] as usize];
            let slot = Self::slot(squad, i - squad.first);
            let aim = [squad.goal[0] + slot[0], squad.goal[1] + slot[1]];
            let (ax, az) = ((aim[0] - here[0]) as i64, (aim[1] - here[1]) as i64);
            let far = length(ax, az);
            let field = &self.fields[squad.field];
            let mut wish = [0; 2];
            let way = length((field.goal[0] - here[0]) as i64, (field.goal[1] - here[1]) as i64);
            if way > 12 * one && (far > NEAR || (far > 6 * one && field.crowded(here))) {
                wish = field.direction(here);
            }
            if wish == [0, 0] && far > one / 3 {
                wish = unit(ax, az);
            }
            let pace = if far > NEAR { SPEED as i64 } else { (far / 5).min(SPEED as i64) };
            let pace = pace * (960 + (i as i64 * 37) % 128) / one;

            let (bx, bz) = bin(here);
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
                    let square = dx * dx + dz * dz;
                    if square >= SPACING * SPACING || self.sorted[k] as usize == i {
                        continue;
                    }
                    if square == 0 {
                        push[0] += if (i as u32) < self.sorted[k] { 300 } else { -300 };
                        continue;
                    }
                    let d = (square as u32).isqrt() as i64;
                    let gap = SPACING as i64 - d;
                    let depth = gap + gap * gap * 3 / SPACING as i64;
                    if gap > TOUCH && wall_count < walls.len() {
                        walls[wall_count] = [(dx as i64 * one / d) as i32, (dz as i64 * one / d) as i32];
                        wall_count += 1;
                    }
                    push[0] += dx as i64 * depth / d;
                    push[1] += dz as i64 * depth / d;
                }
            }
            let want = [wish[0] as i64 * pace / one, wish[1] as i64 * pace / one];
            let old = self.velocity[i];
            let against = (push[0] * wish[0] as i64 + push[1] * wish[1] as i64) / one;
            let give = (one + against * 2).clamp(one / 8, one);
            let keep = [(old[0] as i64 * 2 + want[0] * give / one) / 3, (old[1] as i64 * 2 + want[1] * give / one) / 3];
            let aside = if against < 0 { [-push[1] / 3, push[0] / 3] } else { [0, 0] };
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
            let most = SPEED as i64 * 3 / 2;
            if speed > most {
                v = [v[0] * most / speed, v[1] * most / speed];
            }
            let mut there = [here[0] + v[0] as i32, here[1] + v[1] as i32];
            if !field.open(here) {
                let out = field.direction(here);
                there = [here[0] + out[0] * SPEED / (2 * ONE), here[1] + out[1] * SPEED / (2 * ONE)];
            } else if !field.open(there) {
                if field.open([there[0], here[1]]) {
                    there[1] = here[1];
                } else if field.open([here[0], there[1]]) {
                    there[0] = here[0];
                } else {
                    there = here;
                }
            }
            let moved = [there[0] - here[0], there[1] - here[1]];
            self.position[i] = there;
            self.velocity[i] = keep.map(|k| k as i32);

            let travelled = length(moved[0] as i64, moved[1] as i64) as i32;
            let look = if travelled > 90 && far > one { unit(moved[0] as i64, moved[1] as i64) } else { squad.facing };
            let was = self.facing[i];
            self.facing_before[i] = was;
            let agree = (was[0] * look[0] + was[1] * look[1]) / ONE;
            let bend = if agree < -900 { [-was[1], was[0]] } else { look };
            let turned = unit((was[0] * 3 + bend[0]) as i64, (was[1] * 3 + bend[1]) as i64);
            self.facing[i] = if turned == [0, 0] { was } else { turned };

            let s = self.stride[i][1];
            self.stride[i] = [s & 2047, (s & 2047) + travelled.min(500)];
            let g = self.gait[i][1];
            let lively = (travelled * 255 / 300).min(255);
            self.gait[i] = [g, g + (lively - g) / 4 + (lively - g).signum()];
            self.gait[i][1] = self.gait[i][1].clamp(0, 255);
        }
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
            army: self.squads[self.squad_of[i] as usize].army,
            figure: (i * 7 % 5 < 2) as u8,
        }));
    }

    pub fn checksum(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64 ^ self.tick ^ self.random;
        let mut add = |v: i32| h = (h ^ v as u32 as u64).wrapping_mul(0x0100_0000_01b3);
        for list in [&self.position, &self.velocity, &self.facing] {
            for p in list {
                add(p[0]);
                add(p[1]);
            }
        }
        h
    }
}
