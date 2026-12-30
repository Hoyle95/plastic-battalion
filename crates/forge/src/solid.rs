use crate::base::CAPS;
use crate::mesher::{Model, Paint};
use crate::rig::Bone;
use crate::sdf::smin;
use kit::math::{Vec3, vec3};
use std::collections::HashMap;

const BLEND: f32 = 0.012;
const LEAF: usize = 4;
const NEARLY: f32 = 1.0002;

fn coat(color: usize) -> Paint {
    let (color, rough, metal, team) = match color {
        5 => ([255, 255, 255], 0.1, 0.0, 1.0),
        6 => ([26, 25, 28], 0.2, 0.0, 0.0),
        7 => ([176, 178, 182], 0.28, 1.0, 0.0),
        8 => (CAPS[2], 0.17, 0.0, 0.0),
        9 => (CAPS[3], 0.17, 0.0, 0.0),
        _ => (CAPS[color], 0.3, 0.0, 0.0),
    };
    Paint { color, rough, metal, team }
}

struct Face {
    corners: [Vec3; 3],
    normals: [Vec3; 7],
    pulls: [Pull; 3],
}

struct Node {
    low: Vec3,
    high: Vec3,
    first: u32,
    count: u32,
}

struct Shell {
    color: Option<usize>,
    faces: Vec<Face>,
    nodes: Vec<Node>,
}

pub struct Solid {
    shells: Vec<Shell>,
    low: Vec3,
    high: Vec3,
}

fn least(a: Vec3, b: Vec3) -> Vec3 {
    vec3(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}

fn most(a: Vec3, b: Vec3) -> Vec3 {
    vec3(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}

fn gap(p: Vec3, low: Vec3, high: Vec3) -> f32 {
    let d = most(most(low - p, p - high), Vec3::ZERO);
    d.dot(d)
}

fn closest(p: Vec3, [a, b, c]: [Vec3; 3]) -> (Vec3, usize) {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, 4);
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (b, 5);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return (a + ab * (d1 / (d1 - d3)), 1);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return (c, 6);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return (a + ac * (d2 / (d2 - d6)), 3);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return (b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6))), 2);
    }
    let sum = 1.0 / (va + vb + vc);
    (a + ab * (vb * sum) + ac * (vc * sum), 0)
}

impl Shell {
    fn new(name: &str, points: &[Vec3], pulls: &[Pull], triangles: &[[u32; 3]]) -> Shell {
        let mut edges: HashMap<(u32, u32), (Vec3, u32)> = HashMap::new();
        let mut corners: HashMap<u32, Vec3> = HashMap::new();
        let key = |a: u32, b: u32| (a.min(b), a.max(b));
        let mut flat = Vec::with_capacity(triangles.len());
        for t in triangles {
            let p = t.map(|i| points[i as usize]);
            let cross = (p[1] - p[0]).cross(p[2] - p[0]);
            let normal = if cross.length() > 1e-14 { cross.normalize() } else { Vec3::ZERO };
            flat.push(normal);
            for i in 0..3 {
                let edge = edges.entry(key(t[i], t[(i + 1) % 3])).or_insert((Vec3::ZERO, 0));
                edge.0 += normal;
                edge.1 += 1;
                let (u, v) = (p[(i + 1) % 3] - p[i], p[(i + 2) % 3] - p[i]);
                let size = u.length() * v.length();
                let angle = if size > 1e-14 { (u.dot(v) / size).clamp(-1.0, 1.0).acos() } else { 0.0 };
                *corners.entry(t[i]).or_insert(Vec3::ZERO) += normal * angle;
            }
        }
        let open = edges.values().filter(|e| e.1 != 2).count();
        assert!(open == 0, "{name} is not closed: {open} loose edges");
        let mut faces: Vec<Face> = triangles
            .iter()
            .zip(&flat)
            .map(|(t, n)| Face {
                corners: t.map(|i| points[i as usize]),
                normals: [*n, edges[&key(t[0], t[1])].0, edges[&key(t[1], t[2])].0, edges[&key(t[2], t[0])].0, corners[&t[0]], corners[&t[1]], corners[&t[2]]],
                pulls: t.map(|i| pulls[i as usize]),
            })
            .collect();
        let mut nodes = Vec::new();
        Self::split(&mut faces, 0, &mut nodes);
        Shell { color: name.strip_prefix("color").and_then(|n| n.parse().ok()), faces, nodes }
    }

    fn split(faces: &mut [Face], first: usize, nodes: &mut Vec<Node>) {
        let far = f32::MAX;
        let (mut low, mut high) = (vec3(far, far, far), vec3(-far, -far, -far));
        for p in faces.iter().flat_map(|f| f.corners) {
            (low, high) = (least(low, p), most(high, p));
        }
        let at = nodes.len();
        nodes.push(Node { low, high, first: first as u32, count: faces.len() as u32 });
        if faces.len() <= LEAF {
            return;
        }
        let size = high - low;
        let along = |f: &Face| {
            let c = f.corners[0] + f.corners[1] + f.corners[2];
            if size.x >= size.y && size.x >= size.z { c.x } else if size.y >= size.z { c.y } else { c.z }
        };
        let half = faces.len() / 2;
        faces.select_nth_unstable_by(half, |a, b| along(a).total_cmp(&along(b)));
        let (left, right) = faces.split_at_mut(half);
        Self::split(left, first, nodes);
        nodes[at].first = nodes.len() as u32;
        nodes[at].count = 0;
        Self::split(right, first + half, nodes);
    }

    fn nearest(&self, p: Vec3, best: &mut (f32, [(u8, f32); 9])) {
        let mut stack = vec![0usize];
        while let Some(at) = stack.pop() {
            let node = &self.nodes[at];
            if gap(p, node.low, node.high) > best.0 {
                continue;
            }
            if node.count == 0 {
                let pair = [at + 1, node.first as usize];
                let near = |n: usize| gap(p, self.nodes[n].low, self.nodes[n].high);
                stack.extend(if near(pair[0]) < near(pair[1]) { [pair[1], pair[0]] } else { pair });
                continue;
            }
            for f in &self.faces[node.first as usize..(node.first + node.count) as usize] {
                let q = closest(p, f.corners).0;
                let d = (p - q).dot(p - q);
                if d < best.0 {
                    let area = |a: Vec3, b: Vec3| (a - q).cross(b - q).length();
                    let [a, b, c] = f.corners;
                    let parts = [area(b, c), area(c, a), area(a, b)];
                    let sum = (parts[0] + parts[1] + parts[2]).max(1e-12);
                    *best = (d, std::array::from_fn(|i| (f.pulls[i / 3][i % 3].0, f.pulls[i / 3][i % 3].1 * parts[i / 3] / sum)));
                }
            }
        }
    }

    fn distance(&self, p: Vec3) -> f32 {
        let mut best = f32::MAX;
        let (mut side, mut sure) = (1.0, -1.0);
        let mut stack = [0u32; 64];
        let mut depth = 1;
        while depth > 0 {
            depth -= 1;
            let at = stack[depth] as usize;
            let node = &self.nodes[at];
            if gap(p, node.low, node.high) > best * NEARLY {
                continue;
            }
            if node.count > 0 {
                for f in &self.faces[node.first as usize..(node.first + node.count) as usize] {
                    let (q, part) = closest(p, f.corners);
                    let out = p - q;
                    let d = out.dot(out);
                    if d > best * NEARLY {
                        continue;
                    }
                    let n = f.normals[part];
                    let lean = out.dot(n) / (d * n.dot(n)).sqrt().max(1e-12);
                    if d * NEARLY < best || lean.abs() > sure {
                        (side, sure) = (if lean < 0.0 { -1.0 } else { 1.0 }, lean.abs());
                    }
                    best = best.min(d);
                }
                continue;
            }
            let pair = [at as u32 + 1, node.first];
            let [a, b] = pair.map(|n| gap(p, self.nodes[n as usize].low, self.nodes[n as usize].high));
            let order = if a < b { [pair[1], pair[0]] } else { pair };
            stack[depth..depth + 2].copy_from_slice(&order);
            depth += 2;
        }
        best.sqrt() * side
    }
}

type Pull = [(u8, f32); 3];

pub struct Part {
    group: String,
    points: Vec<Vec3>,
    pulls: Vec<Pull>,
    triangles: Vec<[u32; 3]>,
}

pub struct Hand {
    pub wrist: Vec3,
    pub finger: Vec3,
    pub palm: Vec3,
}

pub struct Figure {
    pub parts: Vec<Part>,
    pub left: Hand,
    pub right: Hand,
}

fn number(word: Option<&str>) -> f32 {
    word.and_then(|w| w.parse().ok()).expect("bad number")
}

impl Figure {
    pub fn load(path: &str) -> Figure {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut parts: Vec<Part> = Vec::new();
        let mut hands = Vec::new();
        let (mut first, mut count) = (0, 0);
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let point = |words: &mut std::str::SplitWhitespace| vec3(number(words.next()), number(words.next()), number(words.next()));
            match words.next() {
                Some("h") => {
                    words.next();
                    hands.push(Hand { wrist: point(&mut words), finger: point(&mut words), palm: point(&mut words) });
                }
                Some("o") => {
                    let name = words.next().unwrap_or("body");
                    let group = name.split('/').next().unwrap().to_string();
                    first = count;
                    parts.push(Part { group, points: Vec::new(), pulls: Vec::new(), triangles: Vec::new() });
                }
                Some("v") => {
                    parts.last_mut().unwrap().points.push(point(&mut words));
                    count += 1;
                }
                Some("w") => {
                    let mut pull = [(0, 0.0); 3];
                    for p in &mut pull {
                        let Some(bone) = words.next() else { break };
                        *p = (bone.parse().unwrap(), number(words.next()));
                    }
                    parts.last_mut().unwrap().pulls.push(pull);
                }
                Some("f") => {
                    let mut corner = || words.next().and_then(|w| w.parse::<u32>().ok()).expect("bad face") - 1 - first;
                    let triangle = [corner(), corner(), corner()];
                    parts.last_mut().unwrap().triangles.push(triangle);
                }
                _ => {}
            }
        }
        let right = hands.pop().expect("no hands");
        let left = hands.pop().expect("one hand");
        Figure { parts, left, right }
    }

    pub fn solid(&self, wanted: Option<&str>, bones: Option<&[Bone]>) -> Solid {
        let chosen: Vec<&Part> = self.parts.iter().filter(|p| wanted.is_none_or(|w| p.group == w)).collect();
        let shells: Vec<Shell> = std::thread::scope(|s| {
            let jobs: Vec<_> = chosen
                .iter()
                .map(|part| {
                    s.spawn(move || {
                        let points: Vec<Vec3> = match bones {
                            None => part.points.clone(),
                            Some(bones) => part
                                .points
                                .iter()
                                .zip(&part.pulls)
                                .map(|(p, pull)| pull.iter().fold(Vec3::ZERO, |sum, (bone, w)| if *w > 0.0 { sum + bones[*bone as usize].apply(*p) * *w } else { sum }))
                                .collect(),
                        };
                        Shell::new(&part.group, &points, &part.pulls, &part.triangles)
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        assert!(shells.len() <= 256, "too many parts in one model");
        let margin = vec3(0.06, 0.06, 0.06);
        let low = shells.iter().map(|s| s.nodes[0].low).reduce(least).expect("an empty model") - margin;
        let high = shells.iter().map(|s| s.nodes[0].high).reduce(most).expect("an empty model") + margin;
        Solid { shells, low, high }
    }
}

impl Figure {
    pub fn groups(&self) -> Vec<String> {
        let mut out: Vec<String> = self.parts.iter().map(|p| p.group.clone()).collect();
        out.sort();
        out.dedup();
        out
    }
}

impl Solid {
    pub fn tag(&self, p: Vec3) -> u8 {
        let mut best = (f32::MAX, [(0u8, 0.0f32); 9]);
        self.shells.iter().for_each(|s| s.nearest(p, &mut best));
        best.1.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0
    }

    pub fn pull(&self, p: Vec3) -> [u8; 2] {
        let mut best = (f32::MAX, [(0u8, 0.0f32); 9]);
        for s in &self.shells {
            if gap(p, s.nodes[0].low, s.nodes[0].high) < best.0 {
                s.nearest(p, &mut best);
            }
        }
        let mut sums = [0.0f32; 16];
        for (bone, w) in best.1 {
            sums[bone as usize] += w;
        }
        let top = |skip: usize| (0..16).filter(|i| *i != skip).max_by(|a, b| sums[*a].total_cmp(&sums[*b])).unwrap();
        let a = top(16);
        let b = top(a);
        let share = sums[a] / (sums[a] + sums[b]).max(1e-6);
        [(a | b << 4) as u8, (share * 255.0).round() as u8]
    }
}

impl Model for Solid {
    fn distance(&self, p: Vec3) -> f32 {
        let mut near = f32::MAX;
        let mut first = 0;
        let mut gaps = [0.0f32; 256];
        for (i, s) in self.shells.iter().enumerate() {
            gaps[i] = gap(p, s.nodes[0].low, s.nodes[0].high).sqrt();
            if gaps[i] < near {
                (near, first) = (gaps[i], i);
            }
        }
        let mut d = self.shells[first].distance(p);
        for (i, s) in self.shells.iter().enumerate() {
            if i != first && gaps[i] < d + BLEND {
                d = smin(d, s.distance(p), BLEND);
            }
        }
        d
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        if self.shells.iter().any(|s| s.color.is_some()) {
            let mut best = (f32::MAX, None);
            for s in &self.shells {
                if gap(p, s.nodes[0].low, s.nodes[0].high).sqrt() < best.0 {
                    let d = s.distance(p);
                    if d < best.0 {
                        best = (d, s.color);
                    }
                }
            }
            if let Some(color) = best.1 {
                return (color as u32 + 1, coat(color));
            }
        }
        (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (self.low, self.high)
    }

    fn exact(&self) -> bool {
        true
    }
}
