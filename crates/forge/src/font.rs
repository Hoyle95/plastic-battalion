const EM: f32 = 48.0;
const PAD: f32 = 0.2;
const TOP: f32 = 0.98;
const LOW: f32 = -0.42;
const WIDTH: usize = 1024;
const BEARING: f32 = 0.09;

const GLYPHS: &[(char, f32, &str)] = &[
    (' ', 10.0, ""),
    ('A', 58.0, "M 0 0 L 29 70 L 58 0 M 11 24 L 47 24"),
    ('B', 46.0, "M 0 0 L 0 70 L 24 70 E 24 53 17 17 90 -90 L 0 36 M 24 36 E 28 18 18 18 90 -90 L 0 0"),
    ('C', 47.0, "E 28 35 28 35 45 315"),
    ('D', 50.0, "M 0 0 L 0 70 L 20 70 E 20 35 30 35 90 -90 L 0 0"),
    ('E', 41.0, "M 41 70 L 0 70 L 0 0 L 41 0 M 0 36 L 36 36"),
    ('F', 39.0, "M 39 70 L 0 70 L 0 0 M 0 35 L 34 35"),
    ('G', 53.0, "E 28 35 28 35 46 270 L 53 0 L 53 33 L 34 33"),
    ('H', 50.0, "M 0 0 L 0 70 M 50 0 L 50 70 M 0 36 L 50 36"),
    ('I', 20.0, "M 10 0 L 10 70 M 0 70 L 20 70 M 0 0 L 20 0"),
    ('J', 34.0, "M 34 70 L 34 18 E 17 18 17 18 0 -160"),
    ('K', 49.0, "M 0 0 L 0 70 M 46 70 L 0 26 M 16 41 L 49 0"),
    ('L', 39.0, "M 0 70 L 0 0 L 39 0"),
    ('M', 60.0, "M 0 0 L 0 70 L 30 18 L 60 70 L 60 0"),
    ('N', 50.0, "M 0 0 L 0 70 L 50 0 L 50 70"),
    ('O', 57.0, "E 28.5 35 28.5 35 0 360"),
    ('P', 45.0, "M 0 0 L 0 70 L 26 70 E 26 51 19 19 90 -90 L 0 32"),
    ('Q', 57.0, "E 28.5 35 28.5 35 0 360 M 33 0 L 46 -13"),
    ('R', 47.0, "M 0 0 L 0 70 L 26 70 E 26 51 19 19 90 -90 L 0 32 M 25 32 L 47 0"),
    ('S', 46.0, "E 23 52.5 21 17.5 32 270 M 23 35 E 23 17.5 23 17.5 90 -148"),
    ('T', 52.0, "M 0 70 L 52 70 M 26 70 L 26 0"),
    ('U', 50.0, "M 0 70 L 0 24 E 25 24 25 24 180 360 L 50 70"),
    ('V', 58.0, "M 0 70 L 29 0 L 58 70"),
    ('W', 84.0, "M 0 70 L 21 0 L 42 62 L 63 0 L 84 70"),
    ('X', 52.0, "M 0 0 L 50 70 M 2 70 L 52 0"),
    ('Y', 54.0, "M 0 70 L 27 34 L 54 70 M 27 34 L 27 0"),
    ('Z', 50.0, "M 1 70 L 49 70 L 0 0 L 50 0"),
    ('a', 36.0, "M 3 45 E 17 34 19 16 125 0 L 36 0 M 36 29 L 17 29 E 17 14.5 17 14.5 90 270 E 17 20 19 20 270 345"),
    ('b', 42.0, "M 0 72 L 0 0 M 42 25 E 21 25 21 25 0 360"),
    ('c', 38.0, "E 22 25 22 25 46 314"),
    ('d', 42.0, "E 21 25 21 25 0 360 M 42 72 L 42 0"),
    ('e', 43.0, "M 1 27 L 43 27 E 22 25 21.5 25 5 316"),
    ('f', 26.0, "M 9 0 L 9 57 E 24 57 15 15 180 80 M 0 48 L 24 48"),
    ('g', 42.0, "E 21 25 21 25 0 360 M 42 50 L 42 -2 E 21 -2 21 19 0 -150"),
    ('h', 38.0, "M 0 72 L 0 0 M 0 30 E 19 30 19 20 180 0 L 38 0"),
    ('i', 0.0, "M 0 50 L 0 0 M 0 68 L 0 69"),
    ('j', 6.0, "M 6 50 L 6 -8 E -6 -8 12 12 0 -80 M 6 68 L 6 69"),
    ('k', 35.0, "M 0 72 L 0 0 M 33 50 L 0 18 M 12 30 L 35 0"),
    ('l', 0.0, "M 0 72 L 0 0"),
    ('m', 68.0, "M 0 50 L 0 0 M 0 32 E 17 32 17 18 180 0 L 34 0 M 34 32 E 51 32 17 18 180 0 L 68 0"),
    ('n', 38.0, "M 0 50 L 0 0 M 0 30 E 19 30 19 20 180 0 L 38 0"),
    ('o', 42.0, "E 21 25 21 25 0 360"),
    ('p', 42.0, "M 0 50 L 0 -20 M 42 25 E 21 25 21 25 0 360"),
    ('q', 42.0, "E 21 25 21 25 0 360 M 42 50 L 42 -20"),
    ('r', 22.0, "M 0 50 L 0 0 M 0 27 E 20 27 20 23 180 82"),
    ('s', 33.0, "E 16.5 37.5 15 12.5 30 270 M 16.5 25 E 16.5 12.5 16.5 12.5 90 -148"),
    ('t', 26.0, "M 9 66 L 9 14 E 22 14 13 14 180 288 M 0 50 L 24 50"),
    ('u', 38.0, "M 0 50 L 0 20 E 19 20 19 20 180 360 M 38 50 L 38 0"),
    ('v', 40.0, "M 0 50 L 20 0 L 40 50"),
    ('w', 62.0, "M 0 50 L 16 0 L 31 44 L 46 0 L 62 50"),
    ('x', 37.0, "M 0 0 L 36 50 M 1 50 L 37 0"),
    ('y', 40.0, "M 0 50 L 20 0 M 40 50 L 14 -15 L 4 -19"),
    ('z', 35.0, "M 1 50 L 34 50 L 0 0 L 35 0"),
    ('0', 44.0, "E 22 35 22 35 0 360"),
    ('1', 44.0, "M 8 57 L 25 70 L 25 0"),
    ('2', 44.0, "E 22 49.5 20 20.5 165 -28 L 2 0 L 43 0"),
    ('3', 44.0, "E 21 53 18 17 150 -90 L 16 36 M 21 36 E 22 18 21 18 90 -150"),
    ('4', 44.0, "M 32 0 L 32 70 L 0 19 L 44 19"),
    ('5', 44.0, "M 40 70 L 7 70 L 4 38 E 21 22.5 22 22.5 128 -146"),
    ('6', 44.0, "E 22 22 21 22 0 360 M 34 70 L 4 32"),
    ('7', 44.0, "M 0 70 L 44 70 L 16 0"),
    ('8', 44.0, "E 22 53 17.5 17 0 360 E 22 18 21 18 0 360"),
    ('9', 44.0, "E 22 48 21 22 0 360 M 10 0 L 40 38"),
    ('.', 0.0, "M 0 1 L 0 2"),
    (',', 4.0, "M 4 1 L 0 -12"),
    (':', 0.0, "M 0 2 L 0 3 M 0 42 L 0 43"),
    (';', 4.0, "M 4 1 L 0 -12 M 4 42 L 4 43"),
    ('!', 0.0, "M 0 70 L 0 22 M 0 1 L 0 2"),
    ('?', 34.0, "E 17 53 17 17 168 -62 L 16 28 L 16 20 M 16 1 L 16 2"),
    ('\'', 0.0, "M 0 70 L 0 54"),
    ('"', 14.0, "M 0 70 L 0 54 M 14 70 L 14 54"),
    ('(', 14.0, "E 30 28 30 50 125 235"),
    (')', 14.0, "E -16 28 30 50 55 -55"),
    ('[', 14.0, "M 14 78 L 0 78 L 0 -12 L 14 -12"),
    (']', 14.0, "M 0 78 L 14 78 L 14 -12 L 0 -12"),
    ('{', 18.0, "M 18 78 L 9 74 L 9 40 L 0 33 L 9 26 L 9 -8 L 18 -12"),
    ('}', 18.0, "M 0 78 L 9 74 L 9 40 L 18 33 L 9 26 L 9 -8 L 0 -12"),
    ('-', 24.0, "M 0 28 L 24 28"),
    ('_', 44.0, "M 0 -8 L 44 -8"),
    ('+', 38.0, "M 19 12 L 19 50 M 0 31 L 38 31"),
    ('=', 38.0, "M 0 40 L 38 40 M 0 22 L 38 22"),
    ('/', 30.0, "M 0 -6 L 30 76"),
    ('\\', 30.0, "M 30 -6 L 0 76"),
    ('|', 0.0, "M 0 -14 L 0 80"),
    ('<', 34.0, "M 34 52 L 0 31 L 34 10"),
    ('>', 34.0, "M 0 52 L 34 31 L 0 10"),
    ('*', 28.0, "M 14 70 L 14 40 M 1 62 L 27 48 M 1 48 L 27 62"),
    ('#', 50.0, "M 16 70 L 8 0 M 42 70 L 34 0 M 4 48 L 50 48 M 0 22 L 46 22"),
    ('%', 64.0, "M 52 70 L 12 0 E 13 54 13 15 0 360 E 51 16 13 15 0 360"),
    ('&', 56.0, "M 56 0 L 14 45 E 25 56 14 14 220 -40 L 10 32 E 21 18 20 18 125 330 L 50 34"),
    ('@', 74.0, "E 37 28 14 15 0 360 M 51 42 L 51 22 E 62 24 11 11 190 350 L 74 30 E 37 30 37 38 0 305"),
    ('$', 46.0, "E 23 52.5 21 17.5 32 270 M 23 35 E 23 17.5 23 17.5 90 -148 M 23 80 L 23 -10"),
    ('^', 32.0, "M 0 48 L 16 70 L 32 48"),
    ('~', 40.0, "M 0 26 L 8 34 L 16 34 L 25 27 L 33 27 L 40 35"),
    ('`', 10.0, "M 0 72 L 10 60"),
    ('£', 44.0, "M 42 0 L 0 0 L 10 14 L 10 52 E 26 52 16 18 180 30 M 0 34 L 32 34"),
    ('×', 30.0, "M 0 16 L 30 46 M 0 46 L 30 16"),
    ('…', 48.0, "M 0 1 L 0 2 M 24 1 L 24 2 M 48 1 L 48 2"),
];

const CUTS: &[(&str, f32)] = &[("COQS02356890", 0.5), ("GU", 0.5), ("BDPR", 0.3), ("EF", 0.34), ("HN", 2.0), ("A", 2.0)];
const GAP: f32 = 0.028;

type Line = ([f32; 2], [f32; 2]);

fn strokes(path: &str) -> Vec<Line> {
    let mut words = path.split_whitespace();
    let mut lines = Vec::new();
    let mut at = [0.0f32; 2];
    while let Some(word) = words.next() {
        let mut number = || words.next().unwrap().parse::<f32>().unwrap() * 0.01;
        match word {
            "M" => at = [number(), number()],
            "L" => {
                let to = [number(), number()];
                lines.push((at, to));
                at = to;
            }
            "E" => {
                let (c, r) = ([number(), number()], [number(), number()]);
                let (from, to) = ((number() * 100.0).to_radians(), (number() * 100.0).to_radians());
                let steps = ((to - from).abs() * 9.0).ceil().max(4.0) as usize;
                let point = |i: usize| {
                    let a = from + (to - from) * i as f32 / steps as f32;
                    let square = |v: f32| v.signum() * v.abs().powf(0.86);
                    [c[0] + r[0] * square(a.cos()), c[1] + r[1] * square(a.sin())]
                };
                for i in 0..steps {
                    lines.push((point(i), point(i + 1)));
                }
                at = point(steps);
            }
            _ => panic!("{word}"),
        }
    }
    lines
}

fn square(lines: &[Line]) -> Vec<[bool; 2]> {
    let flat = |l: &Line| (l.0[0] - l.1[0]).abs() < 1e-4 || (l.0[1] - l.1[1]).abs() < 1e-4;
    let meet = |p: [f32; 2], l: &Line| [l.0, l.1].iter().any(|q| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-3);
    let end = |i: usize, p| {
        let mut others = lines.iter().enumerate().filter(|(n, l)| *n != i && meet(p, l)).peekable();
        others.peek().is_none() || flat(&lines[i]) && others.all(|(_, l)| flat(l))
    };
    lines.iter().enumerate().map(|(i, l)| [end(i, l.0), end(i, l.1)]).collect()
}

fn away(p: [f32; 2], (a, b): &Line, square: [bool; 2]) -> f32 {
    let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let long = ab[0].hypot(ab[1]).max(1e-6);
    let along = (ap[0] * ab[0] + ap[1] * ab[1]) / long;
    let aside = (ap[0] * ab[1] - ap[1] * ab[0]).abs() / long;
    let (past, square) = if along < 0.0 { (-along, square[0]) } else { ((along - long).max(0.0), square[1]) };
    if square { past.max(aside) } else { past.hypot(aside) }
}

pub fn bake() -> Vec<u8> {
    let tall = ((TOP - LOW) * EM).round() as usize;
    let mut cells = Vec::new();
    let (mut x, mut y) = (0, 0);
    let plain = GLYPHS.iter().map(|g| (g.0, g.1, g.2, None));
    let stencil = GLYPHS.iter().filter(|g| g.0.is_ascii_uppercase() || g.0.is_ascii_digit()).map(|g| {
        let cut = CUTS.iter().find(|c| c.0.contains(g.0)).map(|c| c.1 * g.1 * 0.01);
        (char::from_u32(0xe000 + g.0 as u32).unwrap(), g.1, g.2, Some(cut.unwrap_or(9.0)))
    });
    for (c, width, path, cut) in plain.chain(stencil) {
        let lines = strokes(path);
        let ends = lines.iter().flat_map(|l| [l.0[0], l.1[0]]);
        let (low, high) = ends.fold((0.0f32, width * 0.01), |(l, h), v| (l.min(v), h.max(v)));
        let left = low - PAD;
        let wide = if lines.is_empty() { 0 } else { ((high - low + PAD * 2.0) * EM).ceil() as usize };
        if x + wide > WIDTH {
            (x, y) = (0, y + tall);
        }
        cells.push((c, width * 0.01 + BEARING * 2.0, left + BEARING, x, y, wide, lines, left, cut));
        x += wide;
    }
    let height = y + tall;
    let mut pixels = vec![0u8; WIDTH * height];
    for (_, _, _, x, y, wide, lines, left, cut) in &cells {
        let caps = square(lines);
        for v in 0..tall {
            for u in 0..*wide {
                let p = [left + (u as f32 + 0.5) / EM, TOP - (v as f32 + 0.5) / EM];
                let d = lines.iter().zip(&caps).map(|(l, c)| away(p, l, *c)).fold(f32::MAX, f32::min);
                let d = cut.map_or(d, |at| d.max(GAP + 0.078 - (p[0] - at).abs()));
                pixels[(y + v) * WIDTH + x + u] = ((1.0 - d / PAD).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    let mut out = Vec::new();
    for v in [cells.len(), WIDTH, height, tall] {
        out.extend((v as u32).to_le_bytes());
    }
    for v in [EM, PAD, TOP] {
        out.extend(v.to_le_bytes());
    }
    for (c, advance, left, x, y, wide, ..) in &cells {
        out.extend((*c as u32).to_le_bytes());
        out.extend(advance.to_le_bytes());
        out.extend(left.to_le_bytes());
        for v in [*x, *y, *wide, 0] {
            out.extend((v as u16).to_le_bytes());
        }
    }
    out.extend(pixels);
    out
}
