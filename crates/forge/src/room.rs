use kit::math::{Vec3, smoothstep, vec3};

const LO: Vec3 = vec3(-190.0, -75.0, -240.0);
const HI: Vec3 = vec3(230.0, 175.0, 200.0);
pub const LEVELS: usize = 7;
pub const LIT_SIZE: usize = 128;
pub const VIEW_SIZE: usize = 256;

fn within(a: f32, lo: f32, hi: f32, soft: f32) -> f32 {
    smoothstep(lo - soft, lo + soft, a) * (1.0 - smoothstep(hi - soft, hi + soft, a))
}

fn room(d: Vec3, table: bool) -> Vec3 {
    let axis = |o: f32, v: f32| if v.abs() < 1e-6 { 1e9 } else { o / v };
    let t = [
        axis(if d.x > 0.0 { HI.x } else { LO.x }, d.x),
        axis(if d.y > 0.0 { HI.y } else { LO.y }, d.y),
        axis(if d.z > 0.0 { HI.z } else { LO.z }, d.z),
    ];
    if table && d.y < 0.0 {
        let hit = d * (4.0 / -d.y.min(-1e-4));
        let falloff = (-hit.length() * 0.012).exp();
        let lit = vec3(0.62, 0.36, 0.17) * (0.4 + 1.3 * falloff);
        let edge = 1.0 - smoothstep(90.0, 160.0, hit.length());
        if edge > 0.0 {
            return lit * edge + room(d, false) * (1.0 - edge);
        }
    }
    let near = t[0].min(t[1]).min(t[2]);
    let p = d * near;
    let up = (p.y - LO.y) / (HI.y - LO.y);
    let corner = |a: f32, b: f32| 1.0 - 0.35 * (-(a.min(b)) / 25.0).exp();
    if near == t[1] {
        let shade = corner((p.x - LO.x).min(HI.x - p.x), (p.z - LO.z).min(HI.z - p.z));
        if d.y > 0.0 {
            return vec3(0.95, 0.9, 0.82) * (0.62 * shade + 0.5 * (-(p.x - LO.x) / 120.0).exp());
        }
        let sun = within(p.x, -110.0, 10.0, 12.0) * within(p.z, -70.0, 60.0, 12.0);
        let rug = within(p.x.hypot(p.z + 20.0), -1.0, 130.0, 3.0);
        let floor = vec3(0.36, 0.22, 0.12).lerp(vec3(0.52, 0.16, 0.12), rug);
        return floor * (0.45 * shade + sun * 2.6);
    }
    if near == t[0] && d.x < 0.0 {
        let panes = window(p.y, p.z);
        let sky = vec3(0.62, 0.82, 1.12).lerp(vec3(1.25, 1.2, 1.05), 1.0 - up) * 9.0;
        let frame = within(p.y, -8.0, 158.0, 1.5) * within(p.z, -98.0, 98.0, 1.5);
        let wall = vec3(0.2, 0.34, 0.45) * 0.4;
        return wall.lerp(vec3(0.8, 0.78, 0.72), frame).lerp(sky, panes);
    }
    let (along, wall_end) = if near == t[0] { (p.z, HI.z - LO.z) } else { (p.x, HI.x - LO.x) };
    let shade = corner((along + wall_end * 0.5).abs().min(200.0), (p.y - LO.y).min(HI.y - p.y));
    let glow = if near == t[0] { 0.95 } else { 0.55 + 0.45 * (-(p.x - LO.x) / 140.0).exp() };
    let mut color = vec3(0.3, 0.52, 0.66);
    let stripe = 0.5 + 0.5 * (along * 0.26).sin();
    color = color.lerp(vec3(0.4, 0.62, 0.74), smoothstep(0.3, 0.7, stripe));
    if p.y < -28.0 {
        color = vec3(0.82, 0.78, 0.68);
    }
    if near == t[2] && d.z < 0.0 {
        let shelf = within(p.x, -90.0, 90.0, 1.0) * within(p.y, 20.0, 92.0, 1.0);
        if shelf > 0.0 {
            let row = ((p.y - 20.0) / 24.0).floor();
            let y = (p.y - 20.0) - row * 24.0;
            let slot = ((p.x + 90.0) / 7.0 + row * 1.7).floor();
            let r = (slot * 12.99 + row * 78.2).sin() * 43758.547;
            let r = r - r.floor();
            let palette = [
                vec3(0.72, 0.12, 0.08), vec3(0.9, 0.58, 0.1), vec3(0.1, 0.32, 0.6),
                vec3(0.14, 0.46, 0.2), vec3(0.85, 0.8, 0.68), vec3(0.45, 0.16, 0.42),
            ];
            let filled = y > 2.0 && y < 12.0 + r * 9.0;
            let back = if filled { palette[(r * 5.99) as usize] } else { vec3(0.3, 0.18, 0.1) };
            let wood = if y < 2.0 { vec3(0.62, 0.4, 0.22) } else { back };
            color = color.lerp(wood, shelf);
        }
        let lamp = (p.x - 128.0).hypot(p.y - 40.0);
        color = color.lerp(vec3(3.4, 2.1, 0.9), 1.0 - smoothstep(16.0, 24.0, lamp));
    }
    if near == t[0] {
        let poster = within(p.z, -70.0, 10.0, 1.0) * within(p.y, 25.0, 130.0, 1.0);
        let art = vec3(0.85, 0.3, 0.12).lerp(vec3(0.95, 0.75, 0.3), smoothstep(25.0, 130.0, p.y));
        color = color.lerp(art, poster);
    }
    color * (glow * shade)
}

pub fn window(y: f32, z: f32) -> f32 {
    let mut open = within(y, 0.0, 150.0, 0.6) * within(z, -90.0, 90.0, 0.6);
    for bar in [-45.0, 0.0, 45.0] {
        open *= 1.0 - within(z, bar - 2.5, bar + 2.5, 0.4);
    }
    for bar in [50.0, 100.0] {
        open *= 1.0 - within(y, bar - 2.5, bar + 2.5, 0.4);
    }
    open
}

fn direction(face: usize, u: f32, v: f32) -> Vec3 {
    match face {
        0 => vec3(1.0, -v, -u),
        1 => vec3(-1.0, -v, u),
        2 => vec3(u, 1.0, v),
        3 => vec3(u, -1.0, -v),
        4 => vec3(u, -v, 1.0),
        _ => vec3(-u, -v, -1.0),
    }
    .normalize()
}

fn pack(c: Vec3) -> u32 {
    let peak = c.max_element().clamp(1e-6, 65408.0);
    let e = (peak.log2().floor() as i32 + 1).max(-15);
    let s = 2f32.powi(9 - e);
    let q = |v: f32| ((v * s + 0.5) as u32).min(511);
    q(c.x) | q(c.y) << 9 | q(c.z) << 18 | ((e + 15) as u32) << 27
}

fn cube(size: usize, shade: impl Fn(Vec3) -> Vec3 + Sync) -> Vec<u8> {
    let mut texels = vec![0u32; size * size * 6];
    std::thread::scope(|s| {
        for (row, out) in texels.chunks_mut((size * 3).div_ceil(8) * size).enumerate() {
            let shade = &shade;
            s.spawn(move || {
                let first = row * (size * 3).div_ceil(8) * size;
                for (i, t) in out.iter_mut().enumerate() {
                    let i = first + i;
                    let uv = |k: usize| (k as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                    *t = pack(shade(direction(i / (size * size), uv(i % size), uv(i / size % size))));
                }
            });
        }
    });
    texels.iter().flat_map(|t| t.to_le_bytes()).collect()
}

fn basis(n: Vec3) -> (Vec3, Vec3) {
    let side = if n.y.abs() < 0.9 { Vec3::UP } else { vec3(1.0, 0.0, 0.0) };
    let t = side.cross(n).normalize();
    (t, n.cross(t))
}

pub fn bake() -> Vec<u8> {
    let mut out = Vec::new();
    let count = 40_000;
    let mut sh = [Vec3::ZERO; 9];
    for i in 0..count {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
        let r = (1.0 - y * y).sqrt();
        let phi = i as f32 * 2.399_963_1;
        let d = vec3(r * phi.cos(), y, r * phi.sin());
        let l = room(d, true) * (4.0 * std::f32::consts::PI / count as f32);
        let b = [
            0.282095, 0.488603 * d.y, 0.488603 * d.z, 0.488603 * d.x, 1.092548 * d.x * d.y,
            1.092548 * d.y * d.z, 0.315392 * (3.0 * d.z * d.z - 1.0), 1.092548 * d.x * d.z,
            0.546274 * (d.x * d.x - d.y * d.y),
        ];
        for (s, b) in sh.iter_mut().zip(b) {
            *s += l * b;
        }
    }
    let band = [1.0, 0.666667, 0.666667, 0.666667, 0.25, 0.25, 0.25, 0.25, 0.25];
    for (s, a) in sh.iter().zip(band) {
        for v in [s.x * a, s.y * a, s.z * a, 0.0] {
            out.extend(v.to_le_bytes());
        }
    }
    for level in 0..LEVELS {
        let size = LIT_SIZE >> level;
        let rough = (level as f32 / (LEVELS - 1) as f32).powi(2).max(0.0004);
        out.extend(cube(size, |n| {
            if level == 0 {
                return room(n, true);
            }
            let (t, b) = basis(n);
            let samples = 1024;
            let mut sum = Vec3::ZERO;
            let mut weight = 0.0;
            for i in 0..samples {
                let u = (i as f32 + 0.5) / samples as f32;
                let phi = i as f32 * 2.399_963_1;
                let cos = ((1.0 - u) / (1.0 + (rough * rough - 1.0) * u)).sqrt();
                let sin = (1.0 - cos * cos).max(0.0).sqrt();
                let h = t * (sin * phi.cos()) + b * (sin * phi.sin()) + n * cos;
                let l = h * (2.0 * n.dot(h)) - n;
                let w = n.dot(l);
                if w > 0.0 {
                    sum += room(l, true) * w;
                    weight += w;
                }
            }
            sum * (1.0 / weight)
        }));
    }
    out.extend(cube(VIEW_SIZE, |d| {
        let (t, b) = basis(d);
        let mut sum = Vec3::ZERO;
        for i in 0..32 {
            let r = ((i as f32 + 0.5) / 32.0).sqrt() * 0.022;
            let phi = i as f32 * 2.399_963_1;
            sum += room((d + t * (r * phi.cos()) + b * (r * phi.sin())).normalize(), false);
        }
        sum * (1.0 / 32.0)
    }));
    out
}
