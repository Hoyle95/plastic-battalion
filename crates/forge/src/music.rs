use crate::battle::{Band, DRY, FAR, note as low_note};
use std::f32::consts::TAU;
use std::f64::consts::PI;

const RATE: f64 = 48000.0;
const LONG: f64 = 37.0;
const BEAT: f64 = 0.125;
const LOW_D: f64 = 73.42;

struct Score {
    sides: [Vec<f32>; 2],
    random: u32,
}

fn note(n: i32) -> f64 {
    LOW_D * 2f64.powf(n as f64 / 12.0)
}

fn wave(turns: f64) -> f64 {
    (2.0 * PI * turns).sin()
}

fn noise(random: &mut u32) -> f64 {
    *random ^= *random << 13;
    *random ^= *random >> 17;
    *random ^= *random << 5;
    *random as f64 / 2f64.powi(31) - 1.0
}

fn times(from: f64, to: f64, step: f64) -> impl Iterator<Item = f64> {
    (0..((to - from) / step).round() as usize).map(move |i| from + i as f64 * step)
}

impl Score {
    fn put(&mut self, at: f64, long: f64, loud: f64, pan: f64, mut sound: impl FnMut(f64, &mut u32) -> f64) {
        let start = (at * RATE).round() as usize;
        let count = ((long * RATE).round() as usize).min(self.sides[0].len() - start);
        let turn = (pan + 1.0) * PI / 4.0;
        for i in 0..count {
            let v = sound(i as f64 / RATE, &mut self.random) * loud;
            self.sides[0][start + i] += (v * turn.cos()) as f32;
            self.sides[1][start + i] += (v * turn.sin()) as f32;
        }
    }

    fn snare(&mut self, at: f64, loud: f64) {
        let mut low = 0.0;
        self.put(at, 0.22, loud, 0.12, |t, random| {
            let x = noise(random);
            low += (x - low) * 0.35;
            (x - low) * (-t * 22.0).exp() * 0.8 + wave(185.0 * t + 1.0 - (-t * 60.0).exp()) * (-t * 30.0).exp() * 0.6
        });
    }

    fn kick(&mut self, at: f64, loud: f64) {
        self.put(at, 0.45, loud, 0.0, |t, _| wave(46.0 * t + 3.2 * (1.0 - (-t * 28.0).exp())) * (-t * 7.0).exp() * (t / 0.001).min(1.0));
    }

    fn tom(&mut self, at: f64, loud: f64, pitch: f64, pan: f64) {
        self.put(at, 0.4, loud, pan, |t, _| wave(pitch * t + 1.1 * (1.0 - (-t * 30.0).exp())) * (-t * 9.0).exp() * (t / 0.001).min(1.0));
    }

    fn low(&mut self, at: f64, long: f64, pitch: f64, loud: f64) {
        let (mut y, mut z) = (0.0, 0.0);
        self.put(at, long, loud, 0.0, |t, _| {
            let saw: f64 = [(1.0, 0.0), (1.004, 0.31), (0.997, 0.67)].iter().map(|(d, p)| 2.0 * (pitch * d * t + p).fract() - 1.0).sum();
            let cut = 0.02 + 0.07 * (-t * 5.0).exp();
            y += (saw / 3.0 - y) * cut;
            z += (y - z) * cut;
            z * (t / 0.003).min((long - t) / 0.02).min(1.0) * (0.45 + 0.55 * (-t * 3.0).exp())
        });
    }

    fn bell(&mut self, at: f64, pitch: f64, loud: f64, pan: f64) {
        self.put(at, 1.1, loud, pan, |t, _| {
            let parts = [(1.0, 1.0, 5.0), (0.45, 2.76, 11.0), (0.2, 5.4, 22.0)];
            parts.iter().map(|(part, ratio, fall)| part * wave(pitch * ratio * t) * (-t * fall).exp()).sum::<f64>() * (t / 0.001).min(1.0)
        });
    }

    fn hit(&mut self, at: f64, loud: f64) {
        self.kick(at, 1.1 * loud);
        self.tom(at, 0.9 * loud, 62.0, -0.2);
        self.snare(at, 0.7 * loud);
        let mut low = 0.0;
        self.put(at, 1.8, 0.5 * loud, 0.0, |t, random| {
            low += (noise(random) - low) * 0.25;
            low * (-t * 3.0).exp()
        });
    }

    fn roll(&mut self, from: f64, to: f64, loud: f64, rise: f64) {
        for at in times(from, to, 0.0625) {
            self.snare(at, loud + (at - from) * rise);
        }
    }

    fn march(&mut self, from: f64, to: f64, loud: f64, full: bool) {
        for (i, at) in times(from, to, BEAT).enumerate() {
            let k = i % 16;
            let tap = [1.0, 0.0, 0.35, 0.35, 0.8, 0.0, 0.35, 0.0, 1.0, 0.0, 0.35, 0.35, 0.8, 0.3, 0.5, 0.4][k];
            if tap > 0.0 {
                self.snare(at, tap * loud * 0.55);
            }
            if full && [0, 6, 8].contains(&k) {
                self.kick(at, loud);
            }
            if full && k >= 13 && i / 16 % 2 == 1 {
                self.tom(at, loud * 0.7, [110.0, 92.0, 74.0][k - 13], (k as f64 - 14.0) * 0.4);
            }
        }
    }

    fn riff(&mut self, from: f64, to: f64, loud: f64) {
        for (i, at) in times(from, to, BEAT * 2.0).enumerate() {
            let k = i % 8;
            let pitch = note([0, 0, -4, -2][i / 8 % 4] + [0, 0, 12, 0, 7, 0, 3, 5][k]);
            self.low(at, BEAT * 1.8, pitch, if k == 0 { 1.5 } else { 1.0 } * loud);
        }
    }

    fn tune(&mut self, from: f64, notes: &[(u32, i32)], loud: f64) {
        for &(at, n) in notes {
            self.bell(from + at as f64 * 0.25, note(36 + n), loud, (n % 5) as f64 / 8.0 - 0.2);
        }
    }
}

pub fn bake() -> Vec<u8> {
    let mut s = Score { sides: [0, 1].map(|_| vec![0.0; (LONG * RATE) as usize]), random: 1234567 };
    s.march(0.0, 4.0, 0.42, false);
    s.low(0.0, 4.0, LOW_D / 2.0, 0.7);
    s.tune(0.5, &[(0, 0), (2, 3), (4, 7), (6, 3), (8, 5), (10, 2)], 0.13);
    s.roll(3.5, 4.0, 0.1, 0.7);
    s.hit(4.0, 1.0);
    s.march(4.0, 17.5, 0.62, true);
    s.riff(4.0, 17.5, 1.5);
    for at in [7.5, 9.5, 12.5, 15.0] {
        s.hit(at, 0.7);
    }
    s.hit(17.5, 0.6);
    s.march(17.5, 22.0, 0.26, false);
    s.tune(17.5, &[(0, 0), (1, 3), (2, 7), (3, 12), (4, 10), (6, 7), (8, 8), (9, 7), (10, 3), (11, 5), (12, 7), (14, 2), (16, 0)], 0.2);
    for at in times(17.5, 22.0, 0.5) {
        s.tom(at, 0.4, if at.fract() > 0.0 { 98.0 } else { 73.0 }, 0.0);
    }
    s.march(22.0, 25.0, 0.5, true);
    s.riff(22.0, 25.0, 1.1);
    s.hit(22.0, 0.6);
    s.roll(24.25, 25.0, 0.12, 0.6);
    s.hit(25.0, 1.0);
    s.march(25.0, 33.0, 0.7, true);
    s.riff(25.0, 33.0, 1.7);
    s.hit(29.0, 1.0);
    for (at, n) in times(25.0, 33.0, 2.0).zip([12, 12, 8, 10]) {
        s.low(at, 1.9, note(n), 1.0);
    }
    s.roll(32.5, 33.0, 0.2, 0.8);
    s.hit(33.0, 1.1);
    for (pitch, loud) in [(LOW_D / 2.0, 2.0), (LOW_D, 1.2), (note(7), 0.8)] {
        s.low(33.0, 3.2, pitch, loud);
    }
    s.tune(33.5, &[(0, 0), (1, 3), (2, 7), (3, 12), (5, 10), (6, 7)], 0.22);
    s.tune(33.5, &[(8, 12)], 0.286);
    let [left, right] = s.sides.map(|side| side.iter().map(|x| (x * 0.8).tanh()).collect::<Vec<_>>());
    kit::tape::pack(&left, &right)
}

type Line<'a> = &'a [(f32, f32, i32)];

const MINOR: [i32; 3] = [0, 3, 7];
const MAJOR: [i32; 3] = [0, 4, 7];

struct Player {
    band: Band,
    beat: f32,
}

impl Player {
    fn new(tempo: f32, beats: f32, tail: f32, random: u32) -> Player {
        let beat = 60.0 / tempo;
        Player { band: Band::new(beats * beat + tail, random), beat }
    }

    fn at(&self, beat: f32) -> usize {
        (beat * self.beat * crate::battle::RATE) as usize
    }

    fn drum(&mut self, at: f32, pitch: f32, loud: f32, long: f32) {
        let start = self.at(at);
        self.band.drum(start, pitch, loud, 0.0, long);
    }

    fn tick(&mut self, at: f32, pitch: f32, loud: f32, pan: f32) {
        let start = self.at(at);
        self.band.tick(start, pitch, loud, pan);
    }

    fn strings(&mut self, at: f32, long: f32, n: i32, loud: f32, pan: f32) {
        let start = self.at(at);
        let seconds = long * self.beat;
        self.band.strings(if seconds < 0.2 { DRY } else { FAR }, start, seconds, n, loud, pan);
    }

    fn swell(&mut self, at: f32, loud: f32) {
        let end = self.at(at);
        self.band.swell(end, 2.4, loud);
    }

    fn pluck(&mut self, at: f32, n: i32, loud: f32, pan: f32, ring: f32) {
        let start = self.at(at) + (self.band.chance() * 260.0) as usize;
        let pitch = low_note(n);
        let mut soft = 0.0;
        self.band.put(DRY, start, ring * 5.0, loud, pan, |t, hiss| {
            soft += (hiss - soft) * 0.12;
            let body: f32 = (1..8).map(|h| h as f32).map(|h| (pitch * h * (1.0 + 0.0004 * h * h) * t * TAU).sin() / h.powf(1.25) * (-t * (0.6 + 0.4 * h) / ring).exp()).sum();
            (body * 0.6 + soft * 0.9 * (-t * 110.0).exp()) * (t / 0.0025).min(1.0) * (1.0 - t / (ring * 5.0))
        });
    }

    fn piano(&mut self, at: f32, n: i32, loud: f32, pan: f32) {
        let start = self.at(at);
        let pitch = low_note(n);
        let ring = 0.9;
        let mut soft = 0.0;
        self.band.put(DRY, start, 1.6, loud, pan, |t, hiss| {
            soft += (hiss - soft) * 0.06;
            let body: f32 = (1..11).map(|h| h as f32).map(|h| {
                let bend = pitch * h * (1.0 + 0.00025 * h * h).sqrt();
                let fade = 0.7 * (-t * (1.6 + h) / ring).exp() + 0.3 * (-t * (0.5 + 0.35 * h) / ring).exp();
                ((bend * t * TAU).sin() + (bend * 1.0011 * t * TAU).sin()) * 0.5 / h.powf(0.95) * fade
            }).sum();
            (body * 0.55 + soft * 1.4 * (-t * 70.0).exp()) * (t / 0.0018).min(1.0) * ((1.6 - t) / 0.3).min(1.0)
        });
    }

    fn brass(&mut self, at: f32, long: f32, n: i32, loud: f32, bright: f32) {
        for (pan, off) in [(-0.3, 0.9975f32), (0.05, 1.0), (0.35, 1.0028)] {
            let start = self.at(at) + (self.band.chance() * 700.0) as usize;
            let seconds = long * self.beat;
            let pitch = low_note(n) * off;
            let sway = self.band.chance();
            self.band.put(FAR, start, seconds + 0.16, loud * 0.4, pan, |t, hiss| {
                let rise = (t / 0.07).min(1.0);
                let shut = if t > seconds { 1.0 - (t - seconds) / 0.16 } else { 1.0 };
                let open = rise * rise * (3.0 - 2.0 * rise) * (0.72 + 0.28 * (-t * 5.0).exp()) * shut.max(0.0);
                let turns = pitch * t + 0.05 * (-t * 30.0).exp() + 0.0025 * pitch / 5.0 * ((t * 4.8 + sway) * TAU).sin() * (t * 1.4).min(1.0) / TAU;
                let body: f32 = (1..14).map(|h| h as f32).map(|h| {
                    let near = pitch * h / (260.0 + 900.0 * bright * open);
                    (turns * h * TAU).sin() / h.sqrt() / (1.0 + near * near)
                }).sum();
                (body + hiss * 0.012) * open
            });
        }
    }

    fn horn(&mut self, line: Line, from: f32, up: i32, loud: f32) {
        for &(at, long, n) in line {
            self.brass(from + at, long * 0.94, n + up, loud, 0.35);
        }
    }

    fn snare(&mut self, at: f32, loud: f32) {
        let start = self.at(at) + (self.band.chance() * 180.0) as usize;
        let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
        self.band.put(DRY, start, 0.2, loud, 0.12, |t, hiss| {
            a += (hiss - a) * 0.34;
            b += (a - b) * 0.34;
            c += (b - c) * 0.09;
            ((b - c) * 1.5 * (-t * 25.0).exp() + ((178.0 * t + 0.5 * (1.0 - (-t * 60.0).exp())) * TAU).sin() * 0.45 * (-t * 32.0).exp()) * (t / 0.0012).min(1.0) * (1.0 - t / 0.2)
        });
    }

    fn chord(&mut self, at: f32, long: f32, chord: (i32, [i32; 3]), loud: f32) {
        for (k, up) in chord.1.into_iter().enumerate() {
            let n = 18 + (chord.0 + up - 18).rem_euclid(12);
            self.strings(at, long, n, loud, (k as f32 - 1.0) * 0.4);
        }
    }

    fn close(&mut self, at: f32, chord: (i32, [i32; 3]), loud: f32) {
        self.drum(at, 42.0, loud * 1.4, 0.34);
        self.strings(at, 2.2 / self.beat, chord.0, loud * 0.9, 0.0);
        self.chord(at, 2.2 / self.beat, chord, loud * 0.6);
    }
}

fn sneak() -> Vec<u8> {
    let mut p = Player::new(92.0, 112.0, 5.0, 2468101);
    let creep = [(8, MINOR), (8, MINOR), (4, MAJOR), (3, MAJOR)];
    let peek = [(1, MINOR), (6, MAJOR), (11, MAJOR), (3, MAJOR)];
    let tune: [(f32, i32); 29] = [
        (0.0, 32), (1.5, 28), (2.5, 25), (4.0, 34), (5.5, 30), (6.5, 25), (8.0, 35), (9.0, 34), (9.5, 30), (10.5, 27), (12.0, 31), (13.5, 34), (14.5, 27), (16.0, 28), (16.5, 32), (17.5, 37), (18.5, 35), (19.0, 32),
        (20.0, 34), (21.5, 37), (22.5, 34), (24.0, 35), (25.0, 30), (25.5, 27), (26.5, 30), (28.0, 34), (29.5, 31), (30.5, 29), (31.0, 27),
    ];
    for bar in 0..28 {
        let from = bar as f32 * 4.0;
        let middle = (12..20).contains(&bar);
        let thin = !(4..24).contains(&bar);
        let chord = if middle { peek[bar % 4] } else { creep[bar % 4] };
        let base = if chord.0 < 3 { chord.0 + 12 } else { chord.0 };
        let steps: &[(f32, i32, f32)] = if bar % 2 == 0 { &[(0.0, 0, 1.0), (1.5, 7, 0.6), (2.75, 0, 0.7)] } else { &[(0.0, 0, 1.0), (0.75, 0, 0.5), (2.5, 7, 0.65)] };
        for &(k, up, strong) in steps {
            p.pluck(from + k, base + up, strong * 0.8, -0.1, 0.34);
            p.pluck(from + k, base + up + 12, strong * 0.4, 0.05, 0.22);
        }
        p.drum(from, 58.0, 0.34, 0.12);
        p.drum(from + 1.75, 58.0, 0.2, 0.1);
        if bar % 4 == 3 {
            for (k, pitch) in [(3.0, 96.0), (3.25, 96.0), (3.5, 78.0)] {
                p.drum(from + k, pitch, 0.15, 0.08);
            }
        }
        if !thin {
            for k in [1.0, 3.0] {
                p.tick(from + k, 720.0, 0.1, 0.45);
            }
            for k in [0.5, 1.5, 2.0, 2.5, 3.5] {
                p.tick(from + k, 1150.0, 0.035, -0.45);
            }
            p.chord(from, 3.7, chord, if middle { 0.11 } else { 0.07 });
        }
        if !thin && !middle {
            let tone = |k: usize| 24 + (chord.0 + chord.1[k] - 24).rem_euclid(12);
            let reply: &[(f32, usize)] = if bar % 2 == 1 { &[(1.5, 2), (2.0, 1), (3.0, 0)] } else { &[(3.5, 1)] };
            for &(k, which) in reply {
                p.pluck(from + k, tone(which), 0.42, 0.4, 0.2);
            }
        }
    }
    for (at, n) in tune {
        p.pluck(48.0 + at, n, 0.74, 0.3, 0.3);
        p.pluck(48.02 + at, n - 12, 0.28, -0.3, 0.3);
    }
    for (at, n) in [(97.5, 27), (101.5, 23), (105.5, 28), (108.0, 27), (109.0, 22), (110.0, 19)] {
        p.pluck(at, n, 0.36, 0.35, 0.3);
    }
    p.close(112.0, (8, MINOR), 0.24);
    for (k, n) in [(0.0, 8), (0.02, 20), (0.05, 27)] {
        p.pluck(112.0 + k, n, 0.7, 0.0, 0.6);
    }
    p.band.finish()
}

fn advance() -> Vec<u8> {
    let mut p = Player::new(100.0, 128.0, 5.0, 1357911);
    let (d, c, f, g) = ((10, MINOR), (8, MAJOR), (1, MAJOR), (3, MINOR));
    let (a, b) = ((5, MAJOR), (6, MAJOR));
    let first = [d, d, b, f, g, d, c, a];
    let second = [d, c, b, f, g, b, a, d];
    let walk = [
        (0.0, 1.5, 22), (1.5, 0.5, 25), (2.0, 2.0, 29), (4.0, 1.5, 27), (5.5, 0.5, 25), (6.0, 2.0, 22), (8.0, 1.0, 22), (9.0, 1.0, 25), (10.0, 2.0, 30), (12.0, 3.0, 29),
        (16.0, 1.5, 27), (17.5, 0.5, 29), (18.0, 2.0, 30), (20.0, 1.5, 29), (21.5, 0.5, 27), (22.0, 2.0, 25), (24.0, 1.0, 24), (25.0, 1.0, 27), (26.0, 2.0, 32), (28.0, 3.0, 29),
    ];
    let climb = [
        (0.0, 1.5, 34), (1.5, 0.5, 32), (2.0, 2.0, 29), (4.0, 1.5, 32), (5.5, 0.5, 27), (6.0, 2.0, 24), (8.0, 1.0, 22), (9.0, 1.0, 25), (10.0, 2.0, 30), (12.0, 1.5, 32), (13.5, 0.5, 29), (14.0, 2.0, 25),
        (16.0, 1.5, 27), (17.5, 0.5, 29), (18.0, 2.0, 30), (20.0, 1.5, 34), (21.5, 0.5, 32), (22.0, 2.0, 30), (24.0, 2.0, 33), (26.0, 2.0, 29), (28.0, 3.5, 34),
    ];
    for bar in 0..32 {
        let from = bar as f32 * 4.0;
        let part = (bar + 4) / 8;
        let chord = match part {
            0 => d,
            3 => second[(bar + 4) % 8],
            4 => [d, b, c, d][bar % 4],
            _ => first[(bar + 4) % 8],
        };
        let loud = [0.6, 0.85, 0.62, 1.0, 0.8][part];
        let base = if chord.0 < 3 { chord.0 + 12 } else { chord.0 };
        p.brass(from, 0.8, base, 0.62 * loud, 0.6);
        p.brass(from + 2.0, 0.8, if base > 6 { base - 5 } else { base + 7 }, 0.5 * loud, 0.6);
        p.drum(from, 50.0, 0.42 * loud, 0.15);
        p.drum(from + 2.0, 50.0, 0.3 * loud, 0.13);
        let taps = [0.8, 0.0, 0.3, 0.35, 0.7, 0.0, 0.3, 0.0, 0.8, 0.0, 0.3, 0.35, 0.7, 0.3, 0.45, 0.35];
        for (k, strong) in taps.into_iter().enumerate() {
            if strong > 0.0 && (part != 2 || k % 4 == 0) {
                p.snare(from + k as f32 * 0.25, strong * loud * 0.34);
            }
        }
        if part > 0 {
            for k in [1.0, 3.0] {
                p.chord(from + k, 0.24, chord, 0.4 * loud);
            }
            p.chord(from, 3.8, chord, if part == 2 { 0.2 } else { 0.12 });
        }
    }
    p.horn(&walk, 16.0, 0, 0.5);
    for &(at, long, n) in &walk {
        p.strings(48.0 + at, long * 0.9, n, 0.42, -0.2);
        p.strings(48.0 + at, long * 0.9, n - 12, 0.3, 0.2);
    }
    p.horn(&climb, 80.0, 0, 0.55);
    p.horn(&climb, 80.0, -12, 0.36);
    p.horn(&[(0.0, 1.5, 29), (1.5, 0.5, 27), (2.0, 2.0, 25), (4.0, 1.5, 25), (5.5, 0.5, 27), (6.0, 2.0, 30), (8.0, 2.0, 27), (10.0, 2.0, 24), (12.0, 3.5, 22)], 112.0, 0, 0.4);
    for at in [16.0, 80.0, 112.0] {
        p.swell(at, 1.0);
    }
    p.close(128.0, d, 0.4);
    p.brass(128.0, 3.2, 10, 0.5, 0.4);
    p.brass(128.0, 3.2, 22, 0.4, 0.4);
    p.snare(128.0, 0.26);
    p.band.finish()
}

fn press() -> Vec<u8> {
    let mut p = Player::new(150.0, 192.0, 5.0, 9753113);
    let (g, e, c, d) = ((3, MINOR), (11, MAJOR), (8, MINOR), (10, MAJOR));
    let calm = [g, g, e, e, c, c, d, d];
    let hot = [g, (1, MAJOR), e, d, c, e, (4, MAJOR), d];
    for bar in 0..48 {
        let from = bar as f32 * 4.0;
        let part = match bar { 0..4 => 0, 4..12 => 1, 12..20 => 2, 20..24 => 3, 24..32 => 4, 32..40 => 5, 40..44 => 6, _ => 7 };
        let chord = match part {
            0 | 3 => g,
            4 | 5 => hot[bar % 8],
            7 => [c, e, d, d][bar % 4],
            _ => calm[(bar + 4) % 8],
        };
        let loud = [0.55, 0.7, 0.85, 0.5, 0.9, 1.0, 0.85, 0.7][part];
        let base = chord.0 + if chord.0 < 3 { 12 } else { 0 };
        for (k, up) in [0, 12, 7, 0, 12, 7, 0, chord.1[1] + 12].into_iter().enumerate() {
            let strong = if [0, 3, 6].contains(&k) { 1.0 } else { 0.55 };
            p.piano(from + k as f32 * 0.5, base + up, strong * loud * 0.62, -0.15);
        }
        if ![0, 3].contains(&part) {
            for k in 0..8 {
                let strong = if [0, 3, 6].contains(&k) { 1.0 } else { 0.5 };
                let n = 18 + (chord.0 + chord.1[[0, 0, 1, 2, 2, 1, 0, 1][k]] - 18).rem_euclid(12);
                p.strings(from + k as f32 * 0.5, 0.24, n, strong * loud * 0.8, 0.3);
                if part == 5 {
                    p.strings(from + k as f32 * 0.5 + 0.25, 0.18, n, loud * 0.34, -0.35);
                }
            }
        }
        for (k, strong) in [(0.0, 1.0), (1.5, 0.7), (3.0, 0.8)] {
            p.drum(from + k, 52.0, strong * loud * 0.42, 0.12);
        }
        if [2, 4, 5, 6].contains(&part) {
            for k in [1.0, 2.0, 2.5, 3.5] {
                p.drum(from + k, 112.0, loud * 0.12, 0.06);
            }
        }
        if [0, 3].contains(&part) {
            for k in 0..8 {
                p.tick(from + k as f32 * 0.5, 880.0, if k % 4 == 0 { 0.1 } else { 0.05 }, 0.4);
            }
        }
    }
    let slow = [(0.0, 7.6, 30), (8.0, 7.6, 27), (16.0, 7.6, 32), (24.0, 7.4, 29)];
    let line = [(0.0, 3.8, 34), (4.0, 3.8, 32), (8.0, 3.8, 30), (12.0, 3.8, 29), (16.0, 3.8, 27), (20.0, 3.8, 30), (24.0, 3.8, 32), (28.0, 3.6, 29)];
    let last = [(0.0, 3.8, 27), (4.0, 3.8, 30), (8.0, 3.8, 29), (12.0, 3.6, 26)];
    for (tune, from, loud) in [(&slow[..], 16.0, 0.2), (&slow[..], 48.0, 0.3), (&line[..], 96.0, 0.32), (&line[..], 128.0, 0.4), (&slow[2..], 144.0, 0.32), (&last[..], 176.0, 0.32)] {
        for &(at, long, n) in tune {
            p.strings(from + at, long, n, loud, -0.2);
            p.strings(from + at, long, n - 12, loud * 0.8, 0.2);
        }
    }
    for at in [16.0, 48.0, 96.0, 128.0, 192.0] {
        p.swell(at, 1.4);
    }
    p.close(192.0, g, 0.42);
    p.piano(192.0, 3, 0.8, 0.0);
    p.piano(192.0, 15, 0.6, 0.0);
    p.band.finish()
}

fn weary() -> Vec<u8> {
    let mut p = Player::new(66.0, 84.0, 4.5, 8642013);
    let (f, c, b, g) = ((1, MAJOR), (8, MAJOR), (6, MAJOR), (3, MINOR));
    let d = (10, MINOR);
    let chords = [f, c, f, c, d, b, f, g, c, c, d, b, f, c, d, b, g, c, f, b, f];
    for (bar, chord) in chords.into_iter().enumerate() {
        let from = bar as f32 * 4.0;
        let loud = if bar < 2 { 0.7 } else if (10..18).contains(&bar) { 1.0 } else { 0.85 };
        let base = if chord.0 < 3 { chord.0 + 12 } else { chord.0 };
        p.strings(from, 3.9, base, 0.42 * loud, 0.1);
        p.chord(from, 3.9, chord, 0.3 * loud);
        for (k, which) in [0, 1, 2, 1, 0, 2, 1, 2].into_iter().enumerate() {
            let n = 24 + (chord.0 + chord.1[which] - 24).rem_euclid(12) + if k == 4 { 12 } else { 0 };
            p.pluck(from + k as f32 * 0.5, n, if k == 0 { 0.3 } else { 0.2 } * loud, if k % 2 == 0 { -0.4 } else { 0.4 }, 0.5);
        }
        if (10..18).contains(&bar) {
            p.drum(from, 46.0, 0.24, 0.2);
            p.drum(from + 2.5, 46.0, 0.12, 0.16);
        }
    }
    let home = [
        (0.0, 1.5, 32), (1.5, 0.5, 29), (2.0, 1.0, 30), (3.0, 1.0, 29), (4.0, 2.0, 27), (6.0, 1.5, 24), (8.0, 1.5, 25), (9.5, 0.5, 29), (10.0, 2.0, 34), (12.0, 3.0, 30),
        (16.0, 1.0, 29), (17.0, 1.0, 25), (18.0, 2.0, 32), (20.0, 1.5, 30), (21.5, 0.5, 29), (22.0, 2.0, 27), (24.0, 2.0, 24), (26.0, 2.0, 27), (28.0, 3.0, 32),
    ];
    let hope = [
        (0.0, 2.0, 34), (2.0, 1.0, 32), (3.0, 1.0, 29), (4.0, 3.0, 30), (8.0, 1.0, 29), (9.0, 1.0, 32), (10.0, 2.0, 37), (12.0, 3.0, 36),
        (16.0, 1.5, 37), (17.5, 0.5, 36), (18.0, 2.0, 34), (20.0, 2.0, 30), (22.0, 2.0, 34), (24.0, 2.0, 30), (26.0, 1.0, 29), (27.0, 1.0, 27), (28.0, 2.0, 27), (30.0, 1.5, 24),
    ];
    p.horn(&home, 8.0, 0, 0.46);
    p.horn(&hope, 40.0, 0, 0.42);
    for &(at, long, n) in &hope {
        p.strings(40.0 + at, long * 0.95, n - 12, 0.34, -0.25);
    }
    p.horn(&[(0.0, 3.0, 25), (4.0, 2.0, 30), (6.0, 2.0, 34), (8.0, 3.6, 29)], 72.0, 0, 0.36);
    p.strings(84.0, 2.4, 13, 0.4, 0.0);
    p.chord(84.0, 2.4, f, 0.28);
    for (k, n) in [(0.0, 25), (0.25, 29), (0.5, 32), (0.75, 37)] {
        p.pluck(84.0 + k, n, 0.26, k - 0.4, 0.7);
    }
    p.band.finish()
}

type Tune = fn() -> Vec<u8>;

pub fn more() -> [(&'static str, Tune); 4] {
    [("battle_2", sneak), ("battle_3", advance), ("battle_4", press), ("battle_5", weary)]
}
