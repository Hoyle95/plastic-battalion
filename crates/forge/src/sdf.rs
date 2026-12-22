use kit::math::{Vec3, vec3};

pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

pub fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

pub fn sphere(p: Vec3, c: Vec3, r: f32) -> f32 {
    (p - c).length() - r
}

pub fn ellipsoid(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    let q = p - c;
    let k0 = vec3(q.x / r.x, q.y / r.y, q.z / r.z).length();
    let k1 = vec3(q.x / (r.x * r.x), q.y / (r.y * r.y), q.z / (r.z * r.z)).length();
    if k1 < 1e-6 { -r.x.min(r.y).min(r.z) } else { k0 * (k0 - 1.0) / k1 }
}

pub fn cone(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let ba = b - a;
    let l2 = ba.dot(ba);
    let rr = ra - rb;
    let a2 = l2 - rr * rr;
    let il2 = 1.0 / l2;
    let pa = p - a;
    let y = pa.dot(ba);
    let z = y - l2;
    let xv = pa * l2 - ba * y;
    let x2 = xv.dot(xv);
    let y2 = y * y * l2;
    let z2 = z * z * l2;
    let k = rr.signum() * rr * rr * x2;
    if z.signum() * a2 * z2 > k {
        return (x2 + z2).sqrt() * il2 - rb;
    }
    if y.signum() * a2 * y2 < k {
        return (x2 + y2).sqrt() * il2 - ra;
    }
    ((x2 * a2 * il2).sqrt() + y * rr) * il2 - ra
}

pub fn capsule(p: Vec3, a: Vec3, b: Vec3, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = (pa.dot(ba) / ba.dot(ba)).clamp(0.0, 1.0);
    (pa - ba * h).length() - r
}

pub fn cuboid(p: Vec3, half: Vec3, r: f32) -> f32 {
    let q = p.abs() - half + vec3(r, r, r);
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - r
}

pub fn cylinder_y(p: Vec3, r: f32, h: f32, round: f32) -> f32 {
    let dx = (p.x * p.x + p.z * p.z).sqrt() - r + round;
    let dy = p.y.abs() - h + round;
    dx.max(dy).min(0.0) + (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() - round
}

pub fn torus_y(p: Vec3, r: f32, t: f32) -> f32 {
    let q = (p.x * p.x + p.z * p.z).sqrt() - r;
    (q * q + p.y * p.y).sqrt() - t
}

pub struct Frame {
    origin: Vec3,
    x: Vec3,
    y: Vec3,
    z: Vec3,
}

impl Frame {
    pub fn new(origin: Vec3, forward: Vec3, up: Vec3) -> Frame {
        let z = forward.normalize();
        let x = up.cross(z).normalize();
        Frame { origin, x, y: z.cross(x), z }
    }
    pub fn to(&self, p: Vec3) -> Vec3 {
        let q = p - self.origin;
        vec3(q.dot(self.x), q.dot(self.y), q.dot(self.z))
    }
    pub fn from(&self, p: Vec3) -> Vec3 {
        self.origin + self.x * p.x + self.y * p.y + self.z * p.z
    }
}

fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x.wrapping_mul(374761393)) ^ (y.wrapping_mul(668265263)) ^ (z.wrapping_mul(1274126177));
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1274126177);
    ((h ^ ((h as u32) >> 16) as i32) as u32) as f32 / u32::MAX as f32
}

pub fn noise(p: Vec3) -> f32 {
    let (fx, fy, fz) = (p.x.floor(), p.y.floor(), p.z.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty, tz) = (s(p.x - fx), s(p.y - fy), s(p.z - fz));
    let (x, y, z) = (fx as i32, fy as i32, fz as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let edge = |dy: i32, dz: i32| mix(hash(x, y + dy, z + dz), hash(x + 1, y + dy, z + dz), tx);
    mix(mix(edge(0, 0), edge(1, 0), ty), mix(edge(0, 1), edge(1, 1), ty), tz) * 2.0 - 1.0
}
