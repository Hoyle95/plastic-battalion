use crate::camera::Pose;
use kit::math::vec3;
use std::fmt::Write;

pub const ARMIES: [usize; 4] = [500, 1000, 2500, 5000];
pub const VIEW: Pose = Pose { focus: vec3(0.0, 0.0, 6.0), distance: 190.0, yaw: 0.0, pitch: 0.85 };
pub const FILE: &str = "plastic-battalion-benchmark.txt";
const WARM: f32 = 1.5;
const LENGTH: f32 = 5.5;

pub struct Benchmark {
    stage: usize,
    clock: f32,
    times: Vec<f32>,
    pub report: String,
}

pub enum Step {
    Run,
    Next(usize),
    Finished,
}

impl Benchmark {
    pub fn new(title: String) -> Benchmark {
        Benchmark { stage: 0, clock: 0.0, times: Vec::with_capacity(1 << 14), report: title }
    }

    pub fn progress(&self) -> (usize, usize) {
        (self.stage + 1, ARMIES.len())
    }

    pub fn frame(&mut self, dt: f32, visible: usize, gpu: f32) -> Step {
        self.clock += dt;
        if self.clock > WARM {
            self.times.push(dt * 1000.0);
        }
        if self.clock < LENGTH || self.times.is_empty() {
            return Step::Run;
        }
        self.times.sort_by(f32::total_cmp);
        let mean = self.times.iter().sum::<f32>() / self.times.len() as f32;
        let slow = self.times[self.times.len() * 99 / 100];
        let _ = writeln!(
            self.report,
            "{:>5} soldiers ({visible} in view): {:.0} fps, slowest 1% {:.0} fps, graphics card {gpu:.1} ms",
            ARMIES[self.stage], 1000.0 / mean, 1000.0 / slow
        );
        self.times.clear();
        self.clock = 0.0;
        self.stage += 1;
        match ARMIES.get(self.stage) {
            Some(n) => Step::Next(*n),
            None => Step::Finished,
        }
    }
}
