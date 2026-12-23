use crate::css::Face;
use crate::picture::Store;

#[derive(Clone, Copy, Default)]
pub struct Glyph {
    pub advance: f32,
    pub left: f32,
    pub at: [u16; 2],
    pub wide: u16,
}

pub struct Font {
    pub size: [u32; 2],
    pub tall: u32,
    pub em: f32,
    pub reach: f32,
    pub top: f32,
    pub pixels: &'static [u8],
    ascii: [Glyph; 128],
    more: Vec<(char, Glyph)>,
}

impl Font {
    pub fn read(data: &'static [u8]) -> Font {
        let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        let real = |i: usize| f32::from_bits(word(i));
        let count = word(0) as usize;
        let mut font = Font {
            size: [word(1), word(2)],
            tall: word(3),
            em: real(4),
            reach: real(5),
            top: real(6),
            pixels: &data[28 + count * 20..],
            ascii: [Glyph::default(); 128],
            more: Vec::new(),
        };
        for i in 0..count {
            let k = 7 + i * 5;
            let half = |v: u32| [v as u16, (v >> 16) as u16];
            let glyph = Glyph { advance: real(k + 1), left: real(k + 2), at: half(word(k + 3)), wide: half(word(k + 4))[0] };
            match char::from_u32(word(k)) {
                Some(c) if (c as usize) < 128 => font.ascii[c as usize] = glyph,
                Some(c) => font.more.push((c, glyph)),
                None => {}
            }
        }
        for i in 0..128 {
            if font.ascii[i].advance == 0.0 {
                font.ascii[i] = if i == b'\t' as usize { font.ascii[b' ' as usize] } else { font.ascii[b'?' as usize] };
            }
        }
        font
    }

    pub fn glyph(&self, c: char) -> Glyph {
        if (c as usize) < 128 {
            return self.ascii[c as usize];
        }
        self.more.iter().find(|m| m.0 == c).map_or(self.ascii[b'?' as usize], |m| m.1)
    }

    pub fn width(&self, text: &str, size: f32, spacing: f32) -> f32 {
        text.chars().map(|c| self.glyph(c).advance * size + spacing).sum()
    }
}

#[derive(Default)]
pub struct Bitmap {
    pub(crate) cell: [f32; 2],
    even: bool,
    letters: Vec<(char, [f32; 2], f32)>,
}

impl Bitmap {
    pub(crate) fn new(face: &Face, store: &Store) -> Result<Bitmap, String> {
        let n = store.find(&face.source).ok_or(format!("there is no picture called \"{}\"", face.source))?;
        let (at, size) = store.place(n);
        let usual = [(size[0] / 16.0).floor(), (size[1] / 6.0).floor()];
        let cell = if face.cell[0] > 0.0 { face.cell } else { usual };
        if cell[0] < 1.0 || cell[1] < 1.0 || cell[0] > size[0] || cell[1] > size[1] {
            return Err(format!("the letters of \"{}\" don't fit in its picture. Check sprite-cell", face.name));
        }
        let across = (size[0] / cell[0]) as usize;
        let down = (size[1] / cell[1]) as usize;
        let [w, h] = cell.map(|v| v as usize);
        let usual: String = (' '..='~').collect();
        let from = if face.letters.is_empty() { &usual } else { &face.letters };
        let mut letters = Vec::new();
        for (i, c) in from.chars().enumerate() {
            let (x, y) = (i % across * w, i / across * h);
            if i / across >= down {
                if face.letters.is_empty() {
                    break;
                }
                return Err(format!("\"{}\" has more letters than its picture has room for", face.name));
            }
            let full = |u: usize| (0..h).any(|v| store.solid(n, x + u, y + v));
            let first = (0..w).find(|u| full(*u));
            let last = (0..w).rfind(|u| full(*u));
            let (skip, wide) = match (first, last) {
                (Some(a), Some(b)) if !face.even => (a, b + 1 - a),
                (Some(_), _) => (0, w),
                _ => (0, 0),
            };
            letters.push((c, [at[0] + (x + skip) as f32, at[1] + y as f32], wide as f32));
        }
        letters.sort_by_key(|l| l.0);
        letters.dedup_by_key(|l| l.0);
        Ok(Bitmap { cell, even: face.even, letters })
    }

    fn find(&self, c: char) -> Option<&(char, [f32; 2], f32)> {
        self.letters.binary_search_by_key(&c, |l| l.0).ok().map(|n| &self.letters[n])
    }

    pub(crate) fn letter(&self, c: char) -> (Option<([f32; 2], f32)>, f32) {
        let space = if self.even { self.cell[0] } else { (self.cell[0] * 0.4).round().max(1.0) };
        if c == ' ' {
            return (None, self.find(c).filter(|l| l.2 > 0.0).map_or(space, |l| l.2 + 1.0));
        }
        let other = || c.to_uppercase().next().and_then(|c| self.find(c)).or_else(|| c.to_lowercase().next().and_then(|c| self.find(c)));
        match self.find(c).filter(|l| l.2 > 0.0).or_else(other).or_else(|| self.find('?')) {
            Some(l) if l.2 > 0.0 => (Some((l.1, l.2)), if self.even { self.cell[0] } else { l.2 + 1.0 }),
            _ => (None, space),
        }
    }
}
