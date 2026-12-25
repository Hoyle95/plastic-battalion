use crate::mesher::{Model, Paint};
use crate::sdf::*;
use kit::math::{Vec3, vec3};

fn paint(color: [u8; 3], rough: f32, metal: f32) -> Paint {
    Paint { color, rough, metal, team: 0.0 }
}

pub struct Pencil;

impl Pencil {
    fn hex(p: Vec3, r: f32) -> f32 {
        let (y, z) = (p.y.abs(), p.z.abs());
        y.max(z * 0.866 + y * 0.5) - r
    }
}

impl Model for Pencil {
    fn distance(&self, p: Vec3) -> f32 {
        let radial = (p.y * p.y + p.z * p.z).sqrt();
        let hex = smax(Self::hex(p, 0.36), radial - 0.4, 0.03);
        let tip = (radial - (8.6 - p.x) * 0.2) * 0.98;
        let mut d = smax(smax(hex, tip, 0.01), -p.x - 6.2, 0.01);
        d = smax(d, p.x - 8.42, 0.05);
        let ring = 0.012 * ((p.x + 6.7) * 22.0).sin().max(0.0);
        let ferrule = smax(radial - 0.4 - ring, (p.x + 6.7).abs() - 0.62, 0.02);
        let rubber = smax(radial - 0.38, (p.x + 7.7).abs() - 0.6, 0.12);
        d.min(ferrule).min(rubber)
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        let radial = (p.y * p.y + p.z * p.z).sqrt();
        if p.x < -7.33 {
            (1, paint([226, 122, 120], 0.8, 0.0))
        } else if p.x < -6.07 {
            (2, paint([205, 196, 160], 0.3, 1.0))
        } else if p.x > 7.95 {
            (3, paint([44, 44, 48], 0.42, 0.0))
        } else if (radial - (8.6 - p.x) * 0.2).abs() < 0.02 {
            (4, paint([222, 178, 126], 0.75, 0.0))
        } else {
            (5, paint([240, 172, 24], 0.24, 0.0))
        }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-8.45, -0.5, -0.5), vec3(8.6, 0.5, 0.5))
    }
}

pub struct Block {
    pub letters: [char; 3],
    pub colors: [[u8; 3]; 3],
}

impl Block {
    fn letter(c: char, x: f32, y: f32) -> f32 {
        let p = vec3(x, y, 0.0);
        let bar = |ax: f32, ay: f32, bx: f32, by: f32| capsule(p, vec3(ax, ay, 0.0), vec3(bx, by, 0.0), 0.15);
        let bowl = |cy: f32, r: f32, cx: f32| {
            let q = vec3(x - cx, y - cy, 0.0);
            let arc = if q.x > 0.0 { (q.length() - r).abs() } else { (q.y.abs() - r).abs().max(-q.x - cx - 0.45) };
            arc - 0.15
        };
        match c {
            'B' => bar(-0.45, -0.8, -0.45, 0.8).min(bowl(0.4, 0.4, 0.05)).min(bowl(-0.4, 0.4, 0.12)),
            'C' => {
                let (qx, qy) = (x - 0.05, y.abs() - 0.25);
                let open = qx > 0.0 && qy < qx * 0.7;
                let arc = if open { (qx - 0.45).hypot(qy - 0.315) } else { (qx.hypot(qy.max(0.0)) - 0.55).abs() };
                arc - 0.15
            }
            'A' => bar(-0.55, -0.8, 0.0, 0.8).min(bar(0.55, -0.8, 0.0, 0.8)).min(bar(-0.3, -0.25, 0.3, -0.25)),
            'T' => bar(0.0, -0.8, 0.0, 0.8).min(bar(-0.6, 0.8, 0.6, 0.8)),
            _ => bar(-0.5, -0.7, 0.5, 0.7).min(bar(-0.5, 0.7, 0.5, -0.7)),
        }
    }

    fn faces(p: Vec3) -> [(f32, f32, f32); 3] {
        [
            (p.z, p.x * p.z.signum(), p.y),
            (p.x, -p.z * p.x.signum(), p.y),
            (p.y, p.x, -p.z * p.y.signum()),
        ]
    }

    fn relief(&self, i: usize, u: f32, v: f32) -> f32 {
        let frame = (u.abs().max(v.abs()) - 1.36).abs() - 0.11;
        frame.min(Self::letter(self.letters[i], u, v))
    }
}

impl Model for Block {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = cuboid(p, vec3(1.6, 1.6, 1.6), 0.16);
        for (i, (depth, u, v)) in Self::faces(p).into_iter().enumerate() {
            d = smin(d, smax(self.relief(i, u, v), depth.abs() - 1.68, 0.05), 0.03);
        }
        d
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        for (i, (depth, u, v)) in Self::faces(p).into_iter().enumerate() {
            if depth.abs() > 1.612 && self.relief(i, u, v) < 0.05 {
                return (i as u32 + 1, paint(self.colors[i], 0.3, 0.0));
            }
        }
        (0, paint([226, 186, 134], 0.55, 0.0))
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.8, -1.8, -1.8), vec3(1.8, 1.8, 1.8))
    }
}

pub struct Mug;

impl Model for Mug {
    fn distance(&self, p: Vec3) -> f32 {
        let q = p - vec3(0.0, 4.6, 0.0);
        let outer = cylinder_y(q, 4.0, 4.6, 0.35);
        let inner = cylinder_y(q - vec3(0.0, 0.8, 0.0), 3.6, 4.6, 0.5);
        let h = p - vec3(4.1, 4.7, 0.0);
        let ring = ((h.x * h.x + (h.y * 0.85).powi(2)).sqrt() - 2.1).hypot(h.z * 0.75) - 0.42;
        let handle = smax(ring, -(p.x.hypot(p.z) - 3.85), 0.05);
        smax(smin(outer, handle, 0.35), -inner, 0.25)
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        let radial = p.x.hypot(p.z);
        if radial < 3.75 && p.y > 0.6 {
            (1, paint([236, 230, 216], 0.12, 0.0))
        } else if radial < 4.1 && p.y > 6.6 && p.y < 7.3 {
            (2, paint([240, 234, 220], 0.12, 0.0))
        } else {
            (3, paint([38, 96, 148], 0.12, 0.0))
        }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-4.3, -0.2, -4.3), vec3(6.9, 9.5, 4.3))
    }
}
