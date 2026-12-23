use crate::mesher::{Model, Paint};
use crate::sdf::*;
use crate::soldier::Soldier;
use kit::math::{Vec3, vec3};

const CAPS: [[u8; 3]; 5] = [[206, 48, 40], [38, 104, 190], [236, 176, 36], [232, 228, 216], [44, 150, 84]];

fn moulded() -> (u32, Paint) {
    (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
}

fn chance(n: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    h = (h ^ h >> 15).wrapping_mul(0x85EB_CA6B);
    h = (h ^ h >> 13).wrapping_mul(0xC2B2_AE35);
    (h ^ h >> 16) as f32 / u32::MAX as f32
}

fn slab(p: Vec3, x: f32, z: f32) -> f32 {
    smax(cuboid(p - vec3(0.0, 0.1, 0.0), vec3(x, 0.4, z), 0.2), -p.y, 0.02)
}

fn boards(v: f32, step: f32) -> f32 {
    let t = (v / step - (v / step).floor() - 0.5) * step;
    0.07 * (-t * t * 160.0).exp()
}

fn sandbags(p: Vec3, a: Vec3, b: Vec3, count: usize, rows: usize) -> f32 {
    let way = b - a;
    let along = way.normalize();
    let across = vec3(-along.z, 0.0, along.x);
    let mut d = f32::MAX;
    for row in 0..rows {
        for i in 0..count - row % 2 {
            let t = (i as f32 + 0.5 + (row % 2) as f32 * 0.5) / count as f32;
            let q = p - a - way * t - vec3(0.0, 0.36 + row as f32 * 0.56, 0.0);
            let local = vec3(q.dot(along), q.y, q.dot(across));
            let half = way.length() / count as f32 * 0.53;
            d = d.min(ellipsoid(local, Vec3::ZERO, vec3(half, 0.34, 0.42)));
        }
    }
    d
}

fn hole(p: Vec3, half: Vec3, d: f32) -> f32 {
    smax(d, -cuboid(p, half, 0.05), 0.05)
}

fn frame(p: Vec3, half: Vec3) -> f32 {
    let outer = cuboid(p, half + vec3(0.16, 0.16, 0.16), 0.05);
    smax(outer, -cuboid(p, half + vec3(0.6, 0.0, 0.0), 0.02).max(-1.0), 0.02)
}

pub struct Quarters;

impl Model for Quarters {
    fn distance(&self, p: Vec3) -> f32 {
        let wall = boards(p.y, 0.86);
        let mut low = cuboid(p - vec3(-1.0, 2.6, 0.0), vec3(5.0, 2.7, 5.4), 0.25) + wall;
        low = hole(p - vec3(4.0, 1.75, 0.0), vec3(0.35, 1.55, 1.0), low);
        for z in [-3.2, 3.2] {
            low = hole(p - vec3(4.0, 3.0, z), vec3(0.3, 0.7, 0.95), low);
            low = low.min(frame(p - vec3(3.98, 3.0, z), vec3(0.06, 0.7, 0.95)));
        }
        for x in [-3.6, 1.0] {
            low = hole(vec3(x - p.x, p.y - 3.0, p.z.abs() - 5.4), vec3(0.95, 0.7, 0.3), low);
        }
        let mut high = cuboid(p - vec3(-2.4, 7.0, -1.3), vec3(3.1, 1.9, 3.3), 0.22) + wall;
        for z in [-3.0, 0.4] {
            high = hole(p - vec3(0.7, 7.2, z), vec3(0.3, 0.65, 0.95), high);
        }
        high = hole(p - vec3(-2.4, 7.2, 2.0), vec3(1.5, 0.65, 0.3), high);
        let mut d = smin(slab(p, 6.9, 6.9), low, 0.08);
        d = smin(d, high, 0.08);
        d = smin(d, cuboid(p - vec3(-1.0, 5.3, 0.0), vec3(5.35, 0.26, 5.75), 0.12), 0.05);
        d = smin(d, cuboid(p - vec3(-2.4, 8.95, -1.3), vec3(3.45, 0.26, 3.65), 0.12), 0.05);
        d = smin(d, cuboid(p - vec3(4.75, 3.6, 0.0), vec3(1.05, 0.13, 1.6), 0.06), 0.06);
        d = smin(d, cuboid(p - vec3(4.0, 1.7, 0.0), vec3(0.12, 1.45, 0.05), 0.03), 0.04);
        for z in [-1.4, 1.4] {
            d = d.min(capsule(p, vec3(5.6, 0.2, z), vec3(5.6, 3.6, z), 0.13));
        }
        d = d.min(sandbags(p, vec3(6.2, 0.4, 1.9), vec3(6.2, 0.4, 6.0), 3, 2));
        d = d.min(sandbags(p, vec3(6.2, 0.4, -6.0), vec3(6.2, 0.4, -1.9), 3, 2));
        d = d.min(sandbags(p, vec3(-0.2, 5.5, 4.9), vec3(3.6, 5.5, 4.9), 3, 1));
        d = d.min(sandbags(p, vec3(3.5, 5.5, 1.4), vec3(3.5, 5.5, 4.6), 2, 1));
        let mast = vec3(-4.4, 9.0, -3.4);
        d = smin(d, cone(p, mast, mast + vec3(0.0, 3.4, 0.0), 0.2, 0.11), 0.1);
        d = d.min(sphere(p, mast + vec3(0.0, 3.5, 0.0), 0.2));
        for h in [1.6, 2.4] {
            d = d.min(capsule(p, mast + vec3(0.0, h, -0.7), mast + vec3(0.0, h, 0.7), 0.09));
        }
        let dish = p - vec3(-1.6, 10.0, 0.4);
        let bowl = smax((sphere(dish, vec3(0.75, 0.55, 0.0), 1.35)).abs() - 0.09, (dish.x + dish.y * 0.7) + 0.05, 0.05);
        d = smin(d, bowl, 0.04);
        d = smin(d, capsule(p, vec3(-1.9, 9.0, 0.4), vec3(-1.9, 9.7, 0.4), 0.2), 0.1);
        let pole = vec3(5.6, 0.2, -6.1);
        d = d.min(capsule(p, pole, pole + vec3(0.0, 10.6, 0.0), 0.15));
        d = d.min(sphere(p, pole + vec3(0.0, 10.75, 0.0), 0.25));
        let flag = p - pole - vec3(-1.75, 9.3, 0.0);
        d.min(cuboid(flag - vec3(0.0, 0.0, 0.18 * (flag.x * 2.1).sin()), vec3(1.65, 1.0, 0.09), 0.05) * 0.85)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-7.1, -0.1, -7.1), vec3(7.1, 12.9, 7.1))
    }
}

pub struct Barracks;

impl Model for Barracks {
    fn distance(&self, p: Vec3) -> f32 {
        let round = (p.y * 0.92).hypot(p.z);
        let ribs = 0.09 * (p.x * 5.2).sin();
        let mut hut = smax(round - 3.75 - ribs, p.x.abs() - 5.0, 0.12);
        hut = smax(hut, 3.45 - round.max(4.75 - (p.x.abs() - 4.75).max(0.0) * 99.0), 0.05);
        let lip = smax((round - 3.8).abs() - 0.2, (p.x.abs() - 4.95).abs() - 0.18, 0.08);
        hut = hut.min(lip);
        let q = p - vec3(4.8, 1.45, 0.0);
        hut = hole(q, vec3(0.6, 1.45, 1.0), hut);
        hut = hut.min(frame(q + vec3(0.0, 0.05, 0.0), vec3(0.2, 1.45, 1.0)));
        hut = hut.min(cuboid(p - vec3(4.45, 1.45, 0.0), vec3(0.15, 1.4, 0.04), 0.02));
        for z in [-2.05, 2.05] {
            hut = hole(p - vec3(4.8, 2.1, z), vec3(0.35, 0.42, 0.42), hut);
        }
        let mut d = smin(slab(p, 5.9, 4.4), hut, 0.08);
        for x in [-2.9, 0.0, 2.9] {
            let side = vec3(p.x - x, p.y - 1.9, p.z.abs() - 3.2);
            let mut box_ = cuboid(side, vec3(0.75, 0.62, 0.75), 0.1);
            box_ = hole(side - vec3(0.0, 0.0, 0.75), vec3(0.5, 0.38, 0.25), box_);
            d = smin(d, box_, 0.06);
        }
        for x in [-2.4, 1.6] {
            d = smin(d, cylinder_y(p - vec3(x, 4.35, 0.0), 0.36, 0.5, 0.08), 0.08);
            d = d.min(cylinder_y(p - vec3(x, 4.95, 0.0), 0.58, 0.12, 0.06));
        }
        d = d.min(sandbags(p, vec3(5.4, 0.4, 1.5), vec3(5.4, 0.4, 4.2), 2, 2));
        d.min(sandbags(p, vec3(5.4, 0.4, -4.2), vec3(5.4, 0.4, -1.5), 2, 2))
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-6.1, -0.1, -4.8), vec3(6.1, 5.3, 4.8))
    }
}

struct Cap {
    at: Vec3,
    lean: Frame,
    radius: f32,
    color: usize,
}

pub struct Caps(Vec<Cap>);

impl Caps {
    pub fn new(count: u32, radius: f32, height: f32, size: f32) -> Caps {
        Caps((0..count).map(|i| {
            let c = |k: u32| chance(i * 7 + k);
            let away = c(0).sqrt() * radius;
            let (s, k) = (c(1) * std::f32::consts::TAU).sin_cos();
            let most = height * (1.0 - (away / radius).powi(2)).max(0.0);
            let at = vec3(k * away, (c(2).powf(0.4) * most).max(size * 0.25), s * away);
            let up = vec3(c(3) - 0.5 + k * 0.4, 0.75, c(4) - 0.5 + s * 0.4);
            Cap { at, lean: Frame::new(at, vec3(c(5) - 0.5, 0.1, c(6) - 0.4), up), radius: size * (0.8 + 0.4 * c(5)), color: i as usize % CAPS.len() }
        }).collect())
    }

    fn near(&self, p: Vec3) -> (f32, usize) {
        let mut best = (f32::MAX, 0);
        for cap in &self.0 {
            let rough = (p - cap.at).length() - cap.radius * 1.4;
            if rough > best.0 {
                continue;
            }
            let q = cap.lean.to(p);
            let r = cap.radius;
            let mut d = cuboid(q, vec3(r, r * 0.5, r * 0.72), 0.09 * r);
            for x in [-0.45, 0.45] {
                d = d.min(cylinder_y(q - vec3(x * r, r * 0.55, 0.0), r * 0.3, r * 0.16, 0.04 * r));
            }
            if d < best.0 {
                best = (d, cap.color);
            }
        }
        best
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        let color = self.near(p).1;
        (color as u32 + 1, Paint { color: CAPS[color], rough: 0.3, metal: 0.0, team: 0.0 })
    }
}

pub struct Depot(pub Caps);

impl Depot {
    fn built(p: Vec3) -> f32 {
        let grain = boards(p.y, 0.7);
        let mut bin = cuboid(p - vec3(-0.6, 1.6, 0.0), vec3(3.5, 1.7, 3.9), 0.12) + grain;
        bin = smax(bin, -cuboid(p - vec3(0.2, 2.6, 0.0), vec3(3.9, 2.3, 3.45), 0.08), 0.05);
        let mut d = smin(slab(p, 4.4, 4.4), bin, 0.06);
        for z in [-3.7, 3.7] {
            for x in [-3.9, 2.6] {
                d = smin(d, cuboid(p - vec3(x, 2.6, z), vec3(0.24, 2.9, 0.24), 0.06), 0.04);
            }
        }
        let roof = Frame::new(vec3(-2.4, 5.75, 0.0), vec3(1.0, 0.16, 0.0), Vec3::UP).to(p);
        d = smin(d, cuboid(roof - vec3(0.0, 0.05 * (roof.x * 7.0).sin(), 0.0), vec3(4.3, 0.13, 2.1), 0.05) * 0.9, 0.05);
        d = d.min(capsule(p, vec3(2.6, 5.3, -3.7), vec3(2.6, 5.3, 3.7), 0.2));
        d = d.min(cuboid(p - vec3(3.4, 0.9, 3.2), vec3(0.65, 0.6, 0.65), 0.08) + boards(p.y, 0.4));
        d.min(cuboid(p - vec3(3.5, 0.8, -3.3), vec3(0.55, 0.5, 0.55), 0.08))
    }

    fn goods(&self, p: Vec3) -> f32 {
        self.0.near(p - vec3(-0.6, 0.6, 0.0)).0
    }
}

impl Model for Depot {
    fn distance(&self, p: Vec3) -> f32 {
        Self::built(p).min(self.goods(p))
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        if self.goods(p) < Self::built(p) { self.0.paint(p - vec3(-0.6, 0.6, 0.0)) } else { moulded() }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-6.9, -0.1, -4.7), vec3(4.7, 6.9, 4.7))
    }
}

pub struct Tower(pub Soldier);

impl Model for Tower {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = slab(p, 2.4, 2.4);
        let corner = vec3(p.x.abs(), p.y, p.z.abs());
        d = smin(d, cone(corner, vec3(2.05, 0.3, 2.05), vec3(1.65, 6.0, 1.65), 0.24, 0.2), 0.06);
        for (a, b) in [(0.6, 3.1), (3.3, 5.8)] {
            let brace = |u: f32, v: f32| {
                let q = vec3(u, p.y, v.abs() - 1.86 + (p.y - 3.0) * 0.06);
                capsule(q, vec3(-1.8, a, 0.0), vec3(1.8, b, 0.0), 0.11).min(capsule(q, vec3(1.8, a, 0.0), vec3(-1.8, b, 0.0), 0.11))
            };
            d = d.min(brace(p.x, p.z)).min(brace(p.z, p.x));
        }
        d = smin(d, cuboid(p - vec3(0.0, 6.1, 0.0), vec3(2.3, 0.2, 2.3), 0.07), 0.05);
        for z in [-0.42, 0.42] {
            d = d.min(capsule(p, vec3(2.45, 0.2, z), vec3(2.2, 6.4, z), 0.08));
        }
        let step = p.y - (p.y / 0.62).round().clamp(1.0, 9.0) * 0.62;
        d = d.min(capsule(vec3(p.x - 2.45 + p.y * 0.04, step, p.z), vec3(0.0, 0.0, -0.42), vec3(0.0, 0.0, 0.42), 0.07));
        if p.y > 5.0 {
            for (a, b) in [((-2.0, -2.0), (2.0, -2.0)), ((-2.0, 2.0), (2.0, 2.0)), ((-2.0, -1.8), (-2.0, 1.8)), ((2.0, -1.8), (2.0, 1.8))] {
                d = d.min(sandbags(p, vec3(a.0, 6.2, a.1), vec3(b.0, 6.2, b.1), 3, 2));
            }
            d = d.min(capsule(corner, vec3(2.0, 6.2, 2.0), vec3(2.0, 11.4, 2.0), 0.15));
            let roof = (corner.x.max(corner.z) * 0.36 + p.y - 12.35).max(11.3 - p.y) * 0.94;
            d = smin(d, smax(roof, corner.x.max(corner.z) - 2.75, 0.06), 0.05);
            d = smin(d, self.0.distance(vec3(-p.z, p.y - 6.2, p.x + 0.7)), 0.03);
        }
        d
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-2.9, -0.1, -2.9), vec3(2.9, 12.6, 2.9))
    }
}

pub struct Truck;

impl Truck {
    fn built(p: Vec3) -> f32 {
        let side = vec3(p.x.abs(), p.y, p.z);
        let mut d = cuboid(p - vec3(0.0, 0.85, -0.1), vec3(0.75, 0.16, 2.6), 0.06);
        let mut cab = cuboid(p - vec3(0.0, 1.95, 0.75), vec3(1.12, 1.0, 0.72), 0.16);
        cab = hole(p - vec3(0.0, 2.35, 1.5), vec3(0.92, 0.36, 0.16), cab);
        cab = hole(side - vec3(1.12, 2.35, 0.75), vec3(0.14, 0.34, 0.46), cab);
        d = smin(d, cab, 0.05);
        let mut hood = cuboid(p - vec3(0.0, 1.45, 1.95), vec3(0.82, 0.52, 0.72), 0.16);
        hood = hood.max(-(0.05 - ((p.x / 0.24) - (p.x / 0.24).round()).abs() * 0.24).max(-(p.z - 2.6)).max((p.y - 1.45).abs() - 0.3).min(0.03));
        d = smin(d, hood, 0.06);
        let fender = smax(cylinder_y(vec3(p.y - 0.62, p.x.abs() - 0.98, p.z - 1.85), 0.82, 0.3, 0.06), 0.72 - p.y, 0.04);
        d = smin(d, fender, 0.05);
        d = smin(d, cuboid(p - vec3(0.0, 0.8, 2.72), vec3(1.15, 0.15, 0.12), 0.05), 0.04);
        d = d.min(sphere(side, vec3(0.62, 1.5, 2.66), 0.2));
        let mut bed = cuboid(p - vec3(0.0, 1.6, -1.4), vec3(1.25, 0.6, 1.42), 0.07);
        bed = smax(bed, -cuboid(p - vec3(0.0, 2.1, -1.4), vec3(1.1, 0.85, 1.27), 0.04), 0.03);
        bed = bed.min(cuboid(vec3(side.x - 1.27, p.y - 1.6, (p.z + 1.4) - ((p.z + 1.4) / 0.9).round().clamp(-1.0, 1.0) * 0.9), vec3(0.07, 0.6, 0.09), 0.03));
        d = smin(d, bed, 0.03);
        for z in [1.85, -0.75, -2.05] {
            let q = vec3(p.y - 0.62, side.x - 1.02, p.z - z);
            let mut wheel = cylinder_y(q, 0.62, 0.23, 0.1);
            wheel = smax(wheel, -cylinder_y(q - vec3(0.0, 0.25, 0.0), 0.34, 0.1, 0.04), 0.03);
            wheel = wheel.min(cylinder_y(q, 0.15, 0.22, 0.05));
            d = smin(d, wheel, 0.02);
        }
        let top = p - vec3(0.0, 2.95, 0.75);
        d = smin(d, cylinder_y(top, 0.62, 0.13, 0.05), 0.05);
        d = d.min(torus_y(top - vec3(0.0, 0.2, 0.0), 0.44, 0.13));
        d = smin(d, sphere(top, vec3(0.0, 0.22, 0.0), 0.3), 0.04);
        d
    }
}

impl Model for Truck {
    fn distance(&self, p: Vec3) -> f32 {
        Self::built(p)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.45, -0.05, -3.0), vec3(1.45, 3.7, 3.0))
    }
}

pub struct Hose;

impl Model for Hose {
    fn distance(&self, p: Vec3) -> f32 {
        let d = capsule(p, vec3(0.0, -0.3, 0.0), vec3(0.0, 0.3, 0.0), 0.17);
        let rib = p.y - (p.y / 0.2).round().clamp(-1.0, 1.0) * 0.2;
        smin(d, torus_y(vec3(p.x, rib, p.z), 0.16, 0.055), 0.03)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-0.3, -0.55, -0.3), vec3(0.3, 0.55, 0.3))
    }
}

pub struct Nozzle;

impl Model for Nozzle {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = cone(p, vec3(0.0, -0.45, 0.0), vec3(0.0, 0.4, 0.0), 0.2, 0.4);
        d = smin(d, torus_y(p - vec3(0.0, -0.35, 0.0), 0.2, 0.1), 0.03);
        d = smax(d, p.y - 0.55, 0.03);
        smax(d, -cone(p, vec3(0.0, 0.0, 0.0), vec3(0.0, 0.8, 0.0), 0.1, 0.42), 0.03)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-0.55, -0.8, -0.55), vec3(0.55, 0.7, 0.55))
    }
}

pub enum Cut {
    Plain,
    Roof,
    Round,
}

pub struct Brick {
    pub long: u32,
    pub wide: u32,
    pub half: f32,
    pub cut: Cut,
}

impl Brick {
    fn size(&self) -> Vec3 {
        vec3(self.long as f32 * 0.45 - 0.02, self.half, self.wide as f32 * 0.45 - 0.02)
    }

    fn shell(&self, p: Vec3, trim: f32) -> f32 {
        let half = self.size() - vec3(trim, trim, trim);
        let round = 0.05;
        match self.cut {
            Cut::Plain => cuboid(p, half, round),
            Cut::Round => cylinder_y(p, half.x + 0.07, half.y, round),
            Cut::Roof => smax(cuboid(p, half, round), (p.x * 0.58 + p.y * 0.815) - 0.43 + trim * 1.4, 0.04),
        }
    }
}

impl Model for Brick {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = self.shell(p, 0.0);
        let near = |v: f32, n: u32| {
            let edge = (n as f32 - 1.0) * 0.45;
            v - (((v + edge) / 0.9).round().clamp(0.0, n as f32 - 1.0) * 0.9 - edge)
        };
        let across = if matches!(self.cut, Cut::Roof) { p.x + 0.45 } else { near(p.x, self.long) };
        d = smin(d, cylinder_y(vec3(across, p.y - self.half - 0.04, near(p.z, self.wide)), 0.27, 0.16, 0.05), 0.03);
        let hollow = self.shell(p, 0.13).max(p.y - self.half + 0.16);
        let below = p + vec3(0.0, 0.13, 0.0);
        let hollow = if matches!(self.cut, Cut::Roof) { hollow } else { hollow.min(self.shell(below, 0.13)) };
        let mut open = hollow;
        if self.long > 1 && self.wide > 1 {
            let tube = cylinder_y(vec3(near(p.x, self.long - 1), p.y, near(p.z, self.wide - 1)), 0.34, 2.0, 0.02);
            open = open.max(-tube.max(0.13 - tube.abs() - 0.13).max(-(tube + 0.12)));
        }
        smax(d, -open, 0.02)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        let half = self.size() + vec3(0.1, 0.1, 0.1);
        (vec3(-half.x, -half.y, -half.z), half + vec3(0.0, 0.25, 0.0))
    }
}

pub struct Goo {
    pub mixed: bool,
}

impl Model for Goo {
    fn distance(&self, p: Vec3) -> f32 {
        let side = (1.0 - (p.x / 1.15).powi(4)).max(0.0) * (1.0 - (p.z / 1.3).powi(4)).max(0.0);
        let lumps = noise(vec3(p.x * 1.7 + 3.1, 0.0, p.z * 1.7)) + 0.5 * noise(vec3(p.x * 3.4, 5.0, p.z * 3.4 + 1.7));
        let fold = (p.x * 3.0 + p.z * 1.6 + 2.6 * noise(vec3(p.x, 9.0, p.z))).sin();
        let top = side * (0.16 + 0.1 * lumps + 0.03 * fold).max(0.02);
        let body = cuboid(p + vec3(0.0, 0.05, 0.0), vec3(1.14, 0.6, 1.31), 0.05);
        smax(body, (p.y - top) * 0.8, 0.03).max(-0.14 - p.y)
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        if !self.mixed {
            return moulded();
        }
        let bend = vec3(noise(vec3(p.x * 0.8, 2.0, p.z * 0.8)), 0.0, noise(vec3(p.x * 0.8 + 7.0, 4.0, p.z * 0.8)));
        let flow = noise(vec3(p.x * 0.6 + bend.x * 1.1, 1.0, p.z * 0.6 + bend.z * 1.1)) * 4.5 + p.x * 0.6 + 10.0;
        let color = flow.rem_euclid(CAPS.len() as f32) as usize % CAPS.len();
        (color as u32 + 1, Paint { color: CAPS[color], rough: 0.17, metal: 0.0, team: 0.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.2, -0.2, -1.4), vec3(1.2, 0.65, 1.4))
    }
}

pub struct Pool;

impl Model for Pool {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = ellipsoid(p, Vec3::ZERO, vec3(0.72, 0.11, 0.66));
        for (x, z, r) in [(0.5, 0.25, 0.36), (-0.42, 0.42, 0.34), (-0.5, -0.32, 0.4), (0.3, -0.52, 0.33), (0.05, 0.62, 0.26), (0.72, -0.2, 0.2)] {
            d = smin(d, ellipsoid(p, vec3(x, 0.0, z), vec3(r, 0.085, r)), 0.06);
        }
        smax(d, -p.y - 0.03, 0.01)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.05, -0.06, -1.05), vec3(1.05, 0.2, 1.05))
    }
}

pub struct Blob;

impl Model for Blob {
    fn distance(&self, p: Vec3) -> f32 {
        sphere(p, Vec3::ZERO, 1.0)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.1, -1.1, -1.1), vec3(1.1, 1.1, 1.1))
    }
}

pub struct Shard;

impl Model for Shard {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = cuboid(p, vec3(1.4, 0.13, 0.9), 0.03);
        for (a, b, c) in [(0.8, 0.6, 1.15), (-0.7, 0.72, 1.05), (-0.5, -0.86, 0.95), (0.9, -0.42, 1.1)] {
            let rough = noise(vec3(p.x * 3.0, 2.0, p.z * 3.0)) * 0.05;
            d = smax(d, (p.x * a + p.z * b - c + rough) * 0.8, 0.03);
        }
        d
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.5, -0.3, -1.0), vec3(1.5, 0.3, 1.0))
    }
}

pub struct Flag;

impl Model for Flag {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = smax(ellipsoid(p, Vec3::ZERO, vec3(1.25, 0.42, 1.25)), -p.y, 0.03);
        d = smin(d, capsule(p, vec3(0.0, 0.2, 0.0), vec3(0.0, 6.6, 0.0), 0.13), 0.15);
        d = d.min(sphere(p, vec3(0.0, 6.75, 0.0), 0.24));
        let q = p - vec3(0.0, 5.1, 0.16 * (p.x * 1.6).sin());
        let point = q.y.abs() + q.x * 0.36 - 1.5;
        d.min(smax(smax(point * 0.93, q.z.abs() - 0.09, 0.04), -q.x, 0.03) * 0.85)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.35, -0.1, -1.35), vec3(4.4, 7.1, 1.35))
    }
}
