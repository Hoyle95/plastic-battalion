use crate::battle::Battle;
use crate::camera::Camera;
use crate::window::Input;
use kit::math::vec3;
use sim::{Act, FALLEN, ONE, Order};

const DRAG: f32 = 0.008;
const REACH: f32 = 2.6;
const MARKER: f32 = 0.7;

#[derive(Default)]
pub struct Command {
    press: Option<[f32; 2]>,
    mouse: [f32; 2],
    groups: [Vec<u16>; 9],
    marker: Option<([f32; 2], f32, bool)>,
}

impl Command {
    pub fn forget(&mut self) {
        *self = Command { mouse: self.mouse, ..Default::default() };
    }

    pub fn area(&self, aspect: f32) -> Option<([f32; 2], [f32; 2])> {
        let (a, b) = (self.press?, self.mouse);
        let far = ((a[0] - b[0]).abs() * aspect).max((a[1] - b[1]).abs()) > DRAG;
        far.then_some(([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]))
    }

    pub fn marker(&self) -> ([f32; 2], f32, bool) {
        self.marker.map_or(([0.0; 2], 1.0, false), |(at, age, hunt)| (at, age / MARKER, hunt))
    }

    pub fn update(&mut self, input: &Input, camera: &Camera, aspect: f32, battle: &mut Battle, dt: f32) {
        if let Some((_, age, _)) = &mut self.marker {
            *age += dt;
            if *age >= MARKER {
                self.marker = None;
            }
        }
        if let Some(at) = input.mouse {
            self.mouse = at;
        }
        if let Some((at, clicks)) = input.press {
            self.press = Some(at);
            if clicks == 2 && !input.shift {
                self.press = None;
                self.alike(at, camera, aspect, battle);
            }
        }
        if let Some(at) = input.release {
            self.mouse = at;
            if self.press.is_some() {
                match self.area(aspect) {
                    Some((low, high)) => {
                        let inside = |p: [f32; 3]| (0..2).all(|i| p[i] >= low[i] && p[i] <= high[i]);
                        let found = Self::seen(camera, aspect, battle, inside);
                        battle.choose(&found, input.shift);
                    }
                    None => match self.under(battle.side, at, camera, aspect, battle) {
                        Some(u) if input.shift && battle.chosen(u) => battle.drop(u),
                        Some(u) => battle.choose(&[u], input.shift),
                        None if !input.shift => battle.choose(&[], false),
                        None => {}
                    },
                }
            }
            self.press = None;
        }
        if input.everyone {
            let all: Vec<u16> = (0..battle.units.len()).filter(|&i| battle.units[i].army & 127 == battle.side && battle.units[i].figure != FALLEN).map(|i| i as u16).collect();
            battle.choose(&all, false);
        }
        if let Some((n, save)) = input.group {
            if save {
                self.groups[n] = battle.picked();
            } else if !self.groups[n].is_empty() {
                battle.choose(&self.groups[n], input.shift);
            }
        }
        if input.halt {
            battle.order(Order { army: battle.side, units: battle.picked(), act: Act::Halt });
        }
        if let Some(at) = input.send
            && battle.count() > 0
            && let Some(ground) = camera.ground(at, aspect)
        {
            let foe = self.under(1 - battle.side, at, camera, aspect, battle);
            let [x, z] = foe.map_or(ground, |u| battle.place(u as usize));
            let hunt = foe.is_some() || input.hunt;
            let fixed = |v: f32| (v * ONE as f32) as i32;
            battle.order(Order { army: battle.side, units: battle.picked(), act: if hunt { Act::Hunt { x: fixed(x), z: fixed(z) } } else { Act::March { x: fixed(x), z: fixed(z) } } });
            self.marker = Some(([x, z], 0.0, hunt));
        }
    }

    fn seen(camera: &Camera, aspect: f32, battle: &Battle, inside: impl Fn([f32; 3]) -> bool) -> Vec<u16> {
        let mine = |i: &usize| battle.units[*i].army & 127 == battle.side && battle.units[*i].figure != FALLEN;
        let shown = |i: &usize| {
            let [x, z] = battle.place(*i);
            camera.project(vec3(x, 2.2, z), aspect).is_some_and(&inside)
        };
        (0..battle.units.len()).filter(mine).filter(shown).map(|i| i as u16).collect()
    }

    fn under(&self, army: u8, at: [f32; 2], camera: &Camera, aspect: f32, battle: &Battle) -> Option<u16> {
        let mut best = None;
        let mut least = f32::MAX;
        for (i, u) in battle.units.iter().enumerate() {
            if u.army & 127 != army || u.figure == FALLEN {
                continue;
            }
            let [x, z] = battle.place(i);
            let Some(p) = camera.project(vec3(x, 2.2, z), aspect) else { continue };
            let gap = ((p[0] - at[0]) * aspect).hypot(p[1] - at[1]);
            let reach = (REACH / p[2]).max(0.012);
            let score = gap + p[2] * 1e-5;
            if gap < reach && score < least {
                least = score;
                best = Some(i as u16);
            }
        }
        best
    }

    fn alike(&self, at: [f32; 2], camera: &Camera, aspect: f32, battle: &mut Battle) {
        let Some(u) = self.under(battle.side, at, camera, aspect, battle) else { return };
        let figure = battle.units[u as usize].figure & 15;
        let mut found = Self::seen(camera, aspect, battle, |p| (0..2).all(|i| (0.0..=1.0).contains(&p[i])));
        found.retain(|&i| battle.units[i as usize].figure & 15 == figure);
        battle.choose(&found, false);
    }
}
