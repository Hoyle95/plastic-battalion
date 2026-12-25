use crate::base::{Brick, Cut};
use crate::mesher::{Model, frame_of, occlusion, thickness};
use kit::math::{Vec3, vec3};
use kit::mesh::{Vertex, encode_normal};
use std::collections::HashMap;
use std::f32::consts::TAU;

const EDGE: f32 = 0.022;
const WALL: f32 = 0.13;
const LID: f32 = 0.16;
const STUD: f32 = 0.27;
const RISE: f32 = 0.2;
pub const TUCK: f32 = 0.4;
const TUBE: [f32; 2] = [0.34, 0.24];

type Corner = (Vec3, Vec3);

#[derive(Default)]
struct Mould {
    corners: Vec<Corner>,
    known: HashMap<[i32; 6], u16>,
    indices: Vec<u16>,
}

impl Mould {
    fn corner(&mut self, (p, n): Corner) -> u16 {
        let key = [p.x, p.y, p.z, n.x, n.y, n.z].map(|v| (v * 8192.0).round() as i32);
        *self.known.entry(key).or_insert_with(|| {
            self.corners.push((p, n));
            (self.corners.len() - 1) as u16
        })
    }

    fn fill(&mut self, loop_of: &[Corner]) {
        for k in 1..loop_of.len() - 1 {
            let [a, b, c] = [loop_of[0], loop_of[k], loop_of[k + 1]];
            let way = (b.0 - a.0).cross(c.0 - a.0);
            if way.length() < 1e-7 {
                continue;
            }
            let order = if way.dot(a.1 + b.1 + c.1) > 0.0 { [a, b, c] } else { [a, c, b] };
            for corner in order {
                let i = self.corner(corner);
                self.indices.push(i);
            }
        }
    }

    fn lathe(&mut self, center: Vec3, angles: &[f32], from: [f32; 4], to: [f32; 4]) {
        let at = |angle: f32, [r, y, out, up]: [f32; 4]| {
            let (s, c) = angle.sin_cos();
            (center + vec3(c * r, y, s * r), vec3(c * out, up, s * out))
        };
        for (k, &a) in angles.iter().enumerate() {
            let b = angles[(k + 1) % angles.len()];
            self.fill(&[at(a, from), at(b, from), at(b, to), at(a, to)]);
        }
    }

    fn knob(&mut self, center: Vec3, angles: &[f32], edge: f32) {
        self.lathe(center, angles, [STUD, 0.0, 1.0, 0.0], [STUD, RISE - edge, 1.0, 0.0]);
        if edge > 0.0 {
            self.lathe(center, angles, [STUD, RISE - edge, 1.0, 0.0], [STUD - edge, RISE, 0.0, 1.0]);
        }
        let top: Vec<Corner> = angles.iter().map(|a| (center + vec3(a.cos() * (STUD - edge), RISE, a.sin() * (STUD - edge)), Vec3::UP)).collect();
        self.fill(&top);
    }

    fn stud(&mut self, center: Vec3, sides: usize, corners: &[Vec3], reach: &dyn Fn(Vec3) -> f32) -> Vec<Vec3> {
        let mut angles: Vec<f32> = (0..sides).map(|k| k as f32 / sides as f32 * TAU).collect();
        angles.extend(corners.iter().map(|&c| (c.z - center.z).atan2(c.x - center.x).rem_euclid(TAU)));
        angles.sort_by(f32::total_cmp);
        angles.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        let way = |a: f32| vec3(a.cos(), 0.0, a.sin());
        let rim: Vec<Vec3> = angles.iter().map(|&a| center + way(a) * reach(way(a))).collect();
        for k in 0..angles.len() {
            let next = (k + 1) % angles.len();
            let foot = |k: usize| (center + way(angles[k]) * STUD, Vec3::UP);
            self.fill(&[foot(k), foot(next), (rim[next], Vec3::UP), (rim[k], Vec3::UP)]);
        }
        self.knob(center, &angles, if sides > 10 { EDGE } else { 0.0 });
        rim
    }

    fn prism(&mut self, section: &[[f32; 2]], wide: f32, edge: f32, inward: bool, skip: &dyn Fn(Vec3) -> bool) -> Vec<Vec<Vec3>> {
        let n = section.len();
        let point = |i: usize, side: usize| vec3(section[i % n][0], section[i % n][1], if side == 1 { wide } else { -wide });
        let mut faces: Vec<Vec<(usize, usize)>> = vec![(0..n).map(|i| (i, 0)).collect(), (0..n).map(|i| (i, 1)).collect()];
        faces.extend((0..n).map(|i| vec![(i, 0), ((i + 1) % n, 0), ((i + 1) % n, 1), (i, 1)]));
        let middle = (0..n).fold(Vec3::ZERO, |sum, i| sum + point(i, 0) + point(i, 1)) * (0.5 / n as f32);
        let mut insets: Vec<HashMap<(usize, usize), Corner>> = Vec::new();
        let mut kept = Vec::new();
        for face in &faces {
            let spots: Vec<Vec3> = face.iter().map(|&(i, s)| point(i, s)).collect();
            let mut normal = (spots[1] - spots[0]).cross(spots[2] - spots[0]).normalize();
            if normal.dot(spots[0] - middle) < 0.0 {
                normal = normal * -1.0;
            }
            let shown = if inward { normal * -1.0 } else { normal };
            let count = spots.len();
            let inset: Vec<Corner> = (0..count)
                .map(|k| {
                    let (a, b) = ((spots[(k + count - 1) % count] - spots[k]).normalize(), (spots[(k + 1) % count] - spots[k]).normalize());
                    (spots[k] + (a + b) * (edge / a.cross(b).length()), shown)
                })
                .collect();
            if skip(normal) {
                kept.push(inset.iter().map(|c| c.0).collect());
            } else {
                self.fill(&inset);
            }
            insets.push(face.iter().copied().zip(inset).collect());
        }
        if edge > 0.0 {
            for f in 0..faces.len() {
                for g in f + 1..faces.len() {
                    let shared: Vec<_> = faces[f].iter().filter(|v| insets[g].contains_key(v)).collect();
                    if let [v, w] = shared[..] {
                        self.fill(&[insets[f][v], insets[f][w], insets[g][w], insets[g][v]]);
                    }
                }
            }
            for i in 0..n {
                for s in 0..2 {
                    let around: Vec<Corner> = insets.iter().filter_map(|m| m.get(&(i, s)).copied()).collect();
                    self.fill(&around);
                }
            }
        }
        kept
    }
}

fn circle(sides: usize) -> Vec<f32> {
    (0..sides).map(|k| k as f32 / sides as f32 * TAU).collect()
}

fn span(points: &[Vec3]) -> (Vec3, Vec3) {
    points.iter().fold((points[0], points[0]), |(a, b), p| (vec3(a.x.min(p.x), a.y, a.z.min(p.z)), vec3(b.x.max(p.x), b.y, b.z.max(p.z))))
}

fn shape(brick: &Brick, sides: usize, open: bool) -> Mould {
    let mut m = Mould::default();
    let size = brick.size();
    let (x, y, z) = (size.x, size.y, size.z);
    let down = vec3(0.0, -1.0, 0.0);
    let ceiling = y - LID;
    if matches!(brick.cut, Cut::Round) {
        let edge = x - EDGE;
        let mut rim = Vec::new();
        for [sx, sz] in [[-1.0, -1.0], [-1.0, 1.0], [1.0, -1.0], [1.0, 1.0]] {
            let center = vec3(sx * TUCK, y, sz * TUCK);
            let reach = |way: Vec3| {
                let along = center.x * way.x + center.z * way.z;
                let mut far = -along + (along * along - 2.0 * TUCK * TUCK + edge * edge).sqrt();
                for (c, w) in [(center.x, way.x), (center.z, way.z)] {
                    if c * w < 0.0 {
                        far = far.min(-c / w);
                    }
                }
                far
            };
            let corners = [vec3(0.0, y, 0.0), vec3(sx * edge, y, 0.0), vec3(0.0, y, sz * edge)];
            rim.extend(m.stud(center, sides, &corners, &reach));
        }
        let mut angles: Vec<f32> = rim.iter().filter(|p| p.x.hypot(p.z) > edge - 1e-3).map(|p| p.z.atan2(p.x).rem_euclid(TAU)).collect();
        angles.sort_by(f32::total_cmp);
        angles.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        if TAU - angles[angles.len() - 1] < 1e-3 {
            angles.pop();
        }
        let mut ring = |from, to| m.lathe(Vec3::ZERO, &angles, from, to);
        ring([edge, y, 0.0, 1.0], [x, y - EDGE, 1.0, 0.0]);
        let steps = [y - EDGE, y - 0.06, y - 0.14, y - 0.3, EDGE - y];
        for pair in steps.windows(2) {
            ring([x, pair[0], 1.0, 0.0], [x, pair[1], 1.0, 0.0]);
        }
        ring([x, EDGE - y, 1.0, 0.0], [edge, -y, 0.0, -1.0]);
        let inner = if open { x - WALL } else { 0.0 };
        ring([edge, -y, 0.0, -1.0], [inner, -y, 0.0, -1.0]);
        if open {
            ring([inner, -y, -1.0, 0.0], [inner, ceiling, -1.0, 0.0]);
            ring([inner, ceiling, 0.0, -1.0], [0.0, ceiling, 0.0, -1.0]);
        }
    } else {
        let slope = y * 0.714 + 0.03;
        let section = |x: f32, top: f32, slope: f32| match brick.cut {
            Cut::Roof => vec![[-x, -y], [x, -y], [x, (slope - x * 0.7) / 0.714], [(slope - top * 0.714) / 0.7, top], [-x, top]],
            _ => vec![[-x, -y], [x, -y], [x, top], [-x, top]],
        };
        let kept = m.prism(&section(x, y, slope), z, EDGE, false, &|n| open && n.y.abs() > 0.99);
        let is_top = |face: &&Vec<Vec3>| face[0].y > 0.0;
        let (low, high) = kept.iter().find(is_top).map_or((Vec3::ZERO, Vec3::ZERO), |f| span(f));
        let long = if matches!(brick.cut, Cut::Roof) { 1 } else { brick.long };
        for i in 0..long {
            for k in 0..brick.wide {
                let center = vec3((i as f32 * 2.0 - brick.long as f32 + 1.0) * 0.45, y, (k as f32 * 2.0 - brick.wide as f32 + 1.0) * 0.45);
                if !open {
                    m.knob(center, &circle(sides), 0.0);
                    continue;
                }
                let near = vec3(if i == 0 { low.x } else { center.x - 0.45 }, y, if k == 0 { low.z } else { center.z - 0.45 });
                let far = vec3(if i + 1 == long { high.x } else { center.x + 0.45 }, y, if k + 1 == brick.wide { high.z } else { center.z + 0.45 });
                let reach = |way: Vec3| {
                    let limit = |w: f32, c: f32, a: f32, b: f32| if w.abs() < 1e-6 { f32::MAX } else { (if w > 0.0 { b - c } else { a - c }) / w };
                    limit(way.x, center.x, near.x, far.x).min(limit(way.z, center.z, near.z, far.z))
                };
                m.stud(center, sides, &[near, far, vec3(near.x, y, far.z), vec3(far.x, y, near.z)], &reach);
            }
        }
        if open {
            let (low, high) = span(kept.iter().find(|f| !is_top(f)).unwrap());
            let (ix, iz) = (x - WALL, z - WALL);
            m.prism(&section(ix, ceiling, slope - WALL), iz, 0.0, true, &|n| n.y < -0.99);
            let outer = [vec3(low.x, -y, low.z), vec3(high.x, -y, low.z), vec3(high.x, -y, high.z), vec3(low.x, -y, high.z)];
            let inner = [vec3(-ix, -y, -iz), vec3(ix, -y, -iz), vec3(ix, -y, iz), vec3(-ix, -y, iz)];
            for k in 0..4 {
                let next = (k + 1) % 4;
                m.fill(&[outer[k], outer[next], inner[next], inner[k]].map(|p| (p, down)));
            }
        }
    }
    if open && brick.long > 1 && brick.wide > 1 && !matches!(brick.cut, Cut::Roof) {
        let angles = circle(sides);
        for i in 1..brick.long {
            for k in 1..brick.wide {
                let center = vec3((i as f32 * 2.0 - brick.long as f32) * 0.45, 0.0, (k as f32 * 2.0 - brick.wide as f32) * 0.45);
                let [out, hole] = TUBE;
                m.lathe(center, &angles, [out, -y, 1.0, 0.0], [out, ceiling, 1.0, 0.0]);
                m.lathe(center, &angles, [out, -y, 0.0, -1.0], [hole, -y, 0.0, -1.0]);
                m.lathe(center, &angles, [hole, -y, -1.0, 0.0], [hole, ceiling, -1.0, 0.0]);
            }
        }
    }
    m
}

pub fn build(brick: &Brick) -> Vec<(Vec<Vertex>, Vec<u16>)> {
    let (center, extent) = frame_of(brick);
    [(24, true), (14, true), (8, true), (6, false)]
        .into_iter()
        .map(|(sides, open)| {
            let mould = shape(brick, sides, open);
            let vertices = mould.corners.iter().map(|&(p, n)| {
                let q = (p - center) * (32767.0 / extent);
                let paint = brick.paint(p).1;
                Vertex {
                    position: [q.x, q.y, q.z].map(|c| c.round().clamp(-32767.0, 32767.0) as i16),
                    thickness: (thickness(brick, p, n, 2.0) * 32767.0) as u16,
                    normal: encode_normal(n),
                    color: [paint.color[0], paint.color[1], paint.color[2], (occlusion(brick, p, n, 0.6) * 255.0) as u8],
                    surface: [(paint.rough * 255.0) as u8, 0, 255, 255],
                }
            });
            (vertices.collect(), mould.indices)
        })
        .collect()
}
