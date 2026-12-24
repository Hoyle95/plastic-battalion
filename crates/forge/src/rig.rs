use crate::solid::{Figure, Hand};
use kit::math::{Quat, Vec3, smoothstep, vec3};

pub const STEPS: usize = 24;
pub const IDLES: usize = 3;
pub const ACT: f32 = 68.0;
pub const WINDUP: f32 = 8.0;
const UPPER: f32 = 0.72;
const LOWER: f32 = 0.68;
const WAIST: Vec3 = vec3(0.0, 2.68, 0.02);
const NECK: Vec3 = vec3(0.0, 3.78, 0.1);
const SHOULDER: [Vec3; 2] = [vec3(0.47, 3.55, 0.08), vec3(-0.47, 3.55, 0.06)];
const BEND: [[Vec3; 2]; 2] = [[vec3(0.36, -0.62, 0.7), vec3(-0.42, 0.24, 0.86)], [vec3(-0.44, -0.58, 0.66), vec3(0.4, 0.3, 0.86)]];
const GRIP: Vec3 = vec3(-0.27, 3.86, 0.62);
const ALONG: Vec3 = vec3(0.09, 0.05, 1.0);

#[derive(Clone, Copy)]
pub struct Bone {
    pub turn: Quat,
    pub shift: Vec3,
    pub size: f32,
}

impl Bone {
    pub fn apply(&self, p: Vec3) -> Vec3 {
        self.turn.rotate(p) * self.size + self.shift
    }

    fn about(turn: Quat, from: Vec3, to: Vec3) -> Bone {
        Bone { turn, shift: to - turn.rotate(from), size: 1.0 }
    }
}

fn back(q: Quat) -> Quat {
    Quat { x: -q.x, y: -q.y, z: -q.z, w: q.w }
}

fn facing(forward: Vec3, up: Vec3) -> Quat {
    let z = forward.normalize();
    let x = up.cross(z).normalize();
    let y = z.cross(x);
    let trace = x.x + y.y + z.z;
    let q = if trace > 0.0 {
        Quat { x: y.z - z.y, y: z.x - x.z, z: x.y - y.x, w: 1.0 + trace }
    } else if x.x > y.y && x.x > z.z {
        Quat { x: 1.0 + x.x - y.y - z.z, y: x.y + y.x, z: z.x + x.z, w: y.z - z.y }
    } else if y.y > z.z {
        Quat { x: x.y + y.x, y: 1.0 + y.y - x.x - z.z, z: y.z + z.y, w: z.x - x.z }
    } else {
        Quat { x: z.x + x.z, y: y.z + z.y, z: 1.0 + z.z - x.x - y.y, w: x.y - y.x }
    };
    q.normalize()
}

fn mix(a: Quat, b: Quat, t: f32) -> Quat {
    let s = if a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w < 0.0 { -t } else { t };
    let f = 1.0 - t;
    Quat { x: a.x * f + b.x * s, y: a.y * f + b.y * s, z: a.z * f + b.z * s, w: a.w * f + b.w * s }.normalize()
}

#[derive(Clone, Copy)]
enum Reach {
    Held,
    Swung(f32),
    Free { wrist: Vec3, finger: Vec3, palm: Vec3 },
}

#[derive(Clone, Copy)]
struct Pose {
    torso: [Vec3; 2],
    head: [Vec3; 2],
    gun: Vec3,
    aim: [Vec3; 2],
    size: f32,
    left: Reach,
    right: Reach,
    elbows: [Vec3; 2],
    drop: Vec3,
}

#[derive(Clone, Copy)]
pub struct Key {
    torso: Quat,
    head: Quat,
    gun: Quat,
    at: Vec3,
    size: f32,
    hands: [(Quat, Vec3); 2],
    elbows: [Vec3; 2],
    drop: Vec3,
}

pub struct Rig {
    down: Vec3,
    wrists: [Vec3; 2],
    ways: [[Vec3; 2]; 2],
    pub clips: Vec<Vec<Key>>,
}

impl Pose {
    fn key(&self, hands: [&Hand; 2], down: Vec3) -> Key {
        let torso = facing(self.torso[0], self.torso[1]);
        let from = back(torso);
        let world = facing(self.aim[0], self.aim[1]) * back(facing(ALONG, Vec3::UP));
        let gun = from * world;
        let hold = |reach: Reach, hand: &Hand| match reach {
            Reach::Held => (Quat::IDENTITY, Vec3::ZERO),
            Reach::Swung(a) => {
                let axis = Vec3::UP.cross(ALONG).normalize() * (a * 0.5).sin();
                (Quat { x: axis.x, y: axis.y, z: axis.z, w: (a * 0.5).cos() }, Vec3::ZERO)
            }
            Reach::Free { wrist, finger, palm } => {
                let turn = facing(finger, palm) * back(facing(hand.finger, hand.palm));
                let local = back(world);
                let turn = local * turn;
                let spot = local.rotate(wrist - self.gun) + GRIP;
                (turn, spot - GRIP - turn.rotate(hand.wrist - down - GRIP))
            }
        };
        Key {
            torso,
            head: from * facing(self.head[0], self.head[1]),
            gun,
            at: from.rotate(self.gun - WAIST),
            size: self.size,
            hands: [hold(self.left, hands[0]), hold(self.right, hands[1])],
            elbows: self.elbows.map(|e| from.rotate(e.normalize())),
            drop: self.drop,
        }
    }

    fn with(mut self, change: impl Fn(&mut Pose)) -> Pose {
        change(&mut self);
        self
    }
}

impl Key {
    fn mix(&self, o: &Key, t: f32) -> Key {
        Key {
            torso: mix(self.torso, o.torso, t),
            head: mix(self.head, o.head, t),
            gun: mix(self.gun, o.gun, t),
            at: self.at.lerp(o.at, t),
            size: self.size + (o.size - self.size) * t,
            hands: [0, 1].map(|i| (mix(self.hands[i].0, o.hands[i].0, t), self.hands[i].1.lerp(o.hands[i].1, t))),
            elbows: [0, 1].map(|i| self.elbows[i].lerp(o.elbows[i], t)),
            drop: self.drop.lerp(o.drop, t),
        }
    }

    fn pack(&self, out: &mut Vec<f32>) {
        let q = |q: Quat| [q.x, q.y, q.z, q.w];
        let v = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        for row in [
            q(self.torso),
            q(self.head),
            q(self.gun),
            v(self.at, self.size),
            q(self.hands[0].0),
            v(self.hands[0].1, self.drop.x),
            q(self.hands[1].0),
            v(self.hands[1].1, self.drop.y),
            v(self.elbows[0], self.drop.z),
            v(self.elbows[1], 0.0),
        ] {
            out.extend(row);
        }
    }
}

fn play(keys: &[(f32, Key)], length: f32) -> Vec<Key> {
    (0..STEPS)
        .map(|i| {
            let t = i as f32 / (STEPS - 1) as f32 * length;
            let after = keys.iter().position(|k| k.0 > t).unwrap_or(keys.len() - 1).max(1);
            let (a, b) = (&keys[after - 1], &keys[after]);
            a.1.mix(&b.1, smoothstep(a.0, b.0, t))
        })
        .collect()
}

fn side(p: Vec3) -> Vec3 {
    vec3(-p.x, p.y, p.z)
}

fn free(wrist: Vec3, finger: Vec3, palm: Vec3) -> Reach {
    Reach::Free { wrist, finger, palm }
}

struct Set {
    ease: Pose,
    ready: Pose,
    idles: [Vec<(f32, Pose)>; IDLES],
    act: Vec<(f32, Pose)>,
}

fn gripping() -> Pose {
    let (wrist, finger, palm) = (vec3(0.27, 3.06, 0.44), vec3(0.0, 0.1, 1.0), vec3(-1.0, 0.0, 0.0));
    Pose {
        torso: [vec3(0.0, -0.06, 1.0), vec3(0.0, 1.0, 0.1)],
        head: [vec3(0.0, -0.1, 1.0), Vec3::UP],
        gun: vec3(0.0, 3.0, 0.6),
        aim: [ALONG, Vec3::UP],
        size: 0.0,
        left: free(wrist, finger, palm),
        right: free(side(wrist), side(finger), side(palm)),
        elbows: [vec3(1.0, -0.8, -0.3), vec3(-1.0, -0.8, -0.3)],
        drop: Vec3::ZERO,
    }
}

fn looks(ease: Pose) -> Vec<(f32, Pose)> {
    let turn = |x: f32, y: f32| ease.with(|p| {
        p.head[0] = vec3(x, y, 1.0);
        p.torso[0].x += x * 0.22;
    });
    vec![(0.0, ease), (0.14, turn(0.9, 0.02)), (0.36, turn(1.0, 0.0)), (0.54, turn(-0.85, 0.05)), (0.8, turn(-0.95, 0.0)), (1.0, ease)]
}

fn helmet(ease: Pose, left: bool) -> Vec<(f32, Pose)> {
    let touch = |x: f32, y: f32| {
        let (wrist, finger, palm) = (vec3(0.36 + x, 4.11 + y, 0.4), vec3(-0.75, 0.55, -0.35), vec3(-0.5, -0.8, -0.2));
        ease.with(|p| {
            p.head[0] = vec3(if left { 0.12 } else { -0.12 }, -0.22, 1.0);
            if left {
                p.left = free(wrist, finger, palm);
                p.elbows[0] = vec3(1.0, -0.3, 0.3);
            } else {
                p.right = free(side(wrist), side(finger), side(palm));
                p.elbows[1] = vec3(-1.0, -0.3, 0.3);
            }
        })
    };
    vec![(0.0, ease), (0.2, touch(0.0, 0.0)), (0.34, touch(0.05, 0.05)), (0.46, touch(-0.02, -0.01)), (0.6, touch(0.05, 0.05)), (0.72, touch(0.0, 0.0)), (1.0, ease)]
}

fn stretch(ease: Pose, by: Vec3) -> Vec<(f32, Pose)> {
    let up = ease.with(|p| {
        p.gun += by;
        p.head[0] = vec3(0.35, -0.55, 1.0);
        p.torso[0].x += 0.12;
        p.torso[1].z += 0.05;
    });
    vec![(0.0, ease), (0.25, up), (0.45, up.with(|p| p.head[0].x = -0.1)), (0.7, up), (1.0, ease)]
}

fn set(name: &str) -> Set {
    let aim = Pose {
        torso: [vec3(-0.5, -0.02, 1.0), vec3(0.0, 1.0, 0.08)],
        head: [vec3(-0.02, -0.08, 1.0), vec3(-0.2, 1.0, 0.0)],
        gun: GRIP,
        aim: [ALONG, Vec3::UP],
        size: 1.0,
        left: Reach::Held,
        right: Reach::Held,
        elbows: [vec3(0.5, -1.0, 0.1), vec3(-1.0, -0.35, 0.0)],
        drop: Vec3::ZERO,
    };
    let rest = aim.with(|p| {
        p.torso = [vec3(-0.12, 0.0, 1.0), Vec3::UP];
        p.head = [vec3(0.05, -0.04, 1.0), Vec3::UP];
        p.elbows = [vec3(0.8, -1.0, -0.1), vec3(-0.8, -0.7, -0.5)];
    });
    let low = rest.with(|p| {
        p.gun = vec3(-0.33, 2.92, 0.64);
        p.aim = [vec3(0.64, -0.52, 0.56), vec3(0.29, 0.93, 0.23)];
    });
    match name {
        "rifleman" => Set { ease: low, ready: aim, idles: [looks(low), helmet(low, true), stretch(low, vec3(0.05, 0.22, 0.05))], act: Vec::new() },
        "charger" => {
            let port = rest.with(|p| {
                p.gun = vec3(-0.24, 3.19, 0.59);
                p.aim = [vec3(0.47, 0.72, 0.5), vec3(0.48, 0.73, 0.49)];
            });
            let charge = aim.with(|p| {
                p.torso = [vec3(-0.45, -0.15, 1.0), vec3(0.0, 1.0, 0.18)];
                p.head = [vec3(0.05, -0.04, 1.0), Vec3::UP];
                p.gun = vec3(-0.5, 2.98, 0.42);
                p.aim = [vec3(0.18, 0.08, 1.0), vec3(0.12, 1.0, 0.0)];
                p.elbows = [vec3(0.6, -1.0, 0.0), vec3(-0.7, 0.1, -1.0)];
            });
            Set { ease: port, ready: charge, idles: [looks(port), helmet(port, true), stretch(port, vec3(0.0, -0.18, 0.08))], act: Vec::new() }
        }
        "grenadier" => {
            let hang = free(vec3(0.7, 2.42, 0.12), vec3(0.05, -1.0, 0.15), vec3(-1.0, 0.0, 0.0));
            let ease = rest.with(|p| {
                p.gun = vec3(-0.42, 2.98, 0.74);
                p.aim = [vec3(0.45, 0.1, 1.0), vec3(0.75, 1.0, 0.0)];
                p.left = hang;
                p.elbows = [vec3(0.4, -0.3, -1.0), vec3(-0.8, -0.8, -0.4)];
            });
            let cocked = aim.with(|p| {
                p.torso = [vec3(-0.62, 0.12, 1.0), vec3(0.0, 1.0, -0.14)];
                p.head = [vec3(0.06, 0.06, 1.0), Vec3::UP];
                p.gun = vec3(-0.92, 4.17, -0.31);
                p.aim = [vec3(0.1, 0.95, -0.3), vec3(1.0, -0.12, -0.06)];
                p.left = free(vec3(0.42, 3.75, 1.28), vec3(-0.05, 0.25, 1.0), vec3(-0.4, -1.0, 0.0));
                p.elbows = [vec3(0.7, -0.8, 0.0), vec3(-1.0, 0.0, -0.4)];
            });
            let wound = cocked.with(|p| {
                p.torso = [vec3(-0.85, 0.2, 1.0), vec3(0.0, 1.0, -0.24)];
                p.gun = vec3(-0.88, 4.05, -0.55);
                p.drop = vec3(0.0, -0.05, -0.1);
            });
            let flung = cocked.with(|p| {
                p.torso = [vec3(0.05, 0.0, 1.0), vec3(0.0, 1.0, 0.08)];
                p.gun = vec3(-0.5, 4.72, 0.72);
                p.aim = [vec3(0.1, 0.2, 1.0), vec3(1.0, 0.08, -0.12)];
                p.left = free(vec3(0.72, 3.15, 0.62), vec3(0.2, -0.5, 1.0), vec3(-1.0, 0.0, 0.0));
            });
            let through = flung.with(|p| {
                p.torso = [vec3(0.45, -0.25, 1.0), vec3(0.0, 1.0, 0.35)];
                p.head = [vec3(0.02, 0.0, 1.0), Vec3::UP];
                p.gun = vec3(0.02, 3.1, 1.28);
                p.aim = [vec3(0.3, -0.9, 0.6), vec3(1.0, 0.2, -0.1)];
                p.size = 0.0;
                p.left = hang;
                p.drop = vec3(0.0, -0.06, 0.12);
            });
            let gone = flung.with(|p| p.size = 0.0);
            let fetch = ease.with(|p| {
                p.gun = vec3(-0.24, 3.42, 0.66);
                p.aim = [vec3(0.9, 0.1, 0.5), vec3(0.1, 1.0, 0.0)];
                p.head[0] = vec3(-0.1, -0.5, 1.0);
                p.size = 0.0;
            });
            let got = fetch.with(|p| {
                p.size = 1.0;
                p.gun += vec3(-0.08, 0.02, 0.14);
            });
            let toss = |high: f32| ease.with(|p| {
                let palm = vec3(-0.5, 2.9, 0.7);
                p.right = free(vec3(-0.56, 2.86, 0.58), vec3(0.15, 0.1, 1.0), vec3(0.1, 1.0, 0.0));
                p.gun = palm + vec3(0.02, 0.2 + high, 0.1);
                p.head[0] = vec3(-0.35, -0.42 + high * 0.35, 1.0);
            });
            let juggle = vec![(0.0, ease), (0.16, toss(0.0)), (0.26, toss(0.62)), (0.36, toss(0.0)), (0.42, toss(0.0)), (0.53, toss(0.8)), (0.64, toss(0.0)), (0.82, toss(0.0)), (1.0, ease)];
            Set {
                ease,
                ready: cocked,
                idles: [looks(ease), juggle, helmet(ease, true)],
                act: vec![(0.0, cocked), (5.0, wound), (WINDUP, flung), (WINDUP + 0.4, gone), (13.0, through), (18.0, through), (27.0, fetch), (30.0, fetch), (33.0, got), (48.0, ease), (54.0, ease), (ACT, cocked)],
            }
        }
        "bazooka" => {
            let aimed = aim.with(|p| {
                p.torso = [vec3(-0.6, 0.0, 1.0), vec3(0.0, 1.0, 0.04)];
                p.head = [vec3(-0.04, -0.03, 1.0), vec3(0.16, 1.0, 0.0)];
                p.gun = vec3(-0.61, 3.65, 0.6);
                p.aim = [vec3(0.0, 0.06, 1.0), vec3(0.05, 1.0, 0.1)];
                p.elbows = [vec3(0.5, -1.0, 0.2), vec3(-0.7, -1.0, 0.0)];
            });
            let ease = rest.with(|p| {
                p.gun = vec3(0.25, 3.08, 0.74);
                p.aim = [vec3(0.9, 0.21, 0.39), vec3(-0.18, 0.28, 0.94)];
            });
            let load = aimed.with(|p| {
                p.gun = vec3(-0.44, 3.3, 0.72);
                p.aim = [vec3(0.25, 0.42, 1.0), vec3(-0.2, 1.0, 0.0)];
                p.head[0] = vec3(-0.7, -0.35, 0.8);
            });
            let reach = |x: f32| load.with(|p| {
                p.right = free(vec3(-0.58, 3.98 + x * 0.08, 0.2 - x * 0.16), vec3(0.15, -0.3, -1.0), vec3(0.3, -1.0, 0.2));
                p.elbows[1] = vec3(-0.6, 0.6, 1.0);
            });
            Set {
                ease,
                ready: aimed,
                idles: [looks(ease), stretch(ease, vec3(0.05, 0.2, 0.06)), helmet(ease, true)],
                act: vec![(0.0, aimed), (WINDUP, aimed), (WINDUP + 1.5, aimed.with(|p| p.gun += vec3(0.0, 0.1, -0.16))), (16.0, aimed), (28.0, load), (36.0, reach(0.0)), (42.0, reach(0.6)), (48.0, reach(0.0)), (56.0, load), (ACT, aimed)],
            }
        }
        "medic" => {
            let ease = rest.with(|p| {
                p.gun = vec3(-0.46, 2.9, 0.72);
                p.aim = [vec3(0.35, 0.0, 1.0), vec3(0.45, 1.0, 0.0)];
                p.left = free(vec3(0.7, 2.42, 0.12), vec3(0.05, -1.0, 0.15), vec3(-1.0, 0.0, 0.0));
                p.elbows = [vec3(0.4, -0.3, -1.0), vec3(-0.8, -0.8, -0.4)];
            });
            let over = |a: f32, lean: f32, press: f32| rest.with(|p| {
                let (s, c) = a.sin_cos();
                p.torso = [vec3(0.03 * c, -0.5 - lean, 1.0), vec3(0.0, 1.0, 0.5 + lean)];
                p.head = [vec3(0.02 - 0.05 * c, -0.72 - lean * 0.5, 1.0), vec3(0.03 * s, 1.0, 0.72)];
                p.gun = vec3(-0.13 + 0.15 * c, 2.72 + 0.1 * s, 1.36 + 0.06 * c);
                p.aim = [vec3(0.35, -0.4, 1.0), vec3(0.1 + 0.18 * c, 1.0, 0.4)];
                p.left = free(vec3(0.36, 2.62 - press, 1.16), vec3(-0.42, -0.38, 0.85), vec3(-0.45, -0.85, -0.5));
                p.elbows = [vec3(0.9, -0.7, -0.2), vec3(-0.9, -0.6, -0.2)];
            });
            let ready = over(0.0, 0.0, 0.0);
            let act = (0..=16).map(|k| {
                let part = k as f32 / 16.0;
                let swell = 0.5 - 0.5 * (part * std::f32::consts::TAU).cos();
                (part * ACT, over(part * 3.0 * std::f32::consts::TAU, 0.07 * swell, 0.05 * swell))
            }).collect();
            let peek = ease.with(|p| {
                p.gun = vec3(-0.3, 3.24, 0.78);
                p.aim = [vec3(0.5, 0.1, 1.0), vec3(0.2, 1.0, 0.0)];
                p.head[0] = vec3(-0.25, -0.5, 1.0);
            });
            let roll = |a: f32| peek.with(|p| {
                p.aim[1] = vec3(0.2 + a, 1.0, 0.0);
                p.gun.y += a.abs() * 0.06;
            });
            Set {
                ease,
                ready,
                idles: [
                    looks(ease),
                    vec![(0.0, ease), (0.16, peek), (0.3, roll(0.5)), (0.44, roll(-0.4)), (0.58, roll(0.5)), (0.72, peek), (0.84, peek), (1.0, ease)],
                    stretch(ease, vec3(0.05, 0.2, 0.05)),
                ],
                act,
            }
        }
        "radio" => {
            let (wrist, finger, palm) = (vec3(0.5, 3.79, 0.2), vec3(-0.25, 0.85, 0.42), vec3(-1.0, -0.25, 0.05));
            let ready = aim.with(|p| {
                p.torso = [vec3(0.22, -0.02, 1.0), vec3(0.0, 1.0, 0.04)];
                p.head = [vec3(-0.04, -0.03, 1.0), vec3(0.06, 1.0, 0.0)];
                p.gun = vec3(-0.34, 3.72, 1.24);
                p.aim = [vec3(0.05, 0.03, 1.0), Vec3::UP];
                p.left = free(wrist, finger, palm);
                p.elbows = [vec3(0.8, -1.0, 0.0), vec3(-0.6, -1.0, 0.0)];
            });
            let ease = ready.with(|p| {
                p.torso = [vec3(-0.05, 0.0, 1.0), Vec3::UP];
                p.head = [vec3(0.05, -0.06, 1.0), vec3(0.08, 1.0, 0.0)];
                p.gun = vec3(-0.56, 2.72, 0.42);
                p.aim = [vec3(0.05, -0.75, 0.66), vec3(0.0, 0.66, 0.75)];
                p.elbows[1] = vec3(-0.6, -0.4, -1.0);
            });
            let down = ease.with(|p| {
                p.left = free(vec3(0.42, 3.2, 0.62), vec3(-0.7, 0.35, 0.6), vec3(-0.6, -0.2, -0.75));
                p.elbows[0] = vec3(0.9, -1.0, -0.1);
            });
            let turn = |x: f32, y: f32| down.with(|p| {
                p.head[0] = vec3(x, y, 1.0);
                p.torso[0].x += x * 0.22;
            });
            let nod = |y: f32| ease.with(|p| p.head[0].y += y);
            let wave = |x: f32, y: f32| nod(-0.05).with(|p| {
                p.gun = vec3(-0.62 + x, 3.3 + y, 0.95);
                p.aim = [vec3(-0.1 + x, 0.25, 1.0), Vec3::UP];
                p.elbows[1] = vec3(-0.8, -1.0, -0.2);
            });
            let call = ready.with(|p| {
                p.torso = [vec3(0.05, 0.05, 1.0), vec3(0.0, 1.0, -0.06)];
                p.head = [vec3(-0.12, 0.16, 1.0), vec3(0.06, 1.0, 0.0)];
                p.gun = vec3(-0.68, 4.6, 0.58);
                p.aim = [vec3(0.0, 0.95, 0.35), vec3(0.0, -0.35, 0.95)];
                p.elbows[1] = vec3(-1.0, 0.0, 0.3);
            });
            Set {
                ease,
                ready,
                idles: [
                    vec![(0.0, ease), (0.12, down), (0.24, turn(0.8, 0.02)), (0.42, turn(0.9, 0.0)), (0.56, turn(-0.8, 0.04)), (0.76, turn(-0.85, 0.0)), (0.88, down), (1.0, ease)],
                    vec![(0.0, ease), (0.14, wave(0.0, 0.0)), (0.28, wave(0.1, 0.12)), (0.42, wave(-0.04, 0.0)), (0.56, wave(0.08, 0.14)), (0.7, wave(0.0, 0.0)), (1.0, ease)],
                    vec![(0.0, ease), (0.2, nod(-0.12)), (0.32, nod(0.02)), (0.44, nod(-0.12)), (0.6, nod(0.06)), (0.8, nod(0.06)), (1.0, ease)],
                ],
                act: vec![(0.0, ready), (WINDUP, call), (22.0, call.with(|p| p.gun.y += 0.08)), (34.0, call), (50.0, call), (60.0, ready), (ACT, ready)],
            }
        }
        "gunner" => {
            let hip = aim.with(|p| {
                p.torso = [vec3(-0.6, -0.05, 1.0), vec3(0.0, 1.0, 0.05)];
                p.head = [vec3(0.02, -0.08, 1.0), Vec3::UP];
                p.gun = vec3(-0.55, 2.94, 0.36);
                p.aim = [vec3(0.2, 0.03, 1.0), vec3(0.06, 1.0, 0.0)];
                p.elbows = [vec3(0.5, -1.0, 0.0), vec3(-0.7, 0.1, -1.0)];
            });
            let ease = rest.with(|p| {
                p.gun = vec3(-0.39, 2.93, 0.63);
                p.aim = [vec3(0.62, -0.57, 0.55), vec3(0.15, 0.85, 0.5)];
            });
            Set { ease, ready: hip, idles: [looks(ease), stretch(ease, vec3(0.04, 0.2, 0.06)), helmet(ease, true)], act: Vec::new() }
        }
        "sniper" => {
            let ease = rest.with(|p| {
                p.gun = vec3(-0.16, 3.3, 0.61);
                p.aim = [vec3(0.33, 0.9, 0.27), vec3(0.34, 0.9, 0.25)];
            });
            let bolt = |x: f32| aim.with(|p| {
                p.head = [vec3(-0.04, -0.02, 1.0), vec3(-0.08, 1.0, 0.0)];
                p.right = free(vec3(-0.5, 3.86 + x * 0.08, 0.5 - x * 0.26), vec3(0.5, 0.25, 0.9), vec3(0.9, -0.2, -0.4));
            });
            let kicked = aim.with(|p| {
                p.gun += vec3(0.0, 0.05, -0.1);
                p.aim[0].y += 0.07;
            });
            Set {
                ease,
                ready: aim,
                idles: [looks(ease), helmet(ease, true), stretch(ease, vec3(0.06, -0.12, 0.12))],
                act: vec![(0.0, aim), (WINDUP, aim), (WINDUP + 1.0, kicked), (15.0, aim), (22.0, bolt(0.0)), (27.0, bolt(1.0)), (32.0, bolt(1.0)), (38.0, bolt(0.0)), (46.0, aim), (ACT, aim)],
            }
        }
        _ => {
            let lap = rest.with(|p| {
                p.torso = [vec3(0.0, 0.0, 1.0), vec3(0.0, 1.0, 0.08)];
                p.head = [vec3(0.05, -0.15, 1.0), Vec3::UP];
                p.gun = vec3(0.08, 3.24, 1.0);
                p.aim = [vec3(0.3, 0.05, 0.95), vec3(-0.2, 0.98, 0.05)];
                p.elbows = [vec3(0.9, -1.0, -0.2), vec3(-0.9, -1.0, -0.2)];
            });
            let over = lap.with(|p| {
                p.torso = [vec3(0.0, -0.1, 1.0), vec3(0.0, 1.0, 0.24)];
                p.head = [vec3(0.0, -0.12, 1.0), Vec3::UP];
                p.gun = vec3(0.0, 4.02, 1.4);
                p.aim = [vec3(0.0, -0.9, 0.35), vec3(0.0, 0.35, 0.9)];
                p.left = Reach::Swung(-1.15);
                p.right = Reach::Swung(-1.15);
            });
            let dropped = over.with(|p| {
                p.gun = vec3(0.0, 3.86, 1.36);
                p.aim = [vec3(0.0, -1.0, -0.33), vec3(0.0, -0.3, 1.0)];
                p.left = free(vec3(0.2, 4.1, 1.16), vec3(-0.1, 0.35, 0.95), vec3(-1.0, 0.1, 0.0));
                p.right = free(vec3(-0.2, 4.1, 1.16), vec3(0.1, 0.35, 0.95), vec3(1.0, 0.1, 0.0));
            });
            let sunk = dropped.with(|p| {
                p.gun = vec3(0.0, 3.2, 1.12);
                p.size = 0.0;
            });
            let ears = sunk.with(|p| {
                p.torso = [vec3(0.12, -0.25, 1.0), vec3(0.0, 1.0, 0.3)];
                p.head = [vec3(0.25, -0.6, 1.0), Vec3::UP];
                p.left = free(vec3(0.38, 3.91, 0.4), vec3(-0.2, 1.0, 0.05), vec3(-1.0, 0.0, 0.0));
                p.right = free(vec3(-0.34, 3.91, 0.4), vec3(0.2, 1.0, 0.05), vec3(1.0, 0.0, 0.0));
                p.elbows = [vec3(1.0, -0.4, 0.3), vec3(-1.0, -0.4, 0.3)];
            });
            let side = lap.with(|p| {
                p.torso = [vec3(-0.5, -0.15, 1.0), vec3(-0.1, 1.0, 0.22)];
                p.head = [vec3(-0.7, -0.6, 1.0), Vec3::UP];
                p.gun = vec3(-0.62, 2.86, 0.98);
                p.aim = [vec3(0.0, -1.0, 0.1), vec3(0.0, 0.1, 1.0)];
                p.size = 0.0;
            });
            Set {
                ease: lap,
                ready: over,
                idles: [looks(lap), helmet(lap, true), stretch(lap, vec3(0.0, 0.3, 0.1))],
                act: vec![(0.0, over), (4.0, over), (6.0, dropped), (WINDUP, sunk), (13.0, ears), (24.0, ears), (36.0, side), (38.0, side.with(|p| p.size = 1.0)), (52.0, lap), (ACT, over)],
            }
        }
    }
}

impl Rig {
    pub fn new(name: &str, figure: &Figure) -> Rig {
        let down = vec3(0.0, if matches!(name, "sniper" | "mortar") { -1.15 } else { 0.0 }, 0.0);
        let hands = [&figure.left, &figure.right];
        let set = set(name);
        let mut rig = Rig { down, wrists: hands.map(|h| h.wrist), ways: hands.map(|h| [h.finger, h.palm]), clips: Vec::new() };
        let key = |p: &Pose| rig.settle(&p.key(hands, down));
        let film = |keys: &[(f32, Pose)], length: f32| play(&keys.iter().map(|(t, p)| (*t, key(p))).collect::<Vec<_>>(), length).iter().map(|k| rig.relax(k)).collect::<Vec<_>>();
        let mut clips = vec![vec![key(&set.ease)], vec![key(&set.ready)], vec![key(&gripping())]];
        clips.extend(set.idles.iter().map(|k| film(k, 1.0)));
        if !set.act.is_empty() {
            clips.push(film(&set.act, ACT));
        }
        rig.clips = clips;
        for (c, clip) in rig.clips.iter().enumerate() {
            let worst = clip.iter().enumerate().flat_map(|(i, k)| [0, 1].map(|h| (rig.stretch(k, h), i, h))).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            if worst.0 > 1.0 {
                println!("{name}: clip {c} step {} {} arm reaches {:.2} of its length", worst.1, ["left", "right"][worst.2], worst.0);
            }
        }
        for (c, clip) in rig.clips.iter().enumerate() {
            for h in 0..2 {
                let worst = clip.iter().enumerate().map(|(i, k)| (rig.bend(k, h), i)).max_by(|a, b| (a.0[0].abs() + a.0[1].abs()).total_cmp(&(b.0[0].abs() + b.0[1].abs()))).unwrap();
                if worst.0[0].abs() > 60.0 || worst.0[1].abs() > 45.0 {
                    println!("{name}: clip {c} step {} {} wrist bends {:.0} and {:.0} degrees", worst.1, ["left", "right"][h], worst.0[0], worst.0[1]);
                }
            }
        }
        rig
    }

    fn strain(&self, key: &Key, hand: usize) -> f32 {
        let (bones, far) = self.frame(key);
        let [flex, side] = self.bend(key, hand);
        let over = |a: f32, limit: f32, soft: f32| ((a - limit).max(0.0) / soft).powi(2);
        let up = self.down * -1.0;
        let back = back(key.torso);
        let home = |p: Vec3| back.rotate(p + up - WAIST - key.drop) + WAIST;
        let elbow = home(bones[4 + hand * 3].apply(SHOULDER[hand] + self.down + BEND[hand][0].normalize() * UPPER));
        let wrist = home(bones[5 + hand * 3].apply(self.wrists[hand]));
        let body = |p: Vec3| if p.y > 3.85 { 0.0 } else { over(1.0, (vec3(p.x / 0.6, 0.0, (p.z - 0.04) / 0.5)).length(), 0.12) };
        let outward = if hand == 0 { elbow.x } else { -elbow.x };
        over(flex.abs(), 30.0, 10.0) + over(side.abs(), 12.0, 8.0) + body(elbow) + body(elbow.lerp(wrist, 0.5)) + body(wrist) + over(elbow.y, 3.35, 0.12) + over(0.35, outward, 0.1) + over(far[hand], 0.97, 0.01)
    }

    fn settle(&self, key: &Key) -> Key {
        let mut out = *key;
        for hand in 0..2 {
            let bones = self.frame(key).0;
            let from = bones[1].apply(SHOULDER[hand] + self.down);
            let way = back(key.torso).rotate(bones[5 + hand * 3].apply(self.wrists[hand]) - from).normalize();
            let hint = key.elbows[hand];
            let hint = (hint - way * hint.dot(way)).normalize();
            let across = way.cross(hint);
            let mut best = f32::MAX;
            for step in -30..=30 {
                let a = step as f32 * 4.0;
                let mut tried = *key;
                tried.elbows[hand] = hint * a.to_radians().cos() + across * a.to_radians().sin();
                let cost = self.strain(&tried, hand) + (a / 45.0).powi(2);
                if cost < best {
                    (best, out.elbows[hand]) = (cost, tried.elbows[hand]);
                }
            }
        }
        out
    }

    fn relax(&self, key: &Key) -> Key {
        let mut out = *key;
        for hand in 0..2 {
            let (hold, shift) = key.hands[hand];
            if hold.w.abs() > 0.99999 && shift.length() < 1e-5 {
                continue;
            }
            let [flex, side] = self.bend(key, hand);
            let [f, p] = self.ways[hand].map(|v| v.normalize());
            let p = (p - f * p.dot(f)).normalize();
            let t = f.cross(p);
            let to = |flex: f32, side: f32| {
                let (flex, side) = (flex.to_radians(), side.to_radians());
                (f * flex.cos() + p * flex.sin()) * side.cos() + t * side.sin()
            };
            let (from, now) = (to(flex.clamp(-50.0, 50.0), side.clamp(-22.0, 22.0)), to(flex, side));
            let axis = from.cross(now);
            let turn = Quat { x: axis.x, y: axis.y, z: axis.z, w: 1.0 + from.dot(now).max(-0.999) }.normalize();
            let arm = self.wrists[hand] - self.down - GRIP;
            let held = hold * turn;
            out.hands[hand] = (held, shift + hold.rotate(arm) - held.rotate(arm));
        }
        out
    }

    fn bend(&self, key: &Key, hand: usize) -> [f32; 2] {
        let bones = self.frame(key).0;
        let b = BEND[hand][1].normalize();
        let fore = bones[4 + hand * 3].turn.rotate(b);
        let [f, p] = self.ways[hand].map(|v| bones[5 + hand * 3].turn.rotate(v.normalize()));
        let t = f.cross(p);
        [fore.dot(p).atan2(fore.dot(f)).to_degrees(), fore.dot(t).clamp(-1.0, 1.0).asin().to_degrees()]
    }

    fn frame(&self, key: &Key) -> ([Bone; 10], [f32; 2]) {
        let waist = WAIST + self.down;
        let torso = Bone::about(key.torso, waist, waist + key.drop);
        let neck = NECK + self.down;
        let grip = GRIP + self.down;
        let turn = key.torso * key.gun;
        let at = torso.apply(waist + key.at);
        let gun = Bone { turn, shift: at - turn.rotate(grip) * key.size, size: key.size };
        let mut bones = [torso; 10];
        bones[0] = Bone { turn: Quat::IDENTITY, shift: Vec3::ZERO, size: 1.0 };
        bones[2] = Bone::about(key.torso * key.head, neck, torso.apply(neck));
        bones[9] = gun;
        let mut far = [0.0; 2];
        for i in 0..2 {
            let (hold, shift) = key.hands[i];
            let hand = Bone { turn: turn * hold, shift: at + turn.rotate(shift - hold.rotate(grip)), size: 1.0 };
            let shoulder = SHOULDER[i] + self.down;
            let (from, wrist) = (torso.apply(shoulder), hand.apply(self.wrists[i]));
            let way = wrist - from;
            far[i] = way.length() / (UPPER + LOWER);
            let long = way.length().clamp(0.1, UPPER + LOWER - 0.002);
            let along = way.normalize();
            let pole = key.torso.rotate(key.elbows[i]);
            let out = (pole - along * pole.dot(along)).normalize();
            let near = (long * long + UPPER * UPPER - LOWER * LOWER) / (2.0 * long);
            let high = (UPPER * UPPER - near * near).max(0.0).sqrt();
            let elbow = from + along * near + out * high;
            let [a, b] = BEND[i].map(|v| v.normalize());
            let joint = shoulder + a * UPPER;
            let was = a.cross(b);
            let now = (elbow - from).cross(wrist - elbow);
            bones[3 + i * 3] = Bone::about(facing(elbow - from, now) * back(facing(a, was)), shoulder, from);
            bones[4 + i * 3] = Bone::about(facing(wrist - elbow, now) * back(facing(b, was)), joint, elbow);
            bones[5 + i * 3] = hand;
        }
        (bones, far)
    }

    fn stretch(&self, key: &Key, hand: usize) -> f32 {
        self.frame(key).1[hand]
    }

    pub fn ready(&self) -> [Bone; 10] {
        self.frame(&self.clips[1][0]).0
    }

    pub fn skull(&self) -> Vec3 {
        self.ready()[2].apply(vec3(0.0, 4.16, 0.15) + self.down)
    }

    pub fn down(&self) -> f32 {
        -self.down.y
    }

    pub fn pack(&self) -> Vec<f32> {
        let mut out = Vec::new();
        let mut row = |v: Vec3, w: f32| out.extend([v.x, v.y, v.z, w]);
        row(WAIST + self.down, self.clips.len() as f32);
        row(NECK + self.down, 0.0);
        row(GRIP + self.down, 0.0);
        for i in 0..2 {
            row(SHOULDER[i] + self.down, 0.0);
            row(self.wrists[i], 0.0);
            let [a, b] = BEND[i].map(|v| v.normalize());
            row(SHOULDER[i] + self.down + a * UPPER, 0.0);
            for q in [back(facing(a, a.cross(b))), back(facing(b, a.cross(b)))] {
                row(vec3(q.x, q.y, q.z), q.w);
            }
        }
        for k in self.clips.iter().flatten() {
            k.pack(&mut out);
        }
        out
    }
}
