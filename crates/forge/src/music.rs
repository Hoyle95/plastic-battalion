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
