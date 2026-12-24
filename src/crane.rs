use crate::battle::Battle;
use crate::effects::{MAX_SPARKS, Spark};
use crate::scene::{COPTER, FIXER, TRUCK, FIXER_ARM, FIXER_REACH, FIXER_TOOL, Instance};
use crate::sound::Noise;
use kit::math::{Quat, Vec3, vec3};
use std::f32::consts::{PI, TAU};

const HINGE: Vec3 = vec3(0.72, 3.3, 0.4);
const LONG: f32 = 4.88;
const SLIDE: f32 = 3.75;
const NOZZLE: f32 = 1.42;
const FOLD: f32 = 1.396;
const CLEAR: f32 = 0.09;
const OVER: f32 = 0.35;
const DIP: f32 = 1.05;
const EMBERS: usize = 900;
const FALL: f32 = 150.0;

struct Arm {
    unit: u16,
    yaw: f32,
    tilt: f32,
    reach: f32,
    dip: f32,
    spot: [f32; 2],
    clock: f32,
    awake: bool,
    hot: bool,
    glow: f32,
}

struct Ember {
    at: Vec3,
    speed: Vec3,
    age: f32,
    life: f32,
}

pub struct Crane {
    arms: Vec<Arm>,
    embers: Vec<Ember>,
    random: u32,
}

fn turned(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

impl Crane {
    pub fn new() -> Crane {
        Crane { arms: Vec::new(), embers: Vec::with_capacity(EMBERS), random: 0x51f1_5e2d }
    }

    pub fn clear(&mut self) {
        self.arms.clear();
        self.embers.clear();
    }

    fn chance(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    pub fn draw(&mut self, battle: &Battle, dt: f32, fixtures: &mut Vec<Instance>, sparks: &mut Vec<Spark>, noises: &mut Vec<(Noise, Vec3, f32)>) {
        let t = battle.blend();
        let seen = |u: u16| battle.units.get(u as usize).filter(|u| u.figure != sim::FALLEN);
        let mut arms = std::mem::take(&mut self.arms);
        arms.retain(|a| seen(a.unit).is_some_and(|u| u.figure & 15 == FIXER));
        for f in &battle.board.fixers {
            let Some(u) = seen(f.unit).filter(|u| u.figure & 15 == FIXER) else { continue };
            let n = arms.iter().position(|a| a.unit == f.unit).unwrap_or_else(|| {
                arms.push(Arm { unit: f.unit, yaw: PI, tilt: 0.0, reach: 0.0, dip: FOLD, spot: [0.0; 2], clock: 0.0, awake: false, hot: false, glow: 0.0 });
                arms.len() - 1
            });
            let arm = &mut arms[n];
            let [x, z] = battle.place(f.unit as usize);
            let look = [0, 1].map(|k| u.facing_from[k] as f32 + (u.facing_to[k] - u.facing_from[k]) as f32 * t);
            let facing = look[0].atan2(look[1]);
            let turn = Quat::axis_angle(Vec3::UP, facing);
            let hinge = vec3(x, battle.lift(f.unit as usize), z) + turn.rotate(HINGE);
            let place = |p: u16| {
                if p & sim::SITE != 0 {
                    let site = battle.board.sites.get((p & !sim::SITE) as usize)?;
                    let e = site.edge([x, z].map(|v| (v * sim::ONE as f32) as i32), 0).map(|v| v as f32 / sim::ONE as f32);
                    return Some((e, 2.6, 0.0));
                }
                let u = seen(p)?;
                let soldier = !(TRUCK..=COPTER).contains(&(u.figure & 15));
                let high = if u.figure & 15 == COPTER { 2.2 } else { 2.6 };
                Some((battle.place(p as usize), battle.lift(p as usize) + high, if soldier { 0.2 } else { 1.0 }))
            };
            let patient = f.patient.filter(|_| f.busy).or(f.foe).and_then(place);
            if patient.is_some() != arm.awake && dt > 0.0 {
                arm.awake = patient.is_some();
                arm.clock = 0.0;
                noises.push((Noise::Servo, hinge, 0.7));
            }
            let mut goal = (PI, 0.0, 0.0, FOLD);
            if let Some(([px, pz], high, wide)) = patient {
                arm.clock -= dt;
                if arm.clock <= 0.0 {
                    arm.spot = [self.chance(), self.chance()];
                    arm.clock = 1.35 + self.chance() * 0.3;
                    if self.chance() > 0.1 {
                        noises.push((Noise::Clank, hinge, 0.6));
                    }
                }
                let near = vec3(x - px, 0.0, z - pz).normalize();
                let side = vec3(near.z, 0.0, -near.x);
                let target = vec3(px, high, pz) + (near * (1.5 + arm.spot[0] * 0.8) + side * (arm.spot[1] * 1.2)) * wide;
                let gap = target - hinge;
                let (flat, rise) = (gap.x.hypot(gap.z) - NOZZLE * DIP.cos(), gap.y + NOZZLE * DIP.sin());
                goal = (gap.x.atan2(gap.z) - facing, rise.atan2(flat.max(0.1)), (flat.hypot(rise) - LONG).clamp(0.0, SLIDE), DIP);
                goal.1 = goal.1.max(if flat < LONG { (flat / LONG).clamp(0.2, 1.0).acos() } else { 0.0 });
            }
            let ease = 1.0 - (-dt * 7.0).exp();
            let off = turned(arm.yaw, goal.0);
            let ahead = turned(arm.yaw, 0.0).abs() < 0.7;
            if off.abs() > 0.12 || ahead {
                goal.1 = goal.1.max(OVER);
            }
            if arm.tilt > CLEAR || off.abs() < 0.12 {
                arm.yaw += off * ease;
            }
            arm.tilt += (goal.1 - arm.tilt) * ease;
            arm.reach += (goal.2 - arm.reach) * ease;
            arm.dip += (goal.3 - arm.dip) * ease;
            let steady = off.abs() < 0.05 && (goal.2 - arm.reach).abs() < 0.25 && (goal.1 - arm.tilt).abs() < 0.05;
            let hot = patient.is_some() && steady && (0.12..0.95).contains(&arm.clock);

            let swing = Quat::axis_angle(Vec3::UP, facing + arm.yaw);
            let lift = swing * Quat::axis_angle(vec3(1.0, 0.0, 0.0), -arm.tilt);
            let dive = swing * Quat::axis_angle(vec3(1.0, 0.0, 0.0), arm.dip);
            let slid = hinge + lift.rotate(vec3(0.0, 0.0, arm.reach));
            let joint = slid + lift.rotate(vec3(0.0, 0.0, LONG));
            let mark = if battle.chosen(f.unit) { 2 } else { 0 };
            let tint = battle.tints[(u.army & 127) as usize];
            for (position, rotation, kind) in [(hinge, lift, FIXER_ARM), (slid, lift, FIXER_REACH), (joint, dive, FIXER_TOOL)] {
                fixtures.push(Instance { position, scale: 1.0, rotation, tint, kind: kind | mark << 8 });
            }

            let tip = joint + dive.rotate(vec3(0.0, 0.0, NOZZLE));
            if hot && !arm.hot && dt > 0.0 {
                noises.push((Noise::Weld, tip, 1.0));
            }
            arm.hot = hot;
            if !hot {
                continue;
            }
            if dt > 0.0 {
                arm.glow = 0.6 + 0.4 * self.chance();
                let many = (dt * 110.0 + self.chance() * 0.5 + 0.5) as usize;
                for _ in 0..many.min(EMBERS.saturating_sub(self.embers.len())) {
                    let speed = vec3(self.chance() * 22.0, 14.0 + self.chance() * 14.0, self.chance() * 22.0);
                    let life = 0.38 + self.chance() * 0.2;
                    self.embers.push(Ember { at: tip, speed, age: 0.0, life });
                }
            }
            for n in 0..3 {
                let way = Quat::axis_angle(Vec3::UP, n as f32 * TAU / 6.0 + arm.clock * 9.0).rotate(vec3(0.75, 0.25, 0.0)) * arm.glow;
                if sparks.len() < MAX_SPARKS {
                    sparks.push(Spark::new(tip - way, tip + way, 0.3 * arm.glow, 0.9, vec3(8.0, 12.0, 20.0)));
                }
            }
        }
        self.arms = arms;
        self.embers.retain_mut(|e| {
            e.age += dt;
            e.speed.y -= FALL * dt;
            e.at += e.speed * dt;
            if e.at.y < 0.05 {
                e.at.y = 0.05;
                e.speed = vec3(e.speed.x * 0.6, e.speed.y.abs() * 0.35, e.speed.z * 0.6);
            }
            let left = 1.0 - e.age / e.life;
            if left > 0.0 && sparks.len() < MAX_SPARKS {
                sparks.push(Spark::new(e.at - e.speed * 0.022, e.at, 0.075, left, vec3(14.0, 6.5 * left + 1.5, 1.6 * left)));
            }
            left > 0.0
        });
    }
}
