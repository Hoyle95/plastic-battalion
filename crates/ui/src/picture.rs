pub const WIDEST: usize = 2048;
pub const TALLEST: usize = 2048;
pub const HEAVIEST: u64 = 8 << 20;
pub const MOST: usize = 256;

pub struct Picture {
    pub size: [usize; 2],
    pub pixels: Vec<u8>,
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    held: u64,
    count: u32,
}

impl Bits<'_> {
    fn load(&mut self) {
        while self.count <= 48 {
            let Some(&b) = self.data.get(self.at) else { return };
            self.held |= (b as u64) << self.count;
            self.count += 8;
            self.at += 1;
        }
    }

    fn take(&mut self, n: u32) -> Option<usize> {
        self.load();
        if self.count < n {
            return None;
        }
        let v = self.held & ((1 << n) - 1);
        self.held >>= n;
        self.count -= n;
        Some(v as usize)
    }
}

const QUICK: u32 = 10;

struct Codes {
    quick: Vec<u16>,
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Codes {
    fn new(lengths: &[u8]) -> Option<Codes> {
        let mut counts = [0u16; 16];
        lengths.iter().for_each(|&l| counts[l as usize] += 1);
        counts[0] = 0;
        let mut left = 1i32;
        for c in &counts[1..] {
            left = left * 2 - *c as i32;
            if left < 0 {
                return None;
            }
        }
        let (mut starts, mut next) = ([0usize; 16], [0u32; 16]);
        for i in 1..16 {
            starts[i] = starts[i - 1] + counts[i - 1] as usize;
            next[i] = (next[i - 1] + counts[i - 1] as u32) << 1;
        }
        let mut symbols = vec![0u16; lengths.len()];
        let mut quick = vec![0u16; 1 << QUICK];
        for (s, &l) in lengths.iter().enumerate().filter(|(_, l)| **l > 0) {
            symbols[starts[l as usize]] = s as u16;
            starts[l as usize] += 1;
            let l = l as u32;
            let code = next[l as usize];
            next[l as usize] += 1;
            if l <= QUICK {
                let mut at = (code.reverse_bits() >> (32 - l)) as usize;
                while at < quick.len() {
                    quick[at] = (s as u16) << 4 | l as u16;
                    at += 1 << l;
                }
            }
        }
        Some(Codes { quick, counts, symbols })
    }

    fn next(&self, bits: &mut Bits) -> Option<usize> {
        bits.load();
        let found = self.quick[(bits.held & ((1 << QUICK) - 1)) as usize];
        if found > 0 {
            bits.take((found & 15) as u32)?;
            return Some((found >> 4) as usize);
        }
        let (mut code, mut first, mut index) = (0usize, 0usize, 0usize);
        for count in &self.counts[1..] {
            code |= bits.take(1)?;
            let count = *count as usize;
            if code < first + count {
                return self.symbols.get(index + code - first).map(|s| *s as usize);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

const LONG: [(u16, u8); 29] = [
    (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2),
    (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0),
];
const BACK: [(u16, u8); 30] = [
    (1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6), (193, 6),
    (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10), (4097, 11), (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13),
];
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

fn inflate(data: &[u8], want: usize) -> Option<Vec<u8>> {
    let mut bits = Bits { data: data.get(2..)?, at: 0, held: 0, count: 0 };
    let mut out: Vec<u8> = Vec::with_capacity(want);
    while out.len() < want {
        let last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => {
                bits.take(bits.count % 8)?;
                let size = bits.take(16)?;
                bits.take(16)?;
                for _ in 0..size.min(want - out.len()) {
                    out.push(bits.take(8)? as u8);
                }
            }
            kind @ (1 | 2) => {
                let mut lengths = [0u8; 320];
                let (long, back) = if kind == 1 {
                    lengths[..144].fill(8);
                    lengths[144..256].fill(9);
                    lengths[256..280].fill(7);
                    lengths[280..288].fill(8);
                    (Codes::new(&lengths[..288])?, Codes::new(&[5; 30])?)
                } else {
                    let (a, b, c) = (bits.take(5)? + 257, bits.take(5)? + 1, bits.take(4)? + 4);
                    let mut small = [0u8; 19];
                    for place in &ORDER[..c] {
                        small[*place] = bits.take(3)? as u8;
                    }
                    let small = Codes::new(&small)?;
                    let mut n = 0;
                    while n < a + b {
                        let (value, times) = match small.next(&mut bits)? {
                            16 => (*lengths.get(n.checked_sub(1)?)?, 3 + bits.take(2)?),
                            17 => (0, 3 + bits.take(3)?),
                            18 => (0, 11 + bits.take(7)?),
                            v => (v as u8, 1),
                        };
                        if n + times > a + b {
                            return None;
                        }
                        lengths[n..n + times].fill(value);
                        n += times;
                    }
                    (Codes::new(&lengths[..a])?, Codes::new(&lengths[a..a + b])?)
                };
                loop {
                    match long.next(&mut bits)? {
                        256 => break,
                        v if v < 256 => {
                            if out.len() == want {
                                return Some(out);
                            }
                            out.push(v as u8);
                        }
                        v => {
                            let (base, more) = *LONG.get(v - 257)?;
                            let size = base as usize + bits.take(more as u32)?;
                            let (base, more) = *BACK.get(back.next(&mut bits)?)?;
                            let from = out.len().checked_sub(base as usize + bits.take(more as u32)?)?;
                            for i in from..from + size.min(want - out.len()) {
                                out.push(out[i]);
                            }
                        }
                    }
                }
            }
            _ => return None,
        }
        if last {
            break;
        }
    }
    (out.len() == want).then_some(out)
}

fn unfilter(data: &mut [u8], line: usize, step: usize) -> Option<()> {
    for y in 0..data.len() / (line + 1) {
        let (above, rest) = data.split_at_mut(y * (line + 1));
        let row = &mut rest[..line + 1];
        let above = if y > 0 { &above[above.len() - line..] } else { &[][..] };
        let kind = row[0];
        let row = &mut row[1..];
        for x in 0..line {
            let left = if x >= step { row[x - step] } else { 0 };
            let up = above.get(x).copied().unwrap_or(0);
            let corner = if x >= step { above.get(x - step).copied().unwrap_or(0) } else { 0 };
            let guess = match kind {
                0 => break,
                1 => left,
                2 => up,
                3 => ((left as u16 + up as u16) / 2) as u8,
                4 => {
                    let p = left as i32 + up as i32 - corner as i32;
                    let [a, b, c] = [left, up, corner].map(|v| (p - v as i32).abs());
                    if a <= b && a <= c { left } else if b <= c { up } else { corner }
                }
                _ => return None,
            };
            row[x] = row[x].wrapping_add(guess);
        }
    }
    Some(())
}

pub fn read(file: &[u8]) -> Result<Picture, String> {
    let broken = || "this picture is damaged".to_string();
    if !file.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("only PNG pictures work, and this isn't one".into());
    }
    let mut at = 8;
    let mut head: Option<([usize; 2], u8, u8)> = None;
    let (mut palette, mut clear, mut packed): (&[u8], &[u8], Vec<u8>) = (&[], &[], Vec::new());
    while let Some(start) = file.get(at..at + 8) {
        let size = u32::from_be_bytes(start[..4].try_into().unwrap()) as usize;
        let body = at.checked_add(8).and_then(|a| file.get(a..a.checked_add(size)?)).ok_or_else(broken)?;
        match &start[4..] {
            b"IHDR" => {
                let number = |i: usize| body.get(i..i + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap()) as usize);
                let (Some(w), Some(h), Some(&[depth, color, _, _, laced])) = (number(0), number(4), body.get(8..13)) else { return Err(broken()) };
                if w == 0 || h == 0 {
                    return Err(broken());
                }
                if w > WIDEST || h > TALLEST {
                    return Err(format!("this picture is {w} by {h}. The most is {WIDEST} by {TALLEST}"));
                }
                if laced != 0 {
                    return Err("this picture is interlaced. Save it again without that".into());
                }
                head = Some(([w, h], depth, color));
            }
            b"PLTE" => palette = body,
            b"tRNS" => clear = body,
            b"IDAT" => packed.extend(body),
            b"IEND" => break,
            _ => {}
        }
        at += size + 12;
    }
    let ([w, h], depth, color) = head.ok_or_else(broken)?;
    let parts = match (color, depth) {
        (0, 1 | 2 | 4 | 8 | 16) | (3, 1 | 2 | 4 | 8) => 1,
        (2, 8 | 16) => 3,
        (4, 8 | 16) => 2,
        (6, 8 | 16) => 4,
        _ => return Err(broken()),
    };
    let bits = parts * depth as usize;
    let line = (w * bits).div_ceil(8);
    let mut data = inflate(&packed, (line + 1) * h).ok_or_else(broken)?;
    unfilter(&mut data, line, (bits / 8).max(1)).ok_or_else(broken)?;
    let mut pixels = Vec::with_capacity(w * h * 4);
    let hidden = |raw: &[usize]| clear.len() >= raw.len() * 2 && raw.iter().enumerate().all(|(i, v)| u16::from_be_bytes([clear[i * 2], clear[i * 2 + 1]]) as usize == *v);
    for row in data.chunks_exact(line + 1) {
        let row = &row[1..];
        for x in 0..w {
            let raw = |i: usize| match depth {
                16 => u16::from_be_bytes([row[(x * parts + i) * 2], row[(x * parts + i) * 2 + 1]]) as usize,
                8 => row[x * parts + i] as usize,
                d => (row[x * d as usize / 8] >> (8 - d as usize - x * d as usize % 8)) as usize & ((1 << d) - 1),
            };
            let byte = |v: usize| if depth == 16 { (v >> 8) as u8 } else { (v * 255 / ((1 << depth) - 1)) as u8 };
            let [r, g, b, a] = match color {
                0 => {
                    let v = byte(raw(0));
                    [v, v, v, if hidden(&[raw(0)]) { 0 } else { 255 }]
                }
                2 => [byte(raw(0)), byte(raw(1)), byte(raw(2)), if hidden(&[raw(0), raw(1), raw(2)]) { 0 } else { 255 }],
                3 => {
                    let n = raw(0);
                    let c = palette.get(n * 3..n * 3 + 3).ok_or_else(broken)?;
                    [c[0], c[1], c[2], clear.get(n).copied().unwrap_or(255)]
                }
                4 => {
                    let v = byte(raw(0));
                    [v, v, v, byte(raw(1))]
                }
                _ => [byte(raw(0)), byte(raw(1)), byte(raw(2)), byte(raw(3))],
            };
            let tint = |v: u8| ((v as u32 * a as u32 + 127) / 255) as u8;
            pixels.extend([tint(r), tint(g), tint(b), a]);
        }
    }
    Ok(Picture { size: [w, h], pixels })
}

struct Entry {
    name: String,
    at: [usize; 2],
    size: [usize; 2],
    solid: Vec<u64>,
}

pub struct Atlas {
    pub size: [u32; 2],
    pub pixels: Vec<u8>,
}

#[derive(Default)]
pub struct Store {
    entries: Vec<Entry>,
    loose: Vec<(usize, Vec<u8>)>,
}

impl Store {
    pub fn add(&mut self, name: &str, file: &[u8]) -> Result<(), String> {
        let old = self.find(name);
        let used: usize = self.loose.iter().filter(|l| Some(l.0) != old).map(|l| l.1.len() / 4).sum();
        let number = |i: usize| file.get(i..i + 4).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap()) as usize);
        if number(16) <= WIDEST && number(20) <= TALLEST && used + number(16) * number(20) > WIDEST * TALLEST {
            return Err(format!("there is no room left for this picture. Together they can fill {WIDEST} by {TALLEST}"));
        }
        let picture = read(file)?;
        let mut solid = vec![0u64; (picture.size[0] * picture.size[1]).div_ceil(64)];
        for (i, p) in picture.pixels.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 0) {
            solid[i / 64] |= ((p[3] > 0) as u64) << (i % 64);
        }
        let n = old.unwrap_or_else(|| {
            self.entries.push(Entry { name: name.to_string(), at: [0; 2], size: [0; 2], solid: Vec::new() });
            self.entries.len() - 1
        });
        self.loose.retain(|l| l.0 != n);
        (self.entries[n].size, self.entries[n].solid) = (picture.size, solid);
        self.loose.push((n, picture.pixels));
        Ok(())
    }

    pub fn pack(&mut self) -> (Atlas, Vec<String>) {
        self.loose.sort_by_key(|l| std::cmp::Reverse(self.entries[l.0].size[1]));
        let (mut x, mut y, mut tall, mut wide) = (0, 0, 0, 1);
        let mut lost = Vec::new();
        let mut kept = Vec::new();
        for (n, pixels) in self.loose.drain(..) {
            let [w, h] = self.entries[n].size;
            let (mut to, mut down, mut high) = (x, y, tall);
            if to + w > WIDEST {
                (to, down, high) = (0, y + tall, 0);
            }
            if down + h > TALLEST {
                lost.push(self.entries[n].name.clone());
                self.entries[n].size = [0; 2];
                continue;
            }
            self.entries[n].at = [to, down];
            (x, y, tall) = (to + w, down, high.max(h));
            wide = wide.max(x);
            kept.push((n, pixels));
        }
        let high = (y + tall).max(1);
        let mut out = vec![0u8; wide * high * 4];
        for (n, pixels) in kept {
            let (at, size) = (self.entries[n].at, self.entries[n].size);
            for (row, line) in pixels.chunks_exact(size[0] * 4).enumerate() {
                let to = ((at[1] + row) * wide + at[0]) * 4;
                out[to..to + line.len()].copy_from_slice(line);
            }
        }
        (Atlas { size: [wide as u32, high as u32], pixels: out }, lost)
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        let name = name.trim().trim_start_matches("./");
        self.entries.iter().position(|e| e.name.eq_ignore_ascii_case(name))
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn place(&self, n: usize) -> ([f32; 2], [f32; 2]) {
        self.entries.get(n).map_or(([0.0; 2], [0.0; 2]), |e| (e.at.map(|v| v as f32), e.size.map(|v| v as f32)))
    }

    pub(crate) fn solid(&self, n: usize, x: usize, y: usize) -> bool {
        let Some(e) = self.entries.get(n) else { return false };
        let i = y * e.size[0] + x;
        x < e.size[0] && y < e.size[1] && e.solid[i / 64] >> (i % 64) & 1 == 1
    }
}
