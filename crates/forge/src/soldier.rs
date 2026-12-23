use crate::mesher::{Model, Paint};
use crate::sdf::*;
use crate::solid::Solid;
use kit::math::{Vec3, vec3};

enum Hold {
    Rifle,
    Grenade,
    Tube,
    Machine,
    Scope,
    Mortar,
}

pub struct Soldier {
    drop: f32,
    hold: Hold,
    rifle: Frame,
    head: Frame,
    torso: Frame,
    left_leg: Leg,
    right_leg: Leg,
    left_arm: Arm,
    right_arm: Arm,
}

struct Leg {
    hip: Vec3,
    knee: Vec3,
    ankle: Vec3,
    heel: Vec3,
    toe: Vec3,
}

struct Arm {
    shoulder: Vec3,
    elbow: Vec3,
    wrist: Vec3,
}

impl Soldier {
    pub fn rifleman() -> Soldier {
        Soldier {
            drop: 0.0,
            hold: Hold::Rifle,
            rifle: Frame::new(vec3(-0.27, 3.86, 0.62), vec3(0.09, 0.05, 1.0), Vec3::UP),
            head: Frame::new(vec3(-0.12, 4.22, 0.26), vec3(-0.02, -0.06, 1.0), vec3(-0.12, 1.0, 0.0)),
            torso: Frame::new(vec3(0.0, 3.1, 0.04), vec3(-0.55, -0.08, 1.0), vec3(0.0, 1.0, 0.1)),
            left_leg: Leg {
                hip: vec3(0.2, 2.2, 0.08),
                knee: vec3(0.4, 1.42, 0.52),
                ankle: vec3(0.4, 0.74, 0.55),
                heel: vec3(0.4, 0.0, 0.52),
                toe: vec3(0.52, 0.0, 1.1),
            },
            right_leg: Leg {
                hip: vec3(-0.22, 2.2, -0.05),
                knee: vec3(-0.43, 1.45, -0.3),
                ankle: vec3(-0.52, 0.74, -0.68),
                heel: vec3(-0.53, 0.0, -0.7),
                toe: vec3(-0.92, 0.0, -0.3),
            },
            left_arm: Arm { shoulder: vec3(0.4, 3.56, 0.34), elbow: vec3(0.36, 3.16, 1.0), wrist: vec3(-0.06, 3.66, 1.34) },
            right_arm: Arm { shoulder: vec3(-0.44, 3.58, -0.1), elbow: vec3(-0.98, 3.42, 0.24), wrist: vec3(-0.42, 3.68, 0.56) },
        }
    }

    pub fn charging() -> Soldier {
        Soldier {
            drop: 0.0,
            hold: Hold::Rifle,
            rifle: Frame::new(vec3(-0.62, 2.98, 0.55), vec3(0.2, 0.1, 1.0), vec3(0.12, 1.0, 0.0)),
            head: Frame::new(vec3(-0.03, 4.2, 0.36), vec3(0.06, -0.04, 1.0), vec3(0.0, 1.0, 0.05)),
            torso: Frame::new(vec3(-0.01, 3.1, 0.1), vec3(-0.3, -0.2, 1.0), vec3(0.0, 1.0, 0.2)),
            left_leg: Leg {
                hip: vec3(0.2, 2.2, 0.1),
                knee: vec3(0.32, 1.52, 0.72),
                ankle: vec3(0.32, 0.74, 0.74),
                heel: vec3(0.32, 0.0, 0.72),
                toe: vec3(0.38, 0.0, 1.3),
            },
            right_leg: Leg {
                hip: vec3(-0.22, 2.2, -0.05),
                knee: vec3(-0.34, 1.42, -0.32),
                ankle: vec3(-0.38, 0.74, -0.86),
                heel: vec3(-0.38, 0.0, -0.88),
                toe: vec3(-0.46, 0.0, -0.3),
            },
            left_arm: Arm { shoulder: vec3(0.42, 3.54, 0.3), elbow: vec3(0.34, 2.86, 0.72), wrist: vec3(-0.3, 2.9, 1.18) },
            right_arm: Arm { shoulder: vec3(-0.48, 3.54, 0.0), elbow: vec3(-0.94, 3.06, -0.3), wrist: vec3(-0.76, 2.86, 0.4) },
        }
    }

    pub fn throwing() -> Soldier {
        Soldier {
            hold: Hold::Grenade,
            rifle: Frame::new(vec3(-0.88, 4.86, -0.6), vec3(0.2, -0.3, 1.0), vec3(-0.1, 1.0, 0.2)),
            head: Frame::new(vec3(0.02, 4.22, 0.14), vec3(0.12, 0.08, 1.0), vec3(0.05, 1.0, -0.05)),
            torso: Frame::new(vec3(0.0, 3.1, 0.0), vec3(-0.5, 0.1, 1.0), vec3(0.0, 1.0, -0.12)),
            left_arm: Arm { shoulder: vec3(0.42, 3.54, 0.26), elbow: vec3(0.6, 3.5, 0.92), wrist: vec3(0.42, 3.92, 1.46) },
            right_arm: Arm { shoulder: vec3(-0.44, 3.6, -0.14), elbow: vec3(-1.0, 3.86, -0.46), wrist: vec3(-0.9, 4.46, -0.62) },
            ..Soldier::charging()
        }
    }

    pub fn bazooka() -> Soldier {
        Soldier {
            hold: Hold::Tube,
            rifle: Frame::new(vec3(-0.56, 4.0, 0.2), vec3(0.03, 0.05, 1.0), Vec3::UP),
            head: Frame::new(vec3(0.03, 4.2, 0.2), vec3(-0.06, -0.02, 1.0), vec3(0.1, 1.0, 0.0)),
            left_arm: Arm { shoulder: vec3(0.42, 3.54, 0.32), elbow: vec3(0.26, 3.1, 0.98), wrist: vec3(-0.44, 3.7, 1.2) },
            right_arm: Arm { shoulder: vec3(-0.46, 3.52, -0.04), elbow: vec3(-0.98, 3.0, 0.2), wrist: vec3(-0.6, 3.54, 0.6) },
            ..Soldier::rifleman()
        }
    }

    pub fn gunner() -> Soldier {
        Soldier {
            hold: Hold::Machine,
            rifle: Frame::new(vec3(-0.6, 2.86, 0.5), vec3(0.14, 0.02, 1.0), vec3(0.08, 1.0, 0.0)),
            head: Frame::new(vec3(-0.02, 4.22, 0.22), vec3(0.04, -0.08, 1.0), vec3(0.0, 1.0, 0.05)),
            torso: Frame::new(vec3(-0.01, 3.1, 0.02), vec3(-0.3, 0.0, 1.0), vec3(0.0, 1.0, 0.04)),
            left_arm: Arm { shoulder: vec3(0.42, 3.54, 0.22), elbow: vec3(0.4, 2.84, 0.66), wrist: vec3(-0.32, 2.76, 1.14) },
            right_arm: Arm { shoulder: vec3(-0.48, 3.54, -0.04), elbow: vec3(-0.98, 3.0, -0.3), wrist: vec3(-0.72, 2.74, 0.36) },
            ..Soldier::rifleman()
        }
    }

    fn kneeling() -> Soldier {
        Soldier {
            drop: 1.15,
            left_leg: Leg {
                hip: vec3(0.2, 2.2, 0.1),
                knee: vec3(0.5, 2.5, 0.96),
                ankle: vec3(0.48, 1.89, 0.92),
                heel: vec3(0.48, 0.0, 0.88),
                toe: vec3(0.58, 0.0, 1.44),
            },
            right_leg: Leg {
                hip: vec3(-0.22, 2.2, -0.02),
                knee: vec3(-0.44, 1.42, 0.3),
                ankle: vec3(-0.46, 1.75, -0.72),
                heel: vec3(-0.46, 0.0, -0.8),
                toe: vec3(-0.5, 0.0, -0.3),
            },
            ..Soldier::rifleman()
        }
    }

    pub fn sniper() -> Soldier {
        Soldier { hold: Hold::Scope, ..Soldier::kneeling() }
    }

    pub fn mortar() -> Soldier {
        let mut s = Soldier::kneeling();
        s.left_leg.knee.x += 0.22;
        s.left_leg.ankle.x += 0.24;
        s.left_leg.heel.x += 0.24;
        s.left_leg.toe.x += 0.24;
        Soldier {
            hold: Hold::Mortar,
            rifle: Frame::new(vec3(-0.06, 4.12, 1.2), vec3(0.0, -0.42, 1.0), vec3(0.0, 1.0, 0.42)),
            head: Frame::new(vec3(0.0, 4.2, 0.24), vec3(0.0, -0.2, 1.0), vec3(0.0, 1.0, 0.15)),
            torso: Frame::new(vec3(0.0, 3.1, 0.08), vec3(0.0, -0.1, 1.0), vec3(0.0, 1.0, 0.14)),
            left_arm: Arm { shoulder: vec3(0.48, 3.56, 0.2), elbow: vec3(0.72, 3.36, 0.8), wrist: vec3(0.2, 3.92, 1.14) },
            right_arm: Arm { shoulder: vec3(-0.48, 3.56, 0.16), elbow: vec3(-0.84, 3.5, 0.72), wrist: vec3(-0.3, 4.04, 1.12) },
            ..s
        }
    }

    fn boot(&self, p: Vec3, ankle: Vec3, toe: Vec3) -> f32 {
        let f = Frame::new(vec3(ankle.x, 0.0, ankle.z), vec3(toe.x - ankle.x, 0.0, toe.z - ankle.z), Vec3::UP);
        let q = f.to(p);
        let mut d = cone(q, vec3(0.0, 0.42, -0.02), vec3(0.0, 0.36, 0.38), 0.17, 0.13);
        d = smin(d, capsule(q, vec3(0.0, 0.42, -0.03), vec3(0.0, 0.78, 0.0), 0.175), 0.1);
        d = smin(d, cuboid(q - vec3(0.0, 0.27, 0.16), vec3(0.165, 0.05, 0.38), 0.045), 0.03);
        d = smin(d, torus_y(q - vec3(0.0, 0.8, 0.0), 0.175, 0.035), 0.03);
        for i in 0..3 {
            let t = i as f32 / 2.0;
            let c = vec3(0.0, 0.5 + t * 0.2, 0.17 - t * 0.02);
            d = smin(d, capsule(q, c - vec3(0.07, 0.0, 0.0), c + vec3(0.07, 0.0, 0.0), 0.018), 0.02);
        }
        d
    }

    fn cloth(&self, p: Vec3) -> f32 {
        let t = self.torso.to(p);
        let mut torso = ellipsoid(t, vec3(0.0, 0.12, 0.0), vec3(0.52, 0.66, 0.37));
        torso = smin(torso, ellipsoid(t, vec3(0.0, 0.42, -0.02), vec3(0.56, 0.3, 0.32)), 0.15);
        torso = smin(torso, ellipsoid(p, vec3(-0.01, 2.36, 0.0), vec3(0.44, 0.4, 0.38)), 0.2);
        torso = smin(torso, cone(p, vec3(0.0, 2.45, 0.01), vec3(-0.01, 3.05, 0.04), 0.415, 0.4), 0.12);
        let skirt = cone(p, vec3(0.0, 2.5, 0.01), vec3(0.0, 2.2, 0.01), 0.41, 0.47).max(2.08 - p.y).max(p.y - 2.62);
        torso = smin(torso, skirt, 0.06);

        let limb = |l: &Leg| {
            let d = smin(cone(p, l.hip, l.knee, 0.33, 0.225), cone(p, l.knee, l.ankle, 0.225, 0.2), 0.06);
            let cuff = vec3(l.ankle.x + 0.01, l.ankle.y + 0.12, l.ankle.z + if l.ankle.z > 0.0 { 0.0 } else { 0.05 });
            smin(d, ellipsoid(p, cuff, vec3(0.235, 0.12, 0.235)), 0.05)
        };
        let legs = smin(limb(&self.left_leg), limb(&self.right_leg), 0.05);
        let sleeve = |a: &Arm| smin(cone(p, a.shoulder, a.elbow, 0.215, 0.17), cone(p, a.elbow, a.wrist, 0.165, 0.125), 0.05);
        let arms = sleeve(&self.left_arm).min(sleeve(&self.right_arm));

        let mut d = smin(torso, legs, 0.1);
        d = smin(d, arms, 0.09);
        d = smin(d, cone(p, vec3(-0.03, 3.66, 0.1), vec3(-0.07, 3.86, 0.16), 0.24, 0.2), 0.07);
        if d < 0.15 {
            let folds = noise(vec3(p.x * 3.2 + p.y * 1.1, p.y * 5.5, p.z * 3.2 - p.y * 0.9));
            let ridge = 1.0 - folds.abs() * 2.4;
            let fine = noise(p * 9.0);
            d -= ridge.max(0.0) * 0.024 + fine * 0.006 - 0.006;
        }
        d
    }

    fn gear(&self, p: Vec3) -> f32 {
        let t = self.torso.to(p);
        let body = ellipsoid(t, vec3(0.0, 0.12, 0.0), vec3(0.52, 0.66, 0.37));
        let belt_shell = (((p.x * p.x) / 1.1 + (p.z - 0.01) * (p.z - 0.01)).sqrt() - 0.45).abs() - 0.02;
        let mut d = smax(belt_shell, (p.y - 2.6).abs() - 0.055, 0.02);
        d = d.min(cuboid(p - vec3(-0.1, 2.6, 0.47), vec3(0.07, 0.065, 0.03), 0.012));

        for s in [-1.0, 1.0] {
            let strap = smax((body - 0.02).abs() - 0.022, (t.x - s * 0.24 - t.y * s * 0.04).abs() - 0.05, 0.015);
            d = d.min(smax(strap, -(t.y + 0.55), 0.02));
        }
        for (x, z) in [(0.33, 0.33), (-0.36, 0.29)] {
            let f = Frame::new(vec3(x, 2.5, z), vec3(x, 0.0, z), Vec3::UP);
            let q = f.to(p);
            d = d.min(cuboid(q - vec3(0.0, 0.0, 0.03), vec3(0.12, 0.14, 0.075), 0.03));
            d = d.min(cuboid(q - vec3(0.0, 0.09, 0.045), vec3(0.128, 0.06, 0.078), 0.02));
        }
        let pack = t - vec3(0.0, 0.2, -0.46);
        let mut bag = cuboid(pack, vec3(0.31, 0.36, 0.15), 0.07);
        bag = smin(bag, cuboid(pack - vec3(0.0, 0.2, -0.02), vec3(0.325, 0.17, 0.165), 0.06), 0.015);
        for s in [-1.0, 1.0] {
            bag = bag.min(cuboid(pack - vec3(s * 0.14, 0.0, -0.165), vec3(0.028, 0.3, 0.018), 0.01));
        }
        let roll_a = self.torso.from(vec3(-0.36, 0.63, -0.45));
        let roll_b = self.torso.from(vec3(0.36, 0.63, -0.45));
        bag = smin(bag, capsule(p, roll_a, roll_b, 0.115), 0.02);
        d = smin(d, bag, 0.03);

        let can = Frame::new(vec3(-0.3, 2.38, -0.4), vec3(-0.6, 0.0, -0.8), Vec3::UP).to(p);
        d = d.min(ellipsoid(can, Vec3::ZERO, vec3(0.16, 0.2, 0.1)));
        d = d.min(cylinder_y(can - vec3(0.0, 0.2, 0.0), 0.045, 0.045, 0.01));
        let holster = Frame::new(vec3(0.46, 2.22, -0.16), vec3(1.0, 0.0, -0.2), Vec3::UP).to(p);
        d.min(cuboid(holster, vec3(0.09, 0.22, 0.05), 0.03))
    }

    fn head(&self, p: Vec3) -> f32 {
        let q = self.head.to(p);
        let mut d = ellipsoid(q, vec3(0.0, 0.05, -0.02), vec3(0.255, 0.33, 0.3));
        d = smin(d, ellipsoid(q, vec3(0.0, -0.17, 0.09), vec3(0.17, 0.14, 0.17)), 0.09);
        d = smin(d, cuboid(q - vec3(0.0, 0.055, 0.265), vec3(0.17, 0.02, 0.025), 0.018), 0.04);
        for s in [-1.0, 1.0] {
            d = smax(d, -sphere(q, vec3(s * 0.095, 0.01, 0.33), 0.055), 0.045);
            d = smin(d, sphere(q, vec3(s * 0.093, 0.005, 0.252), 0.03), 0.015);
            d = smin(d, ellipsoid(q, vec3(s * 0.262, -0.02, -0.01), vec3(0.035, 0.085, 0.06)), 0.025);
            d = smin(d, sphere(q, vec3(s * 0.12, -0.08, 0.2), 0.05), 0.06);
        }
        d = smin(d, cone(q, vec3(0.0, 0.03, 0.28), vec3(0.0, -0.06, 0.335), 0.022, 0.042), 0.035);
        d = smax(d, -capsule(q, vec3(-0.055, -0.165, 0.272), vec3(0.055, -0.165, 0.272), 0.013), 0.02);
        d = smin(d, sphere(q, vec3(0.0, -0.25, 0.2), 0.05), 0.05);
        d = smin(d, capsule(q, vec3(0.0, -0.1, -0.05), vec3(0.03, -0.5, -0.16), 0.17), 0.07);

        let h = q - vec3(0.0, 0.12, -0.03);
        let dome = ellipsoid(h, Vec3::ZERO, vec3(0.39, 0.4, 0.44));
        let level = h.y + 0.03 - h.z * h.z * 0.16 + (h.z - 0.2).max(0.0) * 0.12;
        let mut helmet = smax(dome, -level, 0.03);
        let r = ((h.x / 0.4).powi(2) + (h.z / 0.455).powi(2)).sqrt();
        let brim = smax(((r - 1.0) * 0.42).abs() - 0.042, (level - 0.02).abs() - 0.017, 0.02);
        helmet = smin(helmet, brim, 0.05);
        let band = smax(dome.abs() - 0.014, (level - 0.085).abs() - 0.025, 0.012);
        helmet = helmet.min(band);
        d = d.min(helmet);
        let strap = (((q.x / 0.245).powi(2) + ((q.y + 0.04) / 0.31).powi(2)).sqrt() - 1.0).abs() * 0.24 - 0.012;
        d.min(smax(smax(strap, (q.z - 0.09 + q.y * 0.15).abs() - 0.022, 0.01), q.y, 0.01))
    }

    fn weapon(&self, p: Vec3) -> f32 {
        let q = self.rifle.to(p);
        match self.hold {
            Hold::Rifle => Self::gun(q),
            Hold::Tube => Self::tube(q),
            Hold::Machine => Self::gun(q).min(Self::heavy(q)),
            Hold::Scope => Self::gun(q).min(Self::scope(q)),
            Hold::Mortar => bomb(q).min(Self::pipe(p - vec3(0.0, self.drop, 0.0))),
            Hold::Grenade => {
                let low = self.torso.from(vec3(-0.32, -0.35, -0.76));
                let slung = Frame::new(low, self.torso.from(vec3(0.34, 0.95, -0.7)) - low, self.torso.from(vec3(0.0, 0.0, -1.0)) - self.torso.from(Vec3::ZERO));
                let mut d = grenade(q * (1.0 / 1.45)) * 1.45;
                for (x, y) in [(-0.27, 0.22), (0.27, 0.2)] {
                    d = d.min(grenade((self.torso.to(p) - vec3(x, y, 0.42)) * (1.0 / 0.72)) * 0.72);
                }
                d.min(Self::gun(slung.to(p)))
            }
        }
    }

    fn heavy(q: Vec3) -> f32 {
        let along = |z: f32, r: f32, h: f32| cylinder_y(vec3(q.x, q.z - z, q.y - 0.05), r, h, 0.02);
        let mut d = along(1.2, 0.115, 0.6);
        let ring = q.z / 0.17;
        d += (0.022 - (ring - ring.round()).abs() * 0.17).max(0.0) * 0.7;
        d = d.min(along(1.95, 0.05, 0.3)).min(along(2.22, 0.085, 0.08));
        d = smin(d, cuboid(q - vec3(0.0, 0.05, 0.32), vec3(0.1, 0.13, 0.36), 0.03), 0.03);
        d = d.min(cylinder_y(vec3(q.y + 0.3, q.x, q.z - 0.36), 0.31, 0.13, 0.03));
        for s in [-1.0, 1.0] {
            d = smin(d, capsule(q, vec3(0.0, -0.05, 1.7), vec3(s * 0.2, -0.5, 1.9), 0.035), 0.02);
        }
        d.min(cuboid(q - vec3(0.0, 0.25, 0.3), vec3(0.03, 0.03, 0.22), 0.01))
    }

    fn scope(q: Vec3) -> f32 {
        let along = |z: f32, y: f32, r: f32, h: f32| cylinder_y(vec3(q.x, q.z - z, q.y - y), r, h, 0.015);
        let mut d = along(2.1, 0.06, 0.045, 0.45);
        d = d.min(along(2.5, 0.06, 0.075, 0.09));
        d = d.min(along(0.26, 0.27, 0.06, 0.34));
        d = d.min(along(0.6, 0.27, 0.092, 0.1)).min(along(-0.06, 0.27, 0.082, 0.08));
        for z in [0.12, 0.42] {
            d = smin(d, cuboid(q - vec3(0.0, 0.17, z), vec3(0.035, 0.09, 0.04), 0.01), 0.02);
        }
        d
    }

    fn pipe(p: Vec3) -> f32 {
        let (low, high) = (vec3(0.0, 0.32, 0.78), vec3(0.0, 2.42, 1.42));
        let way = (high - low).normalize();
        let along = (p - low).dot(way);
        let round = (p - low - way * along).length();
        let mut d = smax(round - 0.2, (along - 1.08).abs() - 1.1, 0.03);
        for at in [0.35, 1.55, 2.1] {
            d = smin(d, smax(round - 0.245, (along - at).abs() - 0.05, 0.02), 0.02);
        }
        d = smax(d, -smax(round - 0.13, 1.7 - along, 0.01), 0.02);
        d = smin(d, cylinder_y(p - vec3(0.0, 0.24, 0.72), 0.52, 0.07, 0.03), 0.04);
        let collar = low + way * 1.5;
        for s in [-1.0, 1.0] {
            d = smin(d, capsule(p, collar, vec3(s * 0.48, 0.15, 1.52), 0.05), 0.03);
        }
        d.min(capsule(p, vec3(-0.27, 0.72, 1.44), vec3(0.27, 0.72, 1.44), 0.035))
    }

    fn tube(q: Vec3) -> f32 {
        let along = |z: f32, r: f32, h: f32| cylinder_y(vec3(q.x, q.z - z, q.y), r, h, 0.03);
        let mut d = along(0.15, 0.175, 1.45);
        d = d.min(cone(q, vec3(0.0, 0.0, -1.1), vec3(0.0, 0.0, -1.42), 0.17, 0.27));
        d = smax(d, -cone(q, vec3(0.0, 0.0, -1.2), vec3(0.0, 0.0, -1.7), 0.1, 0.26), 0.02);
        for z in [-0.75, 0.05, 0.95, 1.5] {
            d = smin(d, along(z, 0.205, 0.05), 0.02);
        }
        d = d.min(cone(q, vec3(0.0, 0.0, 1.62), vec3(0.0, 0.0, 2.05), 0.16, 0.03));
        d = smin(d, cone(q, vec3(0.0, -0.15, 0.42), vec3(0.0, -0.46, 0.36), 0.06, 0.05), 0.03);
        d = smin(d, cone(q, vec3(0.0, -0.15, 1.02), vec3(0.0, -0.36, 1.02), 0.06, 0.05), 0.03);
        smin(d, cuboid(q - vec3(0.13, 0.2, 0.62), vec3(0.03, 0.09, 0.09), 0.015), 0.02)
    }

    fn gun(q: Vec3) -> f32 {
        let stock_top = |z: f32| 0.03 + (z + 0.1).min(0.0) * 0.12;
        let sq = q - vec3(0.0, stock_top(q.z) - 0.09, -0.36);
        let taper = 0.105 + (-(q.z + 0.1)).max(0.0) * 0.1;
        let mut d = cuboid(sq, vec3(0.055, taper, 0.29), 0.04) * 0.9;
        d = smin(d, cuboid(q - vec3(0.0, 0.03, 0.1), vec3(0.06, 0.085, 0.28), 0.03), 0.04);
        d = smin(d, cuboid(q - vec3(0.0, 0.02, 0.75), vec3(0.055, 0.065, 0.45), 0.045), 0.03);
        d = smin(d, capsule(q, vec3(0.0, 0.06, 0.8), vec3(0.0, 0.06, 1.86), 0.042), 0.015);
        d = d.min(cylinder_y(vec3(q.x, q.z - 1.84, q.y - 0.06), 0.058, 0.07, 0.015));
        d = d.min(cuboid(q - vec3(0.0, 0.14, 1.74), vec3(0.018, 0.05, 0.035), 0.01));
        d = d.min(cuboid(q - vec3(0.0, 0.14, 0.2), vec3(0.03, 0.035, 0.05), 0.01));
        d = d.min(cuboid(q - vec3(0.0, -0.13, 0.26), vec3(0.045, 0.12, 0.09), 0.02));
        d = d.min(capsule(q, vec3(-0.05, 0.05, 0.1), vec3(-0.13, 0.03, 0.08), 0.022));
        smin(d, cone(q, vec3(0.0, -0.04, -0.03), vec3(0.0, -0.2, -0.12), 0.055, 0.05), 0.03)
    }

    fn fist(&self, p: Vec3, at: Vec3, wrist: Vec3, up: Vec3) -> f32 {
        let q = Frame::new(at, at - wrist, up).to(p);
        let mut d = ellipsoid(q, Vec3::ZERO, vec3(0.125, 0.12, 0.13));
        for i in 0..4 {
            let x = -0.09 + i as f32 * 0.06;
            d = smin(d, capsule(q, vec3(x, 0.07, 0.07), vec3(x, -0.05, 0.12), 0.034), 0.015);
        }
        smin(d, capsule(p, at, wrist, 0.1), 0.05)
    }

    fn hands(&self, p: Vec3) -> f32 {
        let q = self.rifle.to(p);
        let (left, right) = (self.left_arm.wrist, self.right_arm.wrist);
        match self.hold {
            Hold::Rifle | Hold::Machine | Hold::Scope => {}
            Hold::Mortar => {
                let grip = |s: f32| self.rifle.from(vec3(s * 0.17, -0.02, -0.02));
                return self.fist(p, grip(1.0), left, Vec3::UP).min(self.fist(p, grip(-1.0), right, Vec3::UP));
            }
            Hold::Grenade => {
                let way = (left - self.left_arm.elbow).normalize();
                let palm = left + way * 0.16;
                let mut d = self.fist(p, palm, left, Vec3::UP);
                d = smin(d, capsule(p, palm, palm + way * 0.32, 0.042), 0.03);
                return d.min(self.fist(p, right + vec3(0.0, 0.12, 0.0), right, vec3(0.0, 0.0, 1.0)));
            }
            Hold::Tube => {
                let grip = |z: f32| self.rifle.from(vec3(0.0, -0.3, z));
                return self.fist(p, grip(1.02), left, Vec3::UP).min(self.fist(p, grip(0.4), right, Vec3::UP));
            }
        }
        let mut left = ellipsoid(q, vec3(0.04, -0.085, 0.76), vec3(0.11, 0.09, 0.13));
        for i in 0..4 {
            let z = 0.67 + i as f32 * 0.062;
            left = smin(left, capsule(q, vec3(-0.02, -0.09, z), vec3(-0.085, 0.03, z + 0.01), 0.034), 0.015);
        }
        left = smin(left, capsule(q, vec3(0.08, -0.05, 0.78), vec3(0.085, 0.05, 0.86), 0.036), 0.02);
        left = smin(left, capsule(p, self.rifle.from(vec3(0.07, -0.12, 0.74)), self.left_arm.wrist, 0.1), 0.05);
        let mut right = ellipsoid(q, vec3(-0.055, -0.1, -0.06), vec3(0.09, 0.11, 0.11));
        for i in 0..3 {
            let y = -0.06 - i as f32 * 0.06;
            right = smin(right, capsule(q, vec3(-0.05, y, 0.0), vec3(0.055, y - 0.01, 0.02), 0.034), 0.015);
        }
        right = smin(right, capsule(q, vec3(-0.06, -0.03, 0.0), vec3(-0.05, -0.02, 0.13), 0.03), 0.02);
        right = smin(right, capsule(p, self.rifle.from(vec3(-0.06, -0.12, -0.08)), self.right_arm.wrist, 0.1), 0.05);
        left.min(right)
    }

    fn base(&self, p: Vec3) -> f32 {
        let wobble = noise(vec3(p.x * 0.9, 0.0, p.z * 0.9)) * 0.1;
        let r = ((p.x / 1.12).powi(4) + ((p.z - 0.08) / 1.5).powi(4)).powf(0.25);
        let side = (r - 1.0) * 1.05 + wobble + p.y * 0.18;
        let top = p.y - 0.2 - noise(vec3(p.x * 2.2, 7.0, p.z * 2.2)) * 0.012;
        smax(smax(side, top, 0.09), -p.y, 0.02)
    }
}

fn bomb(q: Vec3) -> f32 {
    let mut d = ellipsoid(q, vec3(0.0, 0.0, 0.06), vec3(0.155, 0.155, 0.34));
    d = smin(d, cylinder_y(vec3(q.x, q.z + 0.36, q.y), 0.05, 0.2, 0.01), 0.04);
    for u in [q, vec3(q.y, q.x, q.z)] {
        d = smin(d, cuboid(u - vec3(0.0, 0.0, -0.48), vec3(0.15, 0.022, 0.11), 0.01), 0.02);
    }
    d
}

fn grenade(q: Vec3) -> f32 {
    let mut d = ellipsoid(q, Vec3::ZERO, vec3(0.16, 0.2, 0.16));
    let turn = q.x.atan2(q.z) / std::f32::consts::TAU * 8.0;
    let ring = q.y / 0.09;
    let groove = ((turn - turn.round()).abs() * 0.11).min((ring - ring.round()).abs() * 0.09);
    d += (0.018 - groove).max(0.0) * 0.8;
    d = smin(d, cylinder_y(q - vec3(0.0, 0.22, 0.0), 0.06, 0.06, 0.015), 0.02);
    d = d.min(cuboid(q - vec3(0.07, 0.27, 0.0), vec3(0.1, 0.02, 0.035), 0.01));
    d.min(cuboid(q - vec3(0.17, 0.13, 0.0), vec3(0.018, 0.14, 0.035), 0.01))
}

pub struct Grenade;

impl Model for Grenade {
    fn distance(&self, p: Vec3) -> f32 {
        grenade(p * (1.0 / 2.2)) * 2.2
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-0.45, -0.5, -0.45), vec3(0.5, 0.75, 0.45))
    }
}

pub struct Puff;

impl Model for Puff {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = ellipsoid(p, Vec3::ZERO, vec3(0.62, 0.56, 0.62));
        for i in 0..14 {
            let n = i as f32;
            let y = 1.0 - (n + 0.5) / 7.0;
            let (s, c) = (n * 2.39996).sin_cos();
            let flat = (1.0 - y * y).sqrt();
            let size = 0.3 + 0.12 * (n * 5.7).sin();
            let at = vec3(c * flat, y * 0.85, s * flat) * 0.6;
            d = smin(d, ellipsoid(p, at, vec3(size, size, size)), 0.05);
        }
        let curl = (p.x * 13.0 + (p.y * 9.0).sin() * 1.6).sin() * (p.y * 12.0 + (p.z * 8.0).sin() * 1.6).sin() * (p.z * 13.0 + (p.x * 9.0).sin() * 1.6).sin();
        d - curl * 0.035
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        (0, Paint { color: [255, 255, 255], rough: 0.98, metal: 0.0, team: 1.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.15, -1.1, -1.15), vec3(1.15, 1.1, 1.15))
    }
}

pub struct Rocket;

pub struct Shell;

impl Model for Shell {
    fn distance(&self, p: Vec3) -> f32 {
        bomb(vec3(p.x, p.z, p.y) * (1.0 / 1.9)) * 1.9
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-0.4, -1.25, -0.4), vec3(0.4, 0.85, 0.4))
    }
}

impl Model for Rocket {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = cylinder_y(p, 0.19, 0.55, 0.04);
        d = smin(d, cone(p, vec3(0.0, 0.5, 0.0), vec3(0.0, 1.05, 0.0), 0.24, 0.04), 0.03);
        for q in [p, vec3(p.z, p.y, p.x)] {
            let fin = q - vec3(0.0, -0.45 - q.x.abs() * 0.3, 0.0);
            d = smin(d, cuboid(fin, vec3(0.46, 0.2, 0.035), 0.02), 0.02);
        }
        d
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-0.55, -0.95, -0.55), vec3(0.55, 1.15, 0.55))
    }
}

impl Model for Soldier {
    fn distance(&self, p: Vec3) -> f32 {
        let boots = self
            .boot(p, self.left_leg.heel, self.left_leg.toe)
            .min(self.boot(p, self.right_leg.heel, self.right_leg.toe));
        let q = p + vec3(0.0, self.drop, 0.0);
        let mut d = smin(self.cloth(q), boots, 0.025);
        d = smin(d, self.gear(q), 0.022);
        d = smin(d, self.head(q), 0.03);
        d = smin(d, self.hands(q), 0.025);
        d = smin(d, self.weapon(q), 0.022);
        smin(d, self.base(p), 0.05)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.4, -0.08, -1.65), vec3(1.4, 5.6 - self.drop, if matches!(self.hold, Hold::Scope) { 3.5 } else { 2.95 }))
    }
}

#[derive(Clone, Copy)]
pub enum Part {
    Legs,
    Chest,
    Head,
}

pub struct Wreck {
    pub whole: Solid,
    pub part: Part,
    pub skull: Vec3,
    pub down: f32,
}

impl Model for Wreck {
    fn distance(&self, p: Vec3) -> f32 {
        let d = self.whole.distance(p);
        let waist = Broken::waist(p + vec3(0.0, self.down, 0.0));
        let neck = self.skull.y - 0.43 + noise(vec3(p.x * 5.0, 4.0, p.z * 5.0)) * 0.06 - p.y;
        let skull = smax((p - self.skull).length() - 0.52, neck, 0.02);
        match self.part {
            Part::Legs => smax(d, waist, 0.03),
            Part::Chest => smax(smax(d, -waist, 0.03), -skull, 0.03),
            Part::Head => smax(d, skull, 0.03),
        }
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        self.whole.paint(p)
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        let (low, high) = self.whole.bounds();
        match self.part {
            Part::Legs => (low, vec3(high.x, 2.95 - self.down, high.z)),
            Part::Chest => (vec3(low.x, 2.45 - self.down, low.z), high),
            Part::Head => (self.skull - vec3(0.6, 0.6, 0.6), self.skull + vec3(0.6, 0.6, 0.6)),
        }
    }

    fn exact(&self) -> bool {
        true
    }
}

pub struct Broken {
    pub whole: Soldier,
    pub part: Part,
}

impl Broken {
    fn waist(p: Vec3) -> f32 {
        p.y - 2.68 - noise(vec3(p.x * 3.1, 1.0, p.z * 3.1)) * 0.13
    }

    fn skull(&self, p: Vec3) -> f32 {
        let neck = 3.86 + noise(vec3(p.x * 5.0, 4.0, p.z * 5.0)) * 0.07 - p.y;
        smax((p - self.whole.head.from(Vec3::ZERO) - vec3(0.0, 0.05, 0.0)).length() - 0.57, neck, 0.02)
    }
}

impl Model for Broken {
    fn distance(&self, p: Vec3) -> f32 {
        let d = self.whole.distance(p);
        let p = p + vec3(0.0, self.whole.drop, 0.0);
        match self.part {
            Part::Legs => smax(d, Self::waist(p), 0.03),
            Part::Chest => smax(smax(d, -Self::waist(p), 0.03), -self.skull(p), 0.03),
            Part::Head => smax(d, self.skull(p), 0.03),
        }
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        self.whole.paint(p)
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        let low = vec3(0.0, self.whole.drop, 0.0);
        let c = self.whole.head.from(Vec3::ZERO) - low;
        let (_, high) = self.whole.bounds();
        match self.part {
            Part::Legs => (vec3(-1.4, -0.08, -1.65), vec3(1.4, 2.95 - self.whole.drop, 1.8)),
            Part::Chest => (vec3(-1.4, 2.45, -1.65) - low, vec3(1.1, high.y, high.z)),
            Part::Head => (c - vec3(0.68, 0.55, 0.68), c + vec3(0.68, 0.68, 0.68)),
        }
    }
}
