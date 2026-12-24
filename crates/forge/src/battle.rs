use std::f32::consts::TAU;

pub const RATE: f32 = 48000.0;
const BARS: usize = 64;
const SIXTEENTH: usize = 5625;
const BAR: usize = SIXTEENTH * 16;
const LOW_E: f32 = 41.203;

const FADE: f32 = 2.6;
const LEVEL: f32 = 0.139;
const LEAD: f32 = 0.1;

pub const LOW: usize = 0;
pub const DRY: usize = 1;
pub const FAR: usize = 2;

pub struct Band {
    rooms: [[Vec<f32>; 2]; 3],
    random: u32,
}

pub fn note(n: i32) -> f32 {
    LOW_E * 2f32.powf(n as f32 / 12.0)
}

fn root(bar: usize) -> i32 {
    match (bar / 8, bar % 8) {
        (2 | 6, b) => [0, 0, -4, -4, 5, 5, -5, -5][b],
        (4, b) => [3, 3, 3, 3, -2, -2, 1, 1][b],
        (5 | 7, b) => [0, 0, 3, 3, -4, -4, 1, -5][b],
        (_, b) => [0, 0, 0, 0, 1, 1, 0, 0][b],
    }
}

fn loud(bar: usize) -> f32 {
    [0.62, 0.78, 0.9, 0.5, 0.8, 1.0, 0.7, 0.96][bar / 8]
}

impl Band {
    pub fn new(seconds: f32, random: u32) -> Band {
        let blank = || [0, 1].map(|_| vec![0f32; (seconds * RATE) as usize]);
        Band { rooms: [blank(), blank(), blank()], random }
    }

    pub fn chance(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / u32::MAX as f32
    }

    pub fn put(&mut self, room: usize, at: usize, long: f32, loud: f32, pan: f32, mut sound: impl FnMut(f32, f32) -> f32) {
        let whole = self.rooms[0][0].len();
        let turn = (pan + 1.0) * TAU / 8.0;
        let (left, right) = (turn.cos() * loud, turn.sin() * loud);
        for i in 0..(long * RATE) as usize {
            let hiss = self.chance() * 2.0 - 1.0;
            let v = sound(i as f32 / RATE, hiss);
            let spot = at + i;
            if spot >= whole {
                break;
            }
            self.rooms[room][0][spot] += v * left;
            self.rooms[room][1][spot] += v * right;
        }
    }

    pub fn strings(&mut self, room: usize, at: usize, long: f32, n: i32, loud: f32, pan: f32) {
        let short = long < 0.2;
        for player in 0..4 {
            let late = (self.chance() * if short { 420.0 } else { 1900.0 }) as usize;
            let pitch = note(n) * (1.0 + (self.chance() - 0.5) * 0.009);
            let (sway, turn) = (4.6 + self.chance() * 1.3, self.chance());
            let mut phase = self.chance();
            let (mut a, mut b, mut wood) = (0.0f32, 0.0f32, 0.0f32);
            let tail = if short { 0.16 } else { 0.35 };
            let spread = (player as f32 - 1.5) * 0.13;
            self.put(room, at + late, long + tail, loud * 0.42, (pan + spread).clamp(-0.9, 0.9), |t, hiss| {
                let vibrato = if short { 0.0 } else { 0.0035 * (t * 2.0).min(1.0) * ((t * sway + turn) * TAU).sin() };
                phase = (phase + pitch * (1.0 + vibrato) / RATE).fract();
                let step = pitch / RATE;
                let mut saw = 2.0 * phase - 1.0;
                if phase < step {
                    let x = phase / step;
                    saw -= x + x - x * x - 1.0;
                } else if phase > 1.0 - step {
                    let x = (phase - 1.0) / step;
                    saw -= x * x + x + x + 1.0;
                }
                let bite = if short { 760.0 + 2600.0 * (-t * 22.0).exp() } else { 560.0 + 480.0 * (t * 0.9).min(1.0) };
                let cut = 1.0 - (-TAU * (bite + pitch * 1.6) / RATE).exp();
                a += (saw + hiss * if short { 0.5 * (-t * 60.0).exp() } else { 0.035 } - a) * cut;
                b += (a - b) * cut;
                wood += (b - wood) * 0.004;
                let open = if short { (t / 0.007).min(1.0) * (0.3 + 0.7 * (-t * 9.0).exp()) } else { (t / 0.28).min(1.0) };
                let shut = if t > long { (1.0 - (t - long) / tail).max(0.0) } else { 1.0 };
                (b - wood * 0.7) * open * shut * shut
            });
        }
    }

    pub fn drum(&mut self, at: usize, pitch: f32, loud: f32, pan: f32, long: f32) {
        let k = 1.0 + (self.chance() - 0.5) * 0.03;
        let (mut slap, mut skin) = (0.0f32, 0.0f32);
        self.put(LOW, at, long * 6.0, loud, pan, |t, hiss| {
            let turns = k * (pitch * t + 1.9 * (1.0 - (-t * 26.0).exp()));
            let ring = (turns * TAU).sin() * (-t / long).exp() + 0.3 * (turns * 1.59 * TAU).sin() * (-t / (long * 0.45)).exp();
            slap += (hiss - slap) * 0.11;
            skin += (slap - skin) * 0.03;
            (ring + (slap - skin) * 1.5 * (-t * 48.0).exp()) * (t / 0.0012).min(1.0) * (1.0 - t / (long * 6.0))
        });
    }

    pub fn tick(&mut self, at: usize, pitch: f32, loud: f32, pan: f32) {
        let mut low = 0.0f32;
        self.put(DRY, at, 0.09, loud, pan, |t, hiss| {
            low += (hiss - low) * 0.3;
            ((pitch * t * TAU).sin() * (-t * 85.0).exp() + (pitch * 2.42 * t * TAU).sin() * 0.4 * (-t * 130.0).exp() + low * 0.5 * (-t * 160.0).exp()) * (t / 0.0008).min(1.0)
        });
    }

    pub fn swell(&mut self, end: usize, long: f32, loud: f32) {
        let (mut a, mut b) = (0.0f32, 0.0f32);
        self.put(FAR, end - (long * RATE) as usize, long, loud, 0.0, |t, hiss| {
            let part = t / long;
            let cut = 0.012 + 0.05 * part * part;
            a += (hiss - a) * cut;
            b += (a - b) * cut;
            b * part.powi(3) * ((long - t) / 0.05).min(1.0)
        });
    }

    fn cells(&mut self, bar: usize) {
        let part = bar / 8;
        let base = root(bar) + if root(bar) < 0 { 12 } else { 0 };
        let third = if [0, 5].contains(&root(bar)) { 3 } else { 4 };
        let sixth = if third == 3 { 8 } else { 9 };
        let plain: [(usize, i32); 9] = [(0, 0), (2, 0), (3, 0), (4, 0), (6, 7), (8, 0), (10, 0), (12, third), (14, 0)];
        let turned: [(usize, i32); 10] = [(0, 0), (2, 0), (3, 0), (4, 0), (6, 7), (8, 0), (9, 0), (10, 0), (12, sixth), (14, 7)];
        let line: &[(usize, i32)] = if bar % 4 == 3 { &turned } else { &plain };
        for &(k, up) in line {
            if part == 3 && k % 6 != 0 {
                continue;
            }
            let strong = if [0, 6, 12].contains(&k) { 1.0 } else { 0.58 };
            let at = bar * BAR + k * SIXTEENTH;
            self.strings(DRY, at, 0.1, base + 12 + up, strong * loud(bar) * 1.3, -0.35);
            if part != 0 && part != 3 && strong == 1.0 {
                self.strings(DRY, at, 0.15, base + up.min(7), loud(bar) * 1.25, 0.3);
            }
            if [5, 7].contains(&part) && k % 4 != 2 {
                self.strings(DRY, at, 0.07, base + 24 + up, strong * loud(bar) * 0.42, 0.45);
            }
        }
    }

    fn bass(&mut self, bar: usize) {
        let part = bar / 8;
        if part == 0 || bar % 2 == 1 && root(bar) == root(bar - 1) {
            return;
        }
        let bars = if bar.is_multiple_of(2) && root(bar) != root(bar + 1) || !bar.is_multiple_of(2) { 1 } else { 2 };
        let long = (bars * BAR) as f32 / RATE - 0.25;
        self.strings(FAR, bar * BAR, long, root(bar) + if root(bar) < -4 { 12 } else { 0 }, 0.52 * loud(bar), 0.1);
        if part != 3 {
            self.strings(FAR, bar * BAR, long, root(bar) + 19, 0.2 * loud(bar), -0.3);
        }
    }

    fn drums(&mut self, bar: usize) {
        let part = bar / 8;
        let hits: &[(usize, f32)] = match part {
            0 => &[(0, 1.0), (6, 0.55)],
            3 => &[(0, 0.8), (3, 0.5)],
            6 => &[(0, 1.0), (3, 0.5), (6, 0.8), (10, 0.6), (12, 0.8)],
            _ => &[(0, 1.0), (6, 0.8), (10, 0.45), (12, 0.75)],
        };
        for &(k, strong) in hits {
            self.drum(bar * BAR + k * SIXTEENTH, 49.0, strong * loud(bar) * 0.7, 0.0, 0.17);
        }
        if part == 3 {
            for k in [4, 12] {
                self.tick(bar * BAR + k * SIXTEENTH, 640.0, 0.13, 0.4);
            }
            for k in (0..16).step_by(2) {
                self.tick(bar * BAR + k * SIXTEENTH, 910.0, if k % 8 == 0 { 0.09 } else { 0.05 }, -0.4);
            }
            return;
        }
        if part > 0 {
            for k in 0..16 {
                let strong = [0.0, 0.2, 0.3, 0.2, 0.75, 0.2, 0.3, 0.45, 0.0, 0.2, 0.35, 0.2, 0.75, 0.2, 0.4, 0.3][k];
                if strong > 0.0 {
                    let push = 0.85 + self.chance() * 0.3;
                    self.drum(bar * BAR + k * SIXTEENTH, if k % 8 == 4 { 104.0 } else { 122.0 }, strong * push * loud(bar) * 0.33, if k % 2 == 0 { 0.35 } else { -0.35 }, 0.07);
                }
            }
        }
        if bar % 8 == 7 {
            for (i, k) in (8..16).enumerate() {
                self.drum(bar * BAR + k * SIXTEENTH, [92.0, 92.0, 78.0, 78.0, 78.0, 66.0, 66.0, 58.0][i], (0.3 + 0.07 * i as f32) * loud(bar), (i as f32 - 3.5) * 0.15, 0.13);
            }
        }
    }

    fn tune(&mut self, from: usize, up: i32, notes: &[(f32, f32, i32)], strong: f32) {
        for &(at, long, n) in notes {
            let start = from * BAR + (at * BAR as f32) as usize;
            let seconds = long * BAR as f32 / RATE - 0.1;
            self.strings(FAR, start, seconds, n + up, strong, -0.15);
            self.strings(FAR, start, seconds, n + up - 12, strong * 0.7, 0.2);
        }
    }

    fn echo(&mut self, room: usize, wet: f32, out: &mut [Vec<f32>; 2]) {
        let whole = out[0].len();
        let sizes = [2473usize, 3067, 3691, 4327];
        let mut lines = sizes.map(|n| vec![0f32; n]);
        let mut dull = [0f32; 4];
        let mut thin = [0f32; 2];
        for i in 0..whole {
            let dry = [0, 1].map(|s| self.rooms[room][s][i]);
            let heard: [f32; 4] = std::array::from_fn(|k| lines[k][i % sizes[k]]);
            let half = heard.iter().sum::<f32>() * 0.5;
            for k in 0..4 {
                dull[k] += (heard[k] - half - dull[k]) * 0.3;
                lines[k][i % sizes[k]] = dry[k % 2] * 0.5 + dull[k] * 0.8;
            }
            let back = [heard[0] + heard[2], heard[1] + heard[3]];
            for s in 0..2 {
                thin[s] += (back[s] - thin[s]) * 0.012;
                out[s][i] += dry[s] + (back[s] - thin[s]) * wet;
            }
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        let whole = self.rooms[0][0].len();
        let mut out = [vec![0f32; whole], vec![0f32; whole]];
        for (room, wet) in [(LOW, 0.16), (DRY, 0.3), (FAR, 0.45)] {
            self.echo(room, wet, &mut out);
        }
        let quiet = (0.2 * RATE) as usize;
        for side in &mut out {
            for (i, x) in side.iter_mut().enumerate() {
                let left = (whole - i).saturating_sub(quiet) as f32 / (FADE * RATE);
                let start = (i as f32 / 96.0).min(1.0);
                *x *= start * (left.min(1.0) * TAU / 4.0).sin().powi(2);
            }
        }
        let shape = |x: f32, gain: f32| (x * gain).tanh() * 0.9;
        let mut gain = 0.6;
        for _ in 0..12 {
            let power = out.iter().flatten().map(|x| shape(*x, gain).powi(2) as f64).sum::<f64>() / (2 * whole) as f64;
            gain *= LEVEL / power.sqrt() as f32;
        }
        let lead = std::iter::repeat_n(0.0, (LEAD * RATE) as usize);
        let [left, right] = out.map(|side| lead.clone().chain(side.iter().map(|x| shape(*x, gain))).collect::<Vec<_>>());
        kit::tape::pack(&left, &right)
    }
}

pub fn bake() -> Vec<u8> {
    let mut s = Band::new((BARS * BAR) as f32 / RATE + 5.0, 7654321);
    for bar in 0..BARS {
        s.cells(bar);
        s.bass(bar);
        s.drums(bar);
    }
    let calm = [(0.0, 2.0, 24), (2.0, 1.0, 27), (3.0, 1.0, 24), (4.0, 1.5, 29), (5.5, 0.5, 27), (6.0, 1.0, 26), (7.0, 0.9, 23)];
    let bold = [(0.0, 1.5, 24), (1.5, 0.5, 26), (2.0, 1.5, 27), (3.5, 0.5, 31), (4.0, 1.5, 32), (5.5, 0.5, 31), (6.0, 1.0, 29), (7.0, 0.9, 26)];
    s.tune(16, 0, &calm, 0.4);
    s.tune(40, 0, &bold, 0.42);
    s.tune(56, 0, &bold, 0.36);
    s.tune(24, 0, &[(0.0, 3.8, 19), (4.0, 1.9, 20), (6.0, 1.9, 19)], 0.2);
    s.tune(32, 0, &[(0.0, 1.9, 22), (2.0, 1.9, 27), (4.0, 1.9, 26), (6.0, 1.9, 25)], 0.26);
    for (bar, strong) in [(8, 1.6), (16, 1.6), (32, 1.8), (40, 2.4), (56, 2.4), (64, 2.0)] {
        s.swell(bar * BAR, 3.2, strong);
        s.drum(bar * BAR, 38.0, 0.8, 0.0, 0.5);
    }
    for (n, strong) in [(0, 0.5), (12, 0.4), (19, 0.3), (24, 0.3), (27, 0.2)] {
        s.strings(FAR, BARS * BAR, 2.4, n, strong, (n - 12) as f32 * 0.02);
        s.strings(DRY, BARS * BAR, 0.15, n + 12, strong, 0.0);
    }
    s.finish()
}
