use crate::math::Vec3;

pub const MAGIC: u32 = 0x3148_5350;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Vertex {
    pub position: [i16; 3],
    pub thickness: u16,
    pub normal: [i16; 2],
    pub color: [u8; 4],
    pub surface: [u8; 4],
}

pub const VERTEX_SIZE: usize = 20;
const _: () = assert!(size_of::<Vertex>() == VERTEX_SIZE);

pub fn encode_normal(n: Vec3) -> [i16; 2] {
    let s = 1.0 / (n.x.abs() + n.y.abs() + n.z.abs()).max(1e-9);
    let (mut x, mut y) = (n.x * s, n.z * s);
    if n.y < 0.0 {
        let (ox, oy) = (x, y);
        x = (1.0 - oy.abs()) * if ox >= 0.0 { 1.0 } else { -1.0 };
        y = (1.0 - ox.abs()) * if oy >= 0.0 { 1.0 } else { -1.0 };
    }
    [(x * 32767.0).round() as i16, (y * 32767.0).round() as i16]
}

pub fn decode_normal(n: [i16; 2]) -> Vec3 {
    let [x, z] = n.map(|v| v as f32 / 32767.0);
    let y = 1.0 - x.abs() - z.abs();
    let t = (-y).max(0.0);
    Vec3 { x: x - t.copysign(x), y, z: z - t.copysign(z) }.normalize()
}

pub struct Lod<'a> {
    pub vertex_count: u32,
    pub index_count: u32,
    pub vertices: &'a [u8],
    pub indices: &'a [u8],
}

pub struct MeshFile<'a> {
    pub center: Vec3,
    pub extent: f32,
    pub lods: Vec<Lod<'a>>,
}

pub fn write(center: Vec3, extent: f32, lods: &[(Vec<Vertex>, Vec<u16>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(MAGIC.to_le_bytes());
    out.extend((lods.len() as u32).to_le_bytes());
    for v in [center.x, center.y, center.z, extent] {
        out.extend(v.to_le_bytes());
    }
    for (v, i) in lods {
        out.extend((v.len() as u32).to_le_bytes());
        out.extend((i.len() as u32).to_le_bytes());
    }
    for (vertices, indices) in lods {
        for v in vertices {
            for p in v.position {
                out.extend(p.to_le_bytes());
            }
            out.extend(v.thickness.to_le_bytes());
            for n in v.normal {
                out.extend(n.to_le_bytes());
            }
            out.extend(v.color);
            out.extend(v.surface);
        }
        for i in indices {
            out.extend(i.to_le_bytes());
        }
    }
    out
}

pub fn read(data: &[u8]) -> MeshFile<'_> {
    let u = |o: usize| u32::from_le_bytes(data[o..o + 4].try_into().unwrap());
    let f = |o: usize| f32::from_bits(u(o));
    assert_eq!(u(0), MAGIC, "not a mesh file");
    let count = u(4) as usize;
    let mut at = 24 + count * 8;
    let mut lods = Vec::with_capacity(count);
    for i in 0..count {
        let (vertex_count, index_count) = (u(24 + i * 8), u(28 + i * 8));
        let (vs, is) = (vertex_count as usize * VERTEX_SIZE, index_count as usize * 2);
        lods.push(Lod {
            vertex_count,
            index_count,
            vertices: &data[at..at + vs],
            indices: &data[at + vs..at + vs + is],
        });
        at += vs + is;
    }
    MeshFile { center: Vec3 { x: f(8), y: f(12), z: f(16) }, extent: f(20), lods }
}
