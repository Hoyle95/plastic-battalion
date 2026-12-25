use crate::battle::Battle;
use crate::bricks::Bricks;
use crate::colors::blend;
use crate::scene::{ARM, BLOB, GOO, HATCH, HOSE, Instance, MIXED, NOZZLE, POOL, PUFF, RIM, TORCH, VAT_WIDE, brim, tall};
use kit::math::{Quat, Vec3, vec3};
use sim::{ARMIES, Flow, LOAD, Make, ONE, SITE, Site, TANK};
use std::f32::consts::PI;

const MOUNT: Vec3 = vec3(0.0, 3.25, 0.75);
const REST: Vec3 = vec3(0.0, 3.5, -1.5);
const BED: Vec3 = vec3(0.0, 1.3, -1.4);
const HINGE: Vec3 = vec3(0.0, 1.97, 1.36);
const ROOT: Vec3 = vec3(0.0, 1.72, 2.3);
const FLAMES: usize = 16;
const DEEP: f32 = 0.9;
const LONGEST: usize = 30;
const JOINT: f32 = 0.34;
const GAP: f32 = 2.3;
const RUSH: f32 = 4.6;
const LUMP: f32 = 0.72;
const TRACE: usize = 32;
const LAST: u32 = 0x400;
const FIRST: u32 = 0x800;
const STREAM: usize = 40;
const BRICKS: usize = 14;
const SPLATS: usize = 400;
pub const COLORS: [Vec3; 5] = [vec3(0.62, 0.03, 0.02), vec3(0.02, 0.14, 0.5), vec3(0.8, 0.42, 0.02), vec3(0.75, 0.72, 0.62), vec3(0.03, 0.3, 0.09)];

struct Hose {
    unit: u16,
    tip: Vec3,
    way: Vec3,
    pull: f32,
    push: f32,
    since: f32,
    level: f32,
    open: f32,
    aim: Vec3,
    heat: f32,
    mixed: bool,
    goo: Vec3,
}

struct Splat {
    at: Vec3,
    size: f32,
    age: f32,
    tint: Vec3,
}

#[derive(Default)]
pub struct Hoses {
    list: Vec<Hose>,
    splats: Vec<Splat>,
    clock: f32,
}

pub fn odd(n: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    h = (h ^ h >> 15).wrapping_mul(0x85EB_CA6B);
    h = (h ^ h >> 13).wrapping_mul(0xC2B2_AE35);
    (h ^ h >> 16) as f32 / u32::MAX as f32
}

pub fn toward(way: Vec3) -> Quat {
    let axis = Vec3::UP.cross(way);
    if axis.length() < 1e-4 {
        return Quat::axis_angle(vec3(1.0, 0.0, 0.0), if way.y > 0.0 { 0.0 } else { PI });
    }
    Quat::axis_angle(axis.normalize(), way.y.clamp(-1.0, 1.0).acos())
}

fn between(a: Vec3, b: Vec3) -> Quat {
    let axis = a.cross(b);
    if axis.length() < 1e-4 { Quat::axis_angle(Vec3::UP, 0.0) } else { Quat::axis_angle(axis.normalize(), a.dot(b).clamp(-1.0, 1.0).acos()) }
}

fn lump(along: f32, clock: f32, seed: u32) -> f32 {
    let u = (along - clock * RUSH) / GAP;
    let size = 0.55 + 0.45 * odd(seed ^ u.floor() as i32 as u32);
    let away = (u - u.floor() - 0.5).abs() * GAP / LUMP;
    if away < 1.0 { size * (away * PI * 0.5).cos().powi(2) } else { 0.0 }
}

fn real(p: [i32; 2]) -> Vec3 {
    vec3(p[0] as f32 / ONE as f32, 0.0, p[1] as f32 / ONE as f32)
}

fn wall(site: &Site, from: Vec3, inward: f32) -> Vec3 {
    let (at, half) = (real(site.at), real(site.make.plan().half));
    let reach = vec3((half.x - inward).max(0.0), 0.0, (half.z - inward).max(0.0));
    at + vec3((from.x - at.x).clamp(-reach.x, reach.x), 0.0, (from.z - at.z).clamp(-reach.z, reach.z))
}

impl Hoses {
    pub fn clear(&mut self) {
        self.list.clear();
        self.splats.clear();
    }

    pub fn tip(&self, unit: u16) -> Option<Vec3> {
        self.list.iter().find(|h| h.unit == unit).map(|h| h.tip)
    }

    pub fn draw(&mut self, battle: &Battle, tints: [Vec3; ARMIES], dt: f32, bricks: &Bricks, out: &mut Vec<Instance>) {
        self.clock = (self.clock + dt) % 600.0;
        let clock = self.clock;
        let board = &battle.board;
        self.list.retain(|h| board.hoses.iter().any(|b| b.unit == h.unit));
        for state in &board.hoses {
            let Some(u) = battle.units.get(state.unit as usize) else { continue };
            let [x, z] = battle.place(state.unit as usize);
            let base = vec3(x, 0.0, z);
            let t = battle.blend();
            let look = [0, 1].map(|i| u.facing_from[i] as f32 + (u.facing_to[i] - u.facing_from[i]) as f32 * t);
            let turn = Quat::axis_angle(Vec3::UP, look[0].atan2(look[1]));
            let mount = base + turn.rotate(MOUNT);
            let tint = tints[(u.army & 127) as usize];
            let id = state.unit as u32;
            let sway = (clock * 2.6 + id as f32).sin();
            let along = |p: Vec3| {
                let d = vec3(p.x - base.x, 0.0, p.z - base.z);
                if d.length() > 0.01 { d.normalize() } else { turn.rotate(vec3(0.0, 0.0, 1.0)) }
            };
            let site = |n: u16| board.sites.get(n as usize);
            let mut goal = (base + turn.rotate(REST), turn.rotate(vec3(0.0, -0.45, -0.9)).normalize());
            let mut target = None;
            let mut suck = false;
            let mut flame: Option<Vec3> = None;
            let mut melting = [None; 3];
            let mut puddle = None;
            match state.flow {
                Some(Flow::Pile(n)) if board.piles.get(n as usize).is_some_and(|p| p.scrap) => {
                    let pile = &board.piles[n as usize];
                    let way = along(real(pile.at));
                    let at = real(pile.at) - way * ((pile.amount as f32).sqrt() * 0.35).min(4.5);
                    let out = ((at - base).length() - 1.8).clamp(2.2, 5.0);
                    let side = vec3(way.z, 0.0, -way.x);
                    goal = (base + way * out + side * (sway * 0.9) + vec3(0.0, 0.9, 0.0), (way + vec3(0.0, -1.2, 0.0)).normalize());
                    target = Some(at + side * (sway * 1.2));
                    suck = true;
                }
                Some(Flow::Pile(n)) if (n as usize) < board.piles.len() => {
                    let pile = &board.piles[n as usize];
                    let at = real(pile.at);
                    melting = bricks.near(n as usize, pile.prize, pile.amount as f32 / pile.full as f32, base - at).map(|b| b.map(|(p, tint)| (p + at, tint)));
                    if let Some((brick, tint)) = melting[0] {
                        let way = along(brick);
                        let side = vec3(way.z, 0.0, -way.x);
                        let out = ((brick - base).length() - 3.0).clamp(2.2, 5.0);
                        let height = (brick.y + 2.6).clamp(3.2, 5.0) + sway * 0.2;
                        goal = (base + way * out + side * (sway * 0.5) + vec3(0.0, height, 0.0), (way + vec3(0.0, -0.75, 0.0)).normalize());
                        (target, flame, suck) = (Some(brick), Some(brick), true);
                        puddle = Some(tint);
                    }
                }
                Some(Flow::Burn(prey)) if prey & SITE == 0 && (prey as usize) < battle.units.len() => {
                    let [x, z] = battle.place(prey as usize);
                    flame = Some(vec3(x, 2.4, z));
                }
                Some(Flow::Burn(prey)) if site(prey & !SITE).is_some() => {
                    let s = site(prey & !SITE).unwrap();
                    let left = 1.0 - s.melted as f32 / s.most() as f32;
                    flame = Some(wall(s, base, 0.4) + vec3(0.0, (tall(s.make, s.level) * left * 0.6).clamp(0.4, 2.6), 0.0));
                    puddle = Some(tints[s.army as usize]);
                }
                Some(Flow::Fill(n) | Flow::Empty(n)) if site(n).is_some_and(|s| s.make == Make::Depot && s.ready()) => {
                    let s = site(n).unwrap();
                    suck = matches!(state.flow, Some(Flow::Fill(_)));
                    let real = |v: i32| v as f32 / ONE as f32;
                    let middle = vec3(real(s.at[0]), 0.0, real(s.at[1]));
                    let way = (middle - vec3(base.x, 0.0, base.z)).normalize();
                    let side = vec3(way.z, 0.0, -way.x);
                    let level = brim(board.plastic[s.army as usize] as f32);
                    let over = middle - way * (VAT_WIDE - if suck { 1.0 } else { 0.7 }) + side * (sway * 0.3);
                    let tip = over + vec3(0.0, if suck { level + 0.15 } else { RIM + 0.35 }, 0.0);
                    goal = (tip, (way * 0.25 + vec3(0.0, -1.0, 0.0)).normalize());
                    target = Some(over + way * 0.3 + vec3(0.0, level, 0.0));
                }
                Some(Flow::Fill(n)) if site(n).is_some() => {
                    let point = wall(site(n).unwrap(), base, 0.4);
                    let way = along(point);
                    goal = (point - way * 1.5 + vec3(0.0, 1.8 + sway * 0.15, 0.0), way);
                    target = Some(point);
                    suck = true;
                }
                Some(Flow::Build(n) | Flow::Empty(n)) if site(n).is_some() => {
                    let s = site(n).unwrap();
                    let ticks = s.make.plan().ticks;
                    let top = if s.built < ticks { tall(s.make, s.level) * s.built as f32 / ticks as f32 } else { 2.0 };
                    let point = wall(s, base, 0.9);
                    let way = along(point);
                    let side = vec3(way.z, 0.0, -way.x);
                    let far = (point - base).length();
                    let out = (far * 0.45).clamp(1.6, 3.4);
                    let point = point + side * (sway * 2.0) + vec3(0.0, top.min(7.0) + 0.3, 0.0);
                    let tip = base + way * out + side * (sway * 0.5) + vec3(0.0, 4.4 + top.min(5.0) * 0.25, 0.0);
                    goal = (tip, (point - tip + vec3(0.0, 1.6, 0.0)).normalize());
                    target = Some(point);
                }
                _ => {}
            }
            let at = self.list.iter().position(|h| h.unit == state.unit).unwrap_or_else(|| {
                self.list.push(Hose { unit: state.unit, tip: goal.0, way: goal.1, pull: 0.0, push: 0.0, since: 0.0, level: 0.0, open: 0.0, aim: turn.rotate(vec3(0.0, 0.0, 1.0)), heat: 0.0, mixed: state.work.is_none(), goo: tint * 1.9 });
                self.list.len() - 1
            });
            let h = &mut self.list[at];
            let ease = 1.0 - (-dt * 7.0).exp();
            h.tip = h.tip.lerp(goal.0, ease);
            h.way = h.way.lerp(goal.1, ease).normalize();
            let near = (h.tip - goal.0).length() < 1.2;
            let on = |yes: bool| if yes && target.is_some() && near { 1.0 } else { 0.0 };
            h.pull += (on(suck) - h.pull) * (1.0 - (-dt * 9.0).exp());
            h.push += (on(!suck) - h.push) * (1.0 - (-dt * 9.0).exp());

            let buzz = (h.pull + h.push) * 0.05;
            let shake = vec3((clock * 71.0 + id as f32).sin(), (clock * 83.0).sin(), (clock * 67.0).cos()) * buzz;
            let tip = h.tip + shake;
            let bend = ((tip - mount).length() * 0.45).clamp(0.8, 3.0);
            let (a, b, c, d) = (mount, mount + vec3(0.0, bend, 0.0), tip - h.way * bend, tip - h.way * 0.45);
            let curve = |t: f32| {
                let s = 1.0 - t;
                a * (s * s * s) + b * (3.0 * s * s * t) + c * (3.0 * s * t * t) + d * (t * t * t)
            };
            let mut trace = [0.0; TRACE + 1];
            for i in 1..=TRACE {
                trace[i] = trace[i - 1] + (curve(i as f32 / TRACE as f32) - curve((i - 1) as f32 / TRACE as f32)).length();
            }
            let length = trace[TRACE].max(0.01);
            let count = ((length / JOINT).ceil() as usize).clamp(6, LONGEST);
            let rubber = tint * 0.55;
            let goo_tint = tint * 1.9 + vec3(0.02, 0.03, 0.01);
            match state.flow {
                Some(Flow::Pile(n)) if !board.piles[n as usize].scrap => h.mixed = true,
                Some(Flow::Pile(n)) => (h.mixed, h.goo) = (false, h.goo.lerp(blend(board.piles[n as usize].mix, tints) * 1.4, ease)),
                Some(Flow::Fill(_)) => (h.mixed, h.goo) = (false, h.goo.lerp(goo_tint, ease)),
                _ => {}
            }
            let full = state.load as f32 / if state.work.is_some() { TANK } else { LOAD } as f32;
            h.level += (full.min(1.0) - h.level) * (1.0 - (-dt * 3.5).exp());
            if h.level > 0.015 {
                let busy = h.pull + h.push;
                let tilt = Quat::axis_angle(vec3(1.0, 0.0, 0.0), (clock * 5.3 + id as f32).sin() * 0.025 * busy) * Quat::axis_angle(vec3(0.0, 0.0, 1.0), (clock * 4.1).sin() * 0.025 * busy);
                let surface = BED + vec3(0.0, h.level * DEEP, 0.0);
                let kind = if h.mixed { MIXED } else { GOO };
                out.push(Instance { position: base + turn.rotate(surface), scale: 1.0, rotation: (turn * tilt).normalize(), tint: h.goo, kind });
                for k in 0..5u32 {
                    let run = clock * 1.3 + k as f32 * 0.37;
                    let (turned, part) = (run.floor() as u32, run.fract());
                    let seed = id * 389 + k * 53 + turned * 23;
                    let spot = vec3((odd(seed) - 0.5) * 1.5, 0.02, (odd(seed + 1) - 0.5) * 1.8);
                    let scale = (PI * part).sin() * (0.14 + 0.14 * odd(seed + 2)) * busy.min(1.0);
                    let tint = if h.mixed { COLORS[seed as usize % 5] } else { h.goo };
                    if scale > 0.02 {
                        out.push(Instance { position: base + turn.rotate(surface + spot), scale, rotation: turn, tint, kind: BLOB });
                    }
                }
            }
            let (mixed, squirt) = (h.mixed, h.goo);
            let spray = |seed: u32| if mixed { COLORS[seed as usize % 5] } else { squirt };
            let across = vec3(h.way.z, 0.0, -h.way.x);
            let node = |i: usize| {
                let far = length * i as f32 / count as f32;
                let k = trace.iter().rposition(|t| *t <= far).unwrap_or(0).min(TRACE - 1);
                let part = (far - trace[k]) / (trace[k + 1] - trace[k]).max(1e-4);
                let full = h.pull * lump(length - far, clock, id * 41) + h.push * lump(far, clock, id * 41);
                let slack = (PI * i as f32 / count as f32).sin();
                let ripple = (far * 1.5 - clock * 5.0).sin() * 0.05 * (h.pull + h.push);
                (curve((k as f32 + part) / TRACE as f32) + (vec3(0.0, 0.12 * full, 0.0) + across * ripple) * slack, full)
            };
            let mut turned = Quat::axis_angle(Vec3::UP, 0.0);
            let mut facing = Vec3::UP;
            for i in 0..=count {
                let (p, full) = node(i);
                let way = (node((i + 1).min(count)).0 - node(i.saturating_sub(1)).0).normalize();
                turned = (between(facing, way) * turned).normalize();
                facing = way;
                let ends = if i == 0 { FIRST } else if i == count { LAST } else { 0 };
                let thin = 1.0 - 0.08 * h.pull;
                out.push(Instance { position: p, scale: thin + 0.95 * full, rotation: turned, tint: rubber.lerp(spray(id), 0.3 * full), kind: HOSE | ends });
            }
            let throb = 1.0 + (h.pull + h.push) * 0.12 * (clock * 22.0).sin();
            out.push(Instance { position: tip, scale: throb, rotation: toward(h.way), tint, kind: NOZZLE });

            let burning = flame.is_some();
            h.open = (h.open + if burning { dt * 2.2 } else { -dt * 1.5 }).clamp(0.0, 1.0);
            h.heat += (if burning && h.open >= 1.0 { 1.0 } else { 0.0 } - h.heat) * (1.0 - (-dt * 10.0).exp());
            let soft = |a: f32, b: f32| {
                let t = ((h.open - a) / (b - a)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let side = |angle: f32| Quat::axis_angle(vec3(1.0, 0.0, 0.0), angle);
            out.push(Instance { position: base + turn.rotate(HINGE), scale: 1.0, rotation: turn * side(-1.35 * soft(0.0, 0.45)), tint, kind: HATCH });
            if h.open > 0.02 {
                let ahead = turn.rotate(vec3(0.0, 0.0, 1.0));
                if let Some(t) = flame {
                    h.aim = h.aim.lerp(along(t), ease).normalize();
                }
                let way = ahead.lerp(h.aim, soft(0.4, 1.0)).normalize();
                let facing = Quat::axis_angle(Vec3::UP, way.x.atan2(way.z));
                let root = base + turn.rotate(ROOT) + vec3(0.0, 0.26 * soft(0.2, 0.5), 0.0);
                let low = facing * side(-1.52 + 1.2 * soft(0.25, 0.85));
                let elbow = root + low.rotate(Vec3::UP);
                let high = facing * side(1.5 - 0.1 * soft(0.4, 1.0) + 0.04 * sway * h.heat);
                let wrist = elbow + high.rotate(Vec3::UP);
                let metal = tint * 0.7;
                out.push(Instance { position: root, scale: 1.0, rotation: low, tint: metal, kind: ARM });
                out.push(Instance { position: elbow, scale: 1.0, rotation: high, tint: metal, kind: ARM });
                let rest = high.rotate(Vec3::UP);
                let hit = flame.map_or(wrist + rest * 2.0, |t| t - h.aim * 0.3 + vec3(0.0, 0.2 * sway, 0.0));
                let point = rest.lerp((hit - wrist).normalize(), soft(0.7, 1.0)).normalize();
                out.push(Instance { position: wrist, scale: 1.0, rotation: toward(point), tint: metal, kind: TORCH });
                if h.heat > 0.05 {
                    let mouth = wrist + point * 0.55;
                    let long = (hit - mouth).length().clamp(0.8, 9.0) * 1.1;
                    for k in 0..FLAMES as u32 {
                        let run = clock * 4.6 + k as f32 / FLAMES as f32;
                        let (turned, part) = (run.floor() as u32, run.fract());
                        let seed = id * 571 + k * 97 + turned * 31;
                        let wild = vec3(odd(seed) - 0.5, odd(seed + 1) - 0.3, odd(seed + 2) - 0.5) * (part * 0.55);
                        let color = if part < 0.2 { vec3(0.5, 1.3, 4.5).lerp(vec3(4.5, 2.6, 0.5), part * 5.0) } else { vec3(4.5, 2.6, 0.5).lerp(vec3(3.2, 0.4, 0.02), (part - 0.2) * 1.25) };
                        let scale = (0.17 + 0.5 * part) * (1.0 - part.powi(4)) * h.heat;
                        let spin = Quat::axis_angle(vec3(odd(seed + 3), 1.0, 0.3).normalize(), run * 5.0);
                        out.push(Instance { position: mouth + point * (long * part) + wild, scale, rotation: spin, tint: color, kind: if part < 0.35 { BLOB } else { PUFF } });
                    }
                    for k in 0..12u32 {
                        let run = clock * 2.3 + k as f32 / 12.0;
                        let (turned, part) = (run.floor() as u32, run.fract());
                        let seed = id * 613 + k * 59 + turned * 37;
                        let across = vec3(h.aim.z, 0.0, -h.aim.x) * ((odd(seed) - 0.5) * 2.6 * (1.0 - part * 0.4));
                        let rise = vec3(0.0, part * (2.0 + 1.6 * odd(seed + 1)) - 0.5, 0.0);
                        let color = vec3(4.5, 2.4, 0.4).lerp(vec3(3.4, 0.35, 0.02), part);
                        let scale = (0.5 + 0.2 * odd(seed + 2)) * (part * 7.0).min(1.0) * (1.0 - part * part) * h.heat;
                        out.push(Instance { position: hit - h.aim * 0.35 + across + rise, scale, rotation: Quat::axis_angle(Vec3::UP, run * 4.0), tint: color, kind: PUFF });
                    }
                    for k in 0..4u32 {
                        let run = clock * 0.8 + k as f32 * 0.25;
                        let part = run.fract();
                        let seed = id * 311 + k * 41 + run.floor() as u32 * 13;
                        let drift = vec3((odd(seed) - 0.5) * 1.6, 0.6 + part * 4.5, (odd(seed + 1) - 0.5) * 1.6);
                        let scale = (0.35 + 0.5 * part) * (part * 6.0).min(1.0) * (1.0 - part * part) * h.heat;
                        out.push(Instance { position: hit + drift, scale, rotation: Quat::axis_angle(Vec3::UP, run * 2.0), tint: vec3(0.32, 0.3, 0.28), kind: PUFF });
                    }
                    if let Some(tint) = puddle {
                        for k in 0..3u32 {
                            let place = vec3(hit.x, 0.0, hit.z) - h.aim * (k as f32 * 0.35) + vec3(odd(id + k * 7) - 0.5, 0.0, odd(id + k * 13) - 0.5) * 1.8;
                            out.push(Instance { position: place, scale: (0.75 + 0.12 * (clock * 2.0 + k as f32).sin()) * h.heat, rotation: Quat::axis_angle(Vec3::UP, k as f32 * 2.0), tint: tint * 1.3, kind: POOL });
                        }
                    }
                }
            }

            let Some(target) = target else { continue };
            let mouth = tip + h.way * 0.45;
            if suck && h.pull > 0.4 {
                let goo = matches!(state.flow, Some(Flow::Fill(_)));
                let pool = match state.flow {
                    Some(Flow::Pile(n)) => Some(&board.piles[n as usize]).filter(|p| p.scrap),
                    _ => None,
                };
                let goo_tint = pool.map_or(goo_tint, |p| blend(p.mix, tints) * 1.4);
                let goo = goo || pool.is_some();
                for k in 0..BRICKS as u32 {
                    let run = clock * 1.9 + k as f32 / BRICKS as f32;
                    let (turned, part) = (run.floor() as u32, run.fract());
                    let seed = id * 977 + k * 131 + turned * 17;
                    let (r, s, v) = (odd(seed) - 0.5, odd(seed + 1), odd(seed + 2) - 0.5);
                    let spread = if goo { 1.1 } else { 0.7 };
                    let flat = vec3(mouth.x - target.x, 0.0, mouth.z - target.z).normalize();
                    let brick = melting[k as usize % 3].or(melting[0]);
                    let from = brick.map_or(target, |b| b.0) + vec3(r * spread, if pool.is_some() { 0.15 } else if goo { 0.5 + s * 2.6 } else { 0.3 * s }, v * spread) + flat * if goo { 0.2 } else { 0.3 };
                    let pull = part * part * (3.0 - 2.0 * part);
                    let swirl = vec3((run * 9.0).sin(), (run * 9.0).cos(), 0.0) * (0.35 * part * (1.0 - part));
                    let position = from.lerp(mouth, pull * part.sqrt()) + swirl + vec3(0.0, 1.6 * part * (1.0 - part), 0.0);
                    let shrink = 1.0 - 0.55 * pull;
                    let (size, tint) = match brick {
                        Some((_, tint)) => (0.28 + 0.16 * s, tint * (1.0 + 1.6 * (1.0 - part * 2.0).max(0.0))),
                        None => (0.2 + 0.16 * s, goo_tint),
                    };
                    out.push(Instance { position, scale: size * shrink * (part * 8.0).min(1.0), rotation: Quat::axis_angle(Vec3::UP, 0.0), tint, kind: BLOB });
                }
            }
            if !suck && h.push > 0.25 {
                h.since += dt;
                let rise = 0.8 + (target - mouth).length() * 0.12;
                for k in 0..STREAM as u32 {
                    let run = clock * 2.6 + k as f32 / STREAM as f32;
                    let (turned, part) = (run.floor() as u32, run.fract());
                    let seed = id * 733 + k * 71 + turned * 29;
                    let wild = vec3(odd(seed) - 0.5, odd(seed + 1) - 0.5, odd(seed + 2) - 0.5) * (part * part * 0.7);
                    let position = mouth.lerp(target, part) + vec3(0.0, 4.0 * rise * part * (1.0 - part), 0.0) + wild;
                    let gush = 0.8 + 0.3 * (2.0 * PI * (part * 2.5 - clock * 3.2)).sin();
                    let scale = (0.2 + 0.09 * odd(seed + 3) + 0.14 * part) * gush * h.push;
                    out.push(Instance { position, scale, rotation: Quat::axis_angle(Vec3::UP, 0.0), tint: spray(seed), kind: BLOB });
                }
                while h.since > 0.05 {
                    h.since -= 0.05;
                    if self.splats.len() < SPLATS {
                        let seed = (clock * 977.0) as u32 ^ id * 7919;
                        let (r, s) = (odd(seed) - 0.5, odd(seed + 5));
                        let across = vec3(h.way.z, 0.0, -h.way.x);
                        self.splats.push(Splat { at: target + across * (r * 2.2) + vec3(0.0, s * 0.8 - 0.4, 0.0), size: 0.3 + 0.45 * odd(seed + 9), age: 0.0, tint: spray(seed) });
                    }
                }
            }
        }
        self.splats.retain_mut(|s| {
            s.age += dt;
            let left = 1.0 - s.age / 1.1;
            let size = s.size * (s.age * 14.0).min(1.0) * left.max(0.0).sqrt();
            let sag = s.age * s.age * 1.4;
            out.push(Instance { position: vec3(s.at.x, (s.at.y - sag).max(0.1), s.at.z), scale: size, rotation: Quat::axis_angle(Vec3::UP, 0.0), tint: s.tint, kind: BLOB });
            left > 0.0
        });
    }
}
