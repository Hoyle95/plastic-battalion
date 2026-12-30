use std::collections::HashMap;
use kit::math::{Vec3, vec3};
use kit::mesh::{Vertex, encode_normal};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[derive(Clone, Copy)]
pub struct Paint {
    pub color: [u8; 3],
    pub rough: f32,
    pub metal: f32,
    pub team: f32,
}

pub trait Model: Sync {
    fn distance(&self, p: Vec3) -> f32;
    fn paint(&self, p: Vec3) -> (u32, Paint);
    fn bounds(&self) -> (Vec3, Vec3);
    fn exact(&self) -> bool {
        false
    }
}

pub struct Bold<'a> {
    pub model: &'a dyn Model,
    pub grow: f32,
}

impl Model for Bold<'_> {
    fn distance(&self, p: Vec3) -> f32 {
        self.model.distance(p) - self.grow
    }
    fn paint(&self, p: Vec3) -> (u32, Paint) {
        self.model.paint(p)
    }
    fn bounds(&self) -> (Vec3, Vec3) {
        self.model.bounds()
    }
    fn exact(&self) -> bool {
        self.model.exact()
    }
}

pub struct Raw {
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

pub fn gradient(m: &dyn Model, p: Vec3, e: f32) -> Vec3 {
    let d = |x: f32, y: f32, z: f32| m.distance(p + vec3(x, y, z));
    vec3(
        d(e, 0.0, 0.0) - d(-e, 0.0, 0.0),
        d(0.0, e, 0.0) - d(0.0, -e, 0.0),
        d(0.0, 0.0, e) - d(0.0, 0.0, -e),
    )
    .normalize()
}

const BLOCK: usize = 8;

pub fn surface_nets(m: &dyn Model, cell: f32) -> Raw {
    let (lo, hi) = m.bounds();
    let edge = vec3(1.5, 1.5, 1.5) * cell;
    let (lo, hi) = (lo - edge, hi + edge);
    let size = hi - lo;
    let n = [(size.x / cell) as usize + 2, (size.y / cell) as usize + 2, (size.z / cell) as usize + 2];
    let stride = [1, n[0], n[0] * n[1]];
    let mut field = vec![0f32; n[0] * n[1] * n[2]];
    let threads = std::thread::available_parallelism().map_or(4, |v| v.get());
    let slabs = n[2].div_ceil(threads);
    std::thread::scope(|s| {
        for (t, chunk) in field.chunks_mut(slabs * stride[2]).enumerate() {
            s.spawn(move || {
                let at = |x: usize, y: usize, z: usize| lo + vec3(x as f32, y as f32, z as f32) * cell;
                if m.exact() {
                    let deep = chunk.len() / stride[2];
                    for (z0, y0, x0) in (0..deep).step_by(BLOCK).flat_map(|z| (0..n[1]).step_by(BLOCK).flat_map(move |y| (0..n[0]).step_by(BLOCK).map(move |x| (z, y, x)))) {
                        let middle = at(x0, y0, z0 + t * slabs) + vec3(1.0, 1.0, 1.0) * (cell * BLOCK as f32 * 0.5);
                        let whole = m.distance(middle);
                        let far = whole.abs() > cell * (BLOCK as f32 * 0.87 + 2.0);
                        for (z, y, x) in (z0..(z0 + BLOCK).min(deep)).flat_map(|z| (y0..(y0 + BLOCK).min(n[1])).flat_map(move |y| (x0..(x0 + BLOCK).min(n[0])).map(move |x| (z, y, x)))) {
                            chunk[x + y * stride[1] + z * stride[2]] = if far { whole } else { m.distance(at(x, y, z + t * slabs)) };
                        }
                    }
                    return;
                }
                for (i, v) in chunk.iter_mut().enumerate() {
                    let z = i / stride[2] + t * slabs;
                    let y = i % stride[2] / n[0];
                    let x = i % n[0];
                    *v = m.distance(lo + vec3(x as f32, y as f32, z as f32) * cell);
                }
            });
        }
    });
    let mut ids = vec![u32::MAX; field.len()];
    let mut raw = Raw { positions: Vec::new(), triangles: Vec::new() };
    for z in 0..n[2] - 1 {
        for y in 0..n[1] - 1 {
            for x in 0..n[0] - 1 {
                let base = x + y * stride[1] + z * stride[2];
                let mut d = [0f32; 8];
                let mut mask = 0;
                for (c, v) in d.iter_mut().enumerate() {
                    *v = field[base + (c & 1) + (c >> 1 & 1) * stride[1] + (c >> 2) * stride[2]];
                    mask |= ((*v < 0.0) as u32) << c;
                }
                if mask == 0 || mask == 255 {
                    continue;
                }
                let corner = |c: usize| vec3((c & 1) as f32, (c >> 1 & 1) as f32, (c >> 2) as f32);
                let mut sum = Vec3::ZERO;
                let mut count = 0.0;
                for a in 0..8usize {
                    for bit in [1usize, 2, 4] {
                        let b = a | bit;
                        if a != b && (d[a] < 0.0) != (d[b] < 0.0) {
                            sum += corner(a).lerp(corner(b), d[a] / (d[a] - d[b]));
                            count += 1.0;
                        }
                    }
                }
                ids[base] = raw.positions.len() as u32;
                raw.positions.push(lo + (vec3(x as f32, y as f32, z as f32) + sum * (1.0 / count)) * cell);
            }
        }
    }
    for z in 1..n[2] - 1 {
        for y in 1..n[1] - 1 {
            for x in 1..n[0] - 1 {
                let at = x + y * stride[1] + z * stride[2];
                for axis in 0..3 {
                    let inside = field[at] < 0.0;
                    if inside == (field[at + stride[axis]] < 0.0) {
                        continue;
                    }
                    let (u, v) = (stride[(axis + 1) % 3], stride[(axis + 2) % 3]);
                    let q = [ids[at - u - v], ids[at - v], ids[at], ids[at - u]];
                    if inside {
                        raw.triangles.push([q[0], q[1], q[2]]);
                        raw.triangles.push([q[0], q[2], q[3]]);
                    } else {
                        raw.triangles.push([q[0], q[2], q[1]]);
                        raw.triangles.push([q[0], q[3], q[2]]);
                    }
                }
            }
        }
    }
    for p in &mut raw.positions {
        *p = project(m, *p, cell);
    }
    raw
}

fn project(m: &dyn Model, p: Vec3, limit: f32) -> Vec3 {
    let mut q = p;
    for _ in 0..3 {
        let d = m.distance(q).clamp(-limit, limit);
        q = q - gradient(m, q, limit * 0.1) * (d * 0.8);
    }
    if (q - p).length() < limit * 1.5 { q } else { p }
}

#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn plane(n: Vec3, d: f64, w: f64) -> Quadric {
        let (a, b, c) = (n.x as f64, n.y as f64, n.z as f64);
        Quadric([a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d].map(|v| v * w))
    }
    fn add(&mut self, o: &Quadric) {
        for i in 0..10 {
            self.0[i] += o.0[i];
        }
    }
    fn error(&self, p: Vec3) -> f64 {
        let (x, y, z) = (p.x as f64, p.y as f64, p.z as f64);
        let q = &self.0;
        q[0] * x * x + 2.0 * q[1] * x * y + 2.0 * q[2] * x * z + 2.0 * q[3] * x
            + q[4] * y * y + 2.0 * q[5] * y * z + 2.0 * q[6] * y
            + q[7] * z * z + 2.0 * q[8] * z + q[9]
    }
    fn best(&self) -> Option<Vec3> {
        let q = &self.0;
        let (a, b, c, d, e, f) = (q[0], q[1], q[2], q[4], q[5], q[7]);
        let det = a * (d * f - e * e) - b * (b * f - e * c) + c * (b * e - d * c);
        let scale = (a + d + f).powi(3);
        if det.abs() < scale * 1e-5 {
            return None;
        }
        let (x, y, z) = (-q[3], -q[6], -q[8]);
        let i = 1.0 / det;
        Some(vec3(
            ((x * (d * f - e * e) - b * (y * f - e * z) + c * (y * e - d * z)) * i) as f32,
            ((a * (y * f - e * z) - x * (b * f - e * c) + c * (b * z - y * c)) * i) as f32,
            ((a * (d * z - y * e) - b * (b * z - y * c) + x * (b * e - d * c)) * i) as f32,
        ))
    }
}

struct Candidate {
    cost: f64,
    a: u32,
    b: u32,
    stamp: (u32, u32),
    target: Vec3,
}
impl PartialEq for Candidate {
    fn eq(&self, o: &Self) -> bool {
        self.cost == o.cost
    }
}
impl Eq for Candidate {}
impl PartialOrd for Candidate {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Candidate {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost.total_cmp(&self.cost)
    }
}

pub fn simplify(m: &dyn Model, raw: &Raw, targets: &[usize]) -> Vec<Raw> {
    simplify_within(m, raw, targets, f32::MAX)
}

pub fn outside(raw: Raw) -> Raw {
    let mut root: Vec<u32> = (0..raw.positions.len() as u32).collect();
    fn top(root: &mut [u32], mut v: u32) -> u32 {
        while root[v as usize] != v {
            root[v as usize] = root[root[v as usize] as usize];
            v = root[v as usize];
        }
        v
    }
    for t in &raw.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2])] {
            let (a, b) = (top(&mut root, a), top(&mut root, b));
            root[a as usize] = b;
        }
    }
    let mut room = vec![0f32; root.len()];
    for t in &raw.triangles {
        let [a, b, c] = t.map(|v| raw.positions[v as usize]);
        room[top(&mut root, t[0]) as usize] += a.dot(b.cross(c));
    }
    let triangles = raw.triangles.iter().copied().filter(|t| room[top(&mut root, t[0]) as usize] > 0.0).collect();
    Raw { positions: raw.positions, triangles }
}

pub fn simplify_within(m: &dyn Model, raw: &Raw, targets: &[usize], limit: f32) -> Vec<Raw> {
    let mut pos = raw.positions.clone();
    let mut tris = raw.triangles.clone();
    let n = pos.len();
    let parts: Vec<u32> = pos.iter().map(|p| m.paint(*p).0).collect();
    let mut q = vec![Quadric::default(); n];
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut alive = vec![true; tris.len()];
    let mut stamp = vec![0u32; n];
    for (i, t) in tris.iter().enumerate() {
        let [a, b, c] = t.map(|v| pos[v as usize]);
        let cross = (b - a).cross(c - a);
        let normal = cross.normalize();
        let plane = Quadric::plane(normal, -normal.dot(a) as f64, cross.length() as f64);
        for v in t {
            q[*v as usize].add(&plane);
            around[*v as usize].push(i as u32);
        }
    }
    let make = |a: u32, b: u32, pos: &[Vec3], q: &[Quadric], stamp: &[u32]| {
        let (pa, pb) = (pos[a as usize], pos[b as usize]);
        let mut sum = q[a as usize];
        sum.add(&q[b as usize]);
        let length = (pa - pb).length();
        let mut target = (pa + pb) * 0.5;
        let mut cost = sum.error(target);
        for option in [Some(pa), Some(pb), sum.best()].into_iter().flatten() {
            let e = sum.error(option);
            if e < cost && (option - target).length() < length * 2.0 {
                (target, cost) = (option, e);
            }
        }
        let mut cost = cost.max(0.0) + (length as f64).powi(4) * 1e-4;
        if parts[a as usize] != parts[b as usize] {
            cost = cost * 50.0 + 1e-7;
        }
        Candidate { cost, a, b, stamp: (stamp[a as usize], stamp[b as usize]), target }
    };
    let mut heap = BinaryHeap::new();
    for t in &tris {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if a < b {
                heap.push(make(a, b, &pos, &q, &stamp));
            }
        }
    }
    let mut count = tris.len();
    let mut last = count * 2;
    let mut out = Vec::new();
    let mut ring = Vec::new();
    for &target in targets {
        while count > target {
            let Some(c) = heap.pop() else {
                if count as f32 > last as f32 * 0.98 {
                    break;
                }
                last = count;
                for t in tris.iter().zip(&alive).filter(|t| *t.1).map(|t| t.0) {
                    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                        if a < b {
                            heap.push(make(a, b, &pos, &q, &stamp));
                        }
                    }
                }
                continue;
            };
            let (a, b) = (c.a as usize, c.b as usize);
            if c.stamp != (stamp[a], stamp[b]) {
                continue;
            }
            let neighbours = |v: usize, ring: &mut Vec<u32>| {
                ring.clear();
                for &t in &around[v] {
                    if alive[t as usize] {
                        ring.extend(tris[t as usize].iter().filter(|&&w| w as usize != v));
                    }
                }
                ring.sort_unstable();
                ring.dedup();
            };
            let mut other = Vec::new();
            neighbours(a, &mut ring);
            neighbours(b, &mut other);
            if ring.iter().filter(|v| other.binary_search(v).is_ok()).count() != 2 {
                continue;
            }
            let middle = (pos[a] + pos[b]) * 0.5;
            let length = (pos[a] - pos[b]).length();
            let stray = (c.target - middle).length() > length * 0.6 && m.distance(c.target).abs() > length * 0.15;
            let target = if stray { middle } else { c.target };
            let flips = [(a, b), (b, a)].iter().any(|&(v, w)| {
                around[v].iter().any(|&t| {
                    let tri = tris[t as usize];
                    if !alive[t as usize] || tri.contains(&(w as u32)) {
                        return false;
                    }
                    let old = tri.map(|i| pos[i as usize]);
                    let new = tri.map(|i| if i as usize == v { target } else { pos[i as usize] });
                    let no = (old[1] - old[0]).cross(old[2] - old[0]);
                    let nn = (new[1] - new[0]).cross(new[2] - new[0]);
                    no.normalize().dot(nn.normalize()) < 0.25
                })
            });
            if flips {
                continue;
            }
            let strays = limit < f32::MAX && [(a, b), (b, a)].iter().any(|&(v, w)| {
                around[v].iter().filter(|&&t| alive[t as usize] && !tris[t as usize].contains(&(w as u32))).any(|&t| {
                    let p = tris[t as usize].map(|i| if i as usize == v { target } else { pos[i as usize] });
                    let spots = [target, (p[0] + p[1]) * 0.5, (p[1] + p[2]) * 0.5, (p[2] + p[0]) * 0.5, (p[0] + p[1] + p[2]) * (1.0 / 3.0)];
                    spots.iter().any(|s| m.distance(*s).abs() > limit)
                })
            });
            if strays {
                continue;
            }
            pos[a] = target;
            let qb = q[b];
            q[a].add(&qb);
            let moved = std::mem::take(&mut around[b]);
            for t in moved {
                let i = t as usize;
                if !alive[i] {
                    continue;
                }
                if tris[i].contains(&(a as u32)) {
                    alive[i] = false;
                    count -= 1;
                } else {
                    for v in &mut tris[i] {
                        if *v as usize == b {
                            *v = a as u32;
                        }
                    }
                    around[a].push(t);
                }
            }
            around[a].retain(|t| alive[*t as usize]);
            let mut faces: Vec<([u32; 3], u32)> = around[a].iter().map(|&t| {
                let mut corners = tris[t as usize];
                corners.sort_unstable();
                (corners, t)
            }).collect();
            faces.sort_unstable();
            let mut k = 1;
            while k < faces.len() {
                if faces[k - 1].0 != faces[k].0 {
                    k += 1;
                    continue;
                }
                for f in [faces[k - 1], faces[k]] {
                    alive[f.1 as usize] = false;
                    count -= 1;
                    f.0.iter().for_each(|&v| around[v as usize].retain(|t| *t != f.1));
                }
                k += 2;
            }
            stamp[a] += 1;
            stamp[b] += 1;
            ring.clear();
            for &t in &around[a] {
                ring.extend(tris[t as usize].iter().filter(|&&w| w as usize != a));
            }
            ring.sort_unstable();
            ring.dedup();
            for &v in &ring {
                heap.push(make(a as u32, v, &pos, &q, &stamp));
            }
        }
        let mut map = vec![u32::MAX; n];
        let mut lod = Raw { positions: Vec::new(), triangles: Vec::new() };
        for (i, t) in tris.iter().enumerate() {
            if alive[i] {
                lod.triangles.push(t.map(|v| {
                    if map[v as usize] == u32::MAX {
                        map[v as usize] = lod.positions.len() as u32;
                        lod.positions.push(pos[v as usize]);
                    }
                    map[v as usize]
                }));
            }
        }
        out.push(lod);
    }
    out
}

pub fn occlusion(m: &dyn Model, p: Vec3, n: Vec3, reach: f32) -> f32 {
    let side = if n.y.abs() < 0.9 { Vec3::UP } else { vec3(1.0, 0.0, 0.0) };
    let t = side.cross(n).normalize();
    let b = n.cross(t);
    let mut open = 0.0;
    let mut total = 0.0;
    for i in 0..48 {
        let u = (i as f32 + 0.5) / 48.0;
        let phi = i as f32 * 2.399_963;
        let r = u.sqrt();
        let d = t * (r * phi.cos()) + b * (r * phi.sin()) + n * (1.0 - u).sqrt();
        let mut travel = reach * 0.03;
        let mut light: f32 = 1.0;
        while travel < reach {
            let gap = m.distance(p + n * (reach * 0.01) + d * travel);
            light = light.min(gap * 6.0 / travel + 0.15);
            if gap < reach * 0.002 {
                light = 0.0;
                break;
            }
            travel += gap.max(reach * 0.02);
        }
        open += light.clamp(0.0, 1.0);
        total += 1.0;
    }
    open / total
}

pub fn thickness(m: &dyn Model, p: Vec3, n: Vec3, reach: f32) -> f32 {
    let side = if n.y.abs() < 0.9 { Vec3::UP } else { vec3(1.0, 0.0, 0.0) };
    let t = side.cross(n).normalize();
    let b = n.cross(t);
    let mut sum = 0.0;
    for i in 0..64 {
        let r = ((i as f32 + 0.5) / 64.0).sqrt() * 0.8;
        let phi = i as f32 * 2.399_963;
        let d = t * (r * phi.cos()) + b * (r * phi.sin()) - n * (1.0 - r * r).sqrt();
        let mut travel = reach * 0.01;
        while travel < reach {
            let gap = -m.distance(p + d * travel);
            if gap < reach * 0.001 {
                break;
            }
            travel += gap.max(reach * 0.01);
        }
        sum += travel.min(reach);
    }
    sum / 64.0
}

pub fn loose(mesh: &Raw) -> Vec<Vec3> {
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *edges.entry((a.min(b), a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
        }
    }
    edges.iter().filter(|(_, n)| **n != 0).map(|((a, _), _)| mesh.positions[*a as usize]).collect()
}

pub fn frame_of(m: &dyn Model) -> (Vec3, f32) {
    let (lo, hi) = m.bounds();
    ((lo + hi) * 0.5, ((hi - lo) * 0.5).max_element())
}

pub fn finish(m: &dyn Model, lod: &Raw, detail: f32, reach: f32) -> (Vec<Vertex>, Vec<u16>) {
    finish_in(m, lod, detail, reach, frame_of(m), &|_| None)
}

pub fn finish_in(m: &dyn Model, lod: &Raw, detail: f32, reach: f32, (center, extent): (Vec3, f32), pull: &(dyn Fn(Vec3) -> Option<[u8; 2]> + Sync)) -> (Vec<Vertex>, Vec<u16>) {
    let threads = std::thread::available_parallelism().map_or(4, |v| v.get());
    let mut vertices = vec![Vertex::default(); lod.positions.len()];
    assert!(vertices.len() < 65536);
    let step = vertices.len().div_ceil(threads);
    std::thread::scope(|s| {
        for (out, input) in vertices.chunks_mut(step).zip(lod.positions.chunks(step)) {
            s.spawn(move || {
                for (v, &p) in out.iter_mut().zip(input) {
                    let n = gradient(m, p, detail);
                    let paint = m.paint(p).1;
                    let q = (p - center) * (32767.0 / extent);
                    let ao = occlusion(m, p, n, reach);
                    v.position = [q.x, q.y, q.z].map(|c| c.round().clamp(-32767.0, 32767.0) as i16);
                    v.thickness = (thickness(m, p, n, 2.0) * 32767.0) as u16;
                    v.normal = encode_normal(n);
                    v.color = [paint.color[0], paint.color[1], paint.color[2], (ao * 255.0) as u8];
                    v.surface = [(paint.rough * 255.0) as u8, (paint.metal * 255.0) as u8, (paint.team * 255.0) as u8, m.exact() as u8 * 255];
                    if let Some([bones, share]) = pull(p) {
                        v.surface = [(paint.rough * 255.0) as u8, bones, share, 255];
                    }
                }
            });
        }
    });
    let indices = lod.triangles.iter().flatten().map(|&i| i as u16).collect();
    (vertices, indices)
}

pub fn shade(m: &dyn Model, vertices: &mut [Vertex], (center, extent): (Vec3, f32), reach: f32) {
    let step = vertices.len().div_ceil(std::thread::available_parallelism().map_or(4, |v| v.get())).max(1);
    std::thread::scope(|s| {
        for part in vertices.chunks_mut(step) {
            s.spawn(move || {
                for v in part {
                    let [x, y, z] = v.position.map(|c| c as f32);
                    let light = occlusion(m, center + vec3(x, y, z) * (extent / 32767.0), kit::mesh::decode_normal(v.normal), reach);
                    v.color[3] = (light * 255.0) as u8;
                }
            });
        }
    });
}

const CREASE: f32 = 0.64;
const ALIKE: f32 = 0.99;
const SMALL: f32 = 0.2;

pub fn crisp((vertices, indices): (Vec<Vertex>, Vec<u16>)) -> (Vec<Vertex>, Vec<u16>) {
    let at = |i: u16| {
        let [x, y, z] = vertices[i as usize].position.map(|c| c as f32);
        vec3(x, y, z)
    };
    let faces: Vec<Vec3> = indices.chunks(3).map(|t| (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0]))).collect();
    let mut around: Vec<Vec<usize>> = vec![Vec::new(); vertices.len()];
    for (k, i) in indices.iter().enumerate() {
        around[*i as usize].push(k / 3);
    }
    let mut known: Vec<Vec<(Vec3, usize)>> = vec![Vec::new(); vertices.len()];
    let mut out: Vec<Vertex> = Vec::new();
    let turned: Vec<usize> = indices.iter().enumerate().map(|(k, &i)| {
        let own = faces[k / 3].normalize();
        let ring = || around[i as usize].iter().map(|&f| faces[f]).filter(|f| f.length() > 0.0);
        let whole = ring().fold(Vec3::ZERO, |sum, f| sum + f);
        let widest = ring().fold(0.0, |most: f32, f| most.max(f.length()));
        let shared = faces[k / 3].length() < widest * SMALL || whole.normalize().dot(own) > ALIKE;
        let sum = if shared { whole } else { ring().filter(|f| f.normalize().dot(own) > CREASE).fold(Vec3::ZERO, |sum, f| sum + f) };
        let known = &mut known[i as usize];
        if sum.length() == 0.0 && !known.is_empty() {
            return known[0].1;
        }
        let normal = sum.normalize();
        if let Some(k) = known.iter().find(|k| k.0.dot(normal) > ALIKE) {
            return k.1;
        }
        known.push((normal, out.len()));
        out.push(Vertex { normal: encode_normal(normal), ..vertices[i as usize] });
        out.len() - 1
    }).collect();
    assert!(out.len() < 65536);
    (out, turned.into_iter().map(|i| i as u16).collect())
}

const INSET: f32 = 0.4;
const RISE: f32 = 0.02;

pub fn relight(m: &dyn Model, shape: (Vec<Vertex>, Vec<u16>), (center, extent): (Vec3, f32), reach: f32) -> (Vec<Vertex>, Vec<u16>) {
    let (mut vertices, indices) = crisp(shape);
    let at = |v: &Vertex| {
        let [x, y, z] = v.position.map(|c| c as f32);
        center + vec3(x, y, z) * (extent / 32767.0)
    };
    let mut open: Vec<Vec<(Vec3, Vec3, f32)>> = vec![Vec::new(); vertices.len()];
    for t in indices.chunks(3) {
        let p = [0, 1, 2].map(|k| at(&vertices[t[k] as usize]));
        let cross = (p[1] - p[0]).cross(p[2] - p[0]);
        if cross.length() > 0.0 {
            let middle = (p[0] + p[1] + p[2]) * (1.0 / 3.0);
            (0..3).for_each(|k| open[t[k] as usize].push((p[k].lerp(middle, INSET), cross.normalize(), cross.length())));
        }
    }
    let threads = std::thread::available_parallelism().map_or(4, |v| v.get());
    let step = vertices.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (out, spots) in vertices.chunks_mut(step).zip(open.chunks(step)) {
            s.spawn(move || {
                for (v, spots) in out.iter_mut().zip(spots) {
                    let (mut light, mut total) = (0.0, 0.0);
                    for &(mut p, n, area) in spots {
                        for _ in 0..6 {
                            p += n * (RISE * reach - m.distance(p)).max(0.0);
                        }
                        light += occlusion(m, p, n, reach) * area;
                        total += area;
                    }
                    if total > 0.0 {
                        v.color[3] = (light / total * 255.0) as u8;
                    }
                }
            });
        }
    });
    (vertices, indices)
}

pub fn bevel_box(half: Vec3, bevel: f32, color: [u8; 3], rough: f32) -> (Vec<Vertex>, Vec<u16>) {
    let extent = half.max_element();
    let axis = |i: usize, s: f32| match i {
        0 => vec3(s, 0.0, 0.0),
        1 => vec3(0.0, s, 0.0),
        _ => vec3(0.0, 0.0, s),
    };
    let mut vertices = Vec::new();
    let mut points = Vec::new();
    for face in 0..3 {
        for corner in 0..8usize {
            let sign = |i: usize| if corner >> i & 1 == 1 { 1.0 } else { -1.0 };
            let inner = half - vec3(bevel, bevel, bevel);
            let mut p = vec3(sign(0) * inner.x, sign(1) * inner.y, sign(2) * inner.z);
            p += axis(face, sign(face) * bevel);
            points.push(p);
            let q = p * (32767.0 / extent);
            vertices.push(Vertex {
                position: [q.x as i16, q.y as i16, q.z as i16],
                thickness: 65535,
                normal: encode_normal(axis(face, sign(face))),
                color: [color[0], color[1], color[2], 255],
                surface: [(rough * 255.0) as u8, 0, 255, 0],
            });
        }
    }
    let mut indices: Vec<u16> = Vec::new();
    let mut tri = |a: usize, b: usize, c: usize| {
        let n = (points[b] - points[a]).cross(points[c] - points[a]);
        let out = points[a] + points[b] + points[c];
        let t = if n.dot(out) > 0.0 { [a, b, c] } else { [a, c, b] };
        indices.extend(t.map(|v| v as u16));
    };
    for f in 0..3 {
        let (u, v) = (1 << ((f + 1) % 3), 1 << ((f + 2) % 3));
        for s in [0, 1 << f] {
            let b = f * 8 + s;
            tri(b, b + u, b + u + v);
            tri(b, b + u + v, b + v);
        }
        let g = (f + 1) % 3;
        let along = 1 << ((f + 2) % 3);
        for s in 0..4usize {
            let c = (s & 1) << f | (s >> 1) << g;
            tri(f * 8 + c, g * 8 + c, g * 8 + c + along);
            tri(f * 8 + c, g * 8 + c + along, f * 8 + c + along);
        }
    }
    for c in 0..8 {
        tri(c, 8 + c, 16 + c);
    }
    (vertices, indices)
}
