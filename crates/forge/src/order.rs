use kit::math::Vec3;
use kit::mesh::{VERTEX_SIZE, Vertex};
use std::collections::HashMap;

const CACHE: usize = 32;

fn score(place: Option<usize>, left: usize) -> f32 {
    if left == 0 {
        return -1.0;
    }
    let near = match place {
        None => 0.0,
        Some(n) if n < 3 => 0.75,
        Some(n) => (1.0 - (n - 3) as f32 / (CACHE - 3) as f32).powf(1.5),
    };
    near + 2.0 / (left as f32).sqrt()
}

fn chain(indices: &[u16], count: usize) -> Vec<u16> {
    let corners = |t: usize| [indices[t * 3], indices[t * 3 + 1], indices[t * 3 + 2]].map(usize::from);
    let total = indices.len() / 3;
    let mut users = vec![Vec::new(); count];
    (0..total).for_each(|t| corners(t).iter().for_each(|&v| users[v].push(t)));
    let mut worth: Vec<f32> = users.iter().map(|u| score(None, u.len())).collect();
    let (mut done, mut cache, mut out, mut next) = (vec![false; total], Vec::<usize>::new(), Vec::with_capacity(indices.len()), 0);
    for _ in 0..total {
        let value = |t: usize| corners(t).iter().map(|&v| worth[v]).sum::<f32>();
        let near = cache.iter().flat_map(|&v| &users[v]).copied().max_by(|&a, &b| value(a).total_cmp(&value(b)).then(b.cmp(&a)));
        let t = near.unwrap_or_else(|| {
            while done[next] {
                next += 1;
            }
            next
        });
        done[t] = true;
        out.extend(&indices[t * 3..t * 3 + 3]);
        for v in corners(t) {
            users[v].retain(|&u| u != t);
            cache.retain(|&c| c != v);
            cache.insert(0, v);
        }
        for (n, &v) in cache.iter().enumerate() {
            worth[v] = score(Some(n).filter(|n| *n < CACHE), users[v].len());
        }
        cache.truncate(CACHE);
    }
    out
}

pub fn order((vertices, indices): &(Vec<Vertex>, Vec<u16>)) -> (Vec<Vertex>, Vec<u16>) {
    let mut first = HashMap::new();
    let same: Vec<u16> = vertices.iter().enumerate().map(|(n, v)| *first.entry((v.position, v.thickness, v.normal, v.color, v.surface)).or_insert(n as u16)).collect();
    let merged: Vec<u16> = indices.iter().map(|i| same[*i as usize]).collect();
    let (mut place, mut out) = (HashMap::new(), Vec::new());
    let indices = chain(&merged, vertices.len()).into_iter().map(|i| {
        *place.entry(i).or_insert_with(|| {
            out.push(vertices[i as usize]);
            out.len() as u16 - 1
        })
    });
    let indices = indices.collect();
    (out, indices)
}

pub fn write(center: Vec3, extent: f32, lods: &[(Vec<Vertex>, Vec<u16>)]) -> Vec<u8> {
    assert!(lods.iter().all(|l| l.0.len() <= 65536), "too many points for one mesh");
    kit::mesh::write(center, extent, &lods.iter().map(order).collect::<Vec<_>>())
}

fn unpack(b: &[u8]) -> Vertex {
    let short = |n: usize| i16::from_le_bytes([b[n], b[n + 1]]);
    Vertex { position: [short(0), short(2), short(4)], thickness: short(6) as u16, normal: [short(8), short(10)], color: [b[12], b[13], b[14], b[15]], surface: [b[16], b[17], b[18], b[19]] }
}

type Shape = (Vec<Vertex>, Vec<u16>);

pub fn redo(path: &str, change: impl FnOnce(&mut Vec<Shape>)) {
    let data = std::fs::read(path).unwrap_or_else(|e| crate::stop(&format!("Can't read {path}: {e}")));
    let old = kit::mesh::read(&data);
    let mut lods = old.lods.iter().map(|l| (l.vertices.chunks(VERTEX_SIZE).map(unpack).collect(), l.indices.chunks(2).map(|i| u16::from_le_bytes([i[0], i[1]])).collect())).collect();
    change(&mut lods);
    crate::write(path.as_ref(), &write(old.center, old.extent, &lods));
}

pub fn swap(path: &str, level: usize, new: Shape) {
    redo(path, |lods| lods[level] = new);
}

pub fn again(folder: &str) {
    let found = std::fs::read_dir(folder).unwrap_or_else(|e| crate::stop(&format!("Can't read {folder}: {e}")));
    for path in found.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "mesh")) {
        redo(&path.to_string_lossy(), |_| {});
    }
    println!("ordered");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shaded(indices: &[u16]) -> usize {
        let mut cache = std::collections::VecDeque::new();
        indices.iter().filter(|i| {
            let fresh = !cache.contains(*i);
            if fresh {
                cache.push_front(**i);
                cache.truncate(CACHE);
            }
            fresh
        }).count()
    }

    #[test]
    fn the_shape_stays_the_same() {
        let wide = 40u16;
        let vertices: Vec<Vertex> = (0..wide * wide).map(|n| Vertex { position: [(n % wide) as i16, (n / wide) as i16, 0], ..Vertex::default() }).collect();
        let mut faces = Vec::new();
        for n in 0..(wide - 1) * (wide - 1) {
            let a = n / (wide - 1) * wide + n % (wide - 1);
            faces.extend([[a, a + 1, a + wide], [a + 1, a + wide + 1, a + wide]]);
        }
        let count = faces.len();
        let mixed: Vec<u16> = (0..count).flat_map(|n| faces[n * 1009 % count]).collect();
        let (new, indices) = order(&(vertices.clone(), mixed.clone()));
        let shape = |v: &[Vertex], i: &[u16]| {
            let mut all: Vec<_> = i.chunks(3).map(|t| {
                let p = [0, 1, 2].map(|c| v[t[c] as usize].position);
                let least = (0..3).min_by_key(|c| p[*c]).unwrap();
                [0, 1, 2].map(|c| p[(c + least) % 3])
            }).collect();
            all.sort();
            all
        };
        assert_eq!(shape(&vertices, &mixed), shape(&new, &indices));
        assert!(new.len() == vertices.len() && shaded(&indices) * 2 < shaded(&mixed), "{} {}", shaded(&indices), shaded(&mixed));
    }
}
