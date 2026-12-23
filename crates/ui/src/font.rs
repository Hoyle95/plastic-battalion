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
