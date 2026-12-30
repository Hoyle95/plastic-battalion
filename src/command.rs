use crate::battle::Battle;
use crate::camera::Camera;
use crate::panel::{MENU, Press, Screen};
use crate::scene::{FIXER, MEDIC, RADIO, TRUCK, WINDUP};
use crate::window::Input;
use kit::math::vec3;
use sim::{Act, FALLEN, Make, ONE, Obstacle, Order, Pile, SITE, Site};

const DRAG: f32 = 0.008;
const REACH: f32 = 2.6;
const MARKER: f32 = 0.7;
const FLASHES: f32 = 1.05;

#[derive(Default)]
pub struct Command {
    press: Option<[f32; 2]>,
    mouse: [f32; 2],
    groups: [Vec<u16>; 9],
    marker: Option<([f32; 2], f32, bool)>,
    sites: Vec<u16>,
    placing: Option<Make>,
    turn: u8,
    calling: Option<usize>,
    mapping: bool,
    assault: bool,
    sure: Option<(u16, u64)>,
    flash: Option<(u16, bool, f32)>,
}

const PATIENCE: u64 = 160;

fn fixed(v: f32) -> i32 {
    (v * ONE as f32) as i32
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

    pub fn flash(&self) -> Option<(u16, bool, f32)> {
        self.flash.map(|(target, hostile, age)| (target, hostile, (age / FLASHES * 3.0).fract()))
    }

    pub fn picked_site(&self) -> Option<u16> {
        self.sites.first().copied()
    }

    pub fn picked_sites(&self) -> &[u16] {
        &self.sites
    }

    pub fn site<'a>(&self, battle: &'a Battle) -> Option<&'a Site> {
        battle.board.sites.get(self.picked_site()? as usize)
    }

    pub fn placing(&self) -> Option<Make> {
        self.placing
    }

    pub fn calling(&self) -> Option<usize> {
        self.calling
    }

    pub fn sure(&self, battle: &Battle) -> bool {
        self.sure.is_some_and(|(n, until)| self.picked_site() == Some(n) && battle.board.now < until && self.topped(battle))
    }

    fn topped(&self, battle: &Battle) -> bool {
        self.sites.iter().filter_map(|&n| battle.board.sites.get(n as usize)).any(|s| s.topped() && s.guard.is_some() && !s.leaving && !s.doomed)
    }

    pub fn radios(&self, battle: &Battle) -> Vec<(u16, u16)> {
        let posted = |u: u16| self.sites.iter().filter_map(|&n| battle.board.sites.get(n as usize)).any(|s| s.make == Make::Tower && s.army == battle.side && s.guard == Some(u) && s.manned());
        battle.board.radios.iter().filter(|r| battle.chosen(r.unit) || posted(r.unit)).map(|r| (r.unit, r.wait)).collect()
    }

    pub fn assault(&self) -> bool {
        self.assault
    }

    pub fn fighters(battle: &Battle) -> usize {
        battle.picked().iter().filter(|&&u| !battle.truck(u as usize)).count()
    }

    fn trucks(battle: &Battle) -> Vec<u16> {
        battle.picked().into_iter().filter(|&u| battle.truck(u as usize)).collect()
    }

    pub fn duty(battle: &Battle) -> Option<sim::Duty> {
        let mut all = battle.board.hoses.iter().filter(|h| battle.chosen(h.unit)).map(|h| h.duty);
        let first = all.next()?;
        all.all(|d| d == first).then_some(first)
    }

    pub fn escape(&mut self) -> bool {
        std::mem::take(&mut self.assault) || self.calling.take().is_some() || self.placing.take().is_some() || !std::mem::take(&mut self.sites).is_empty()
    }

    pub fn ghost(&self, camera: &Camera, aspect: f32, battle: &Battle, scenery: &[Obstacle]) -> Option<(Make, u8, [f32; 2], bool)> {
        let make = self.placing?;
        let at = camera.ground(self.mouse, aspect)?.map(f32::round);
        let foes = battle.units.iter().filter(|u| u.figure != FALLEN && battle.foe(u.army)).map(|u| u.to.map(fixed));
        let good = battle.board.sites.iter().filter(|s| s.army == battle.side && s.unfinished()).count() < sim::OPEN && sim::fits(scenery, &battle.board, foes, battle.side, make, self.turn, at.map(fixed));
        Some((make, self.turn, at, good))
    }

    fn building(&self, at: [f32; 2], camera: &Camera, aspect: f32, battle: &Battle) -> Option<u16> {
        [12.0, 10.0, 8.0, 6.0, 4.0, 2.0, 0.0].into_iter().find_map(|height| {
            let p = camera.level(at, aspect, height)?.map(fixed);
            let over = |s: &Site| {
                let half = s.half();
                s.alive() && crate::scene::tall(s.make, s.level) > height && (p[0] - s.at[0]).abs() < half[0] && (p[1] - s.at[1]).abs() < half[1]
            };
            battle.board.sites.iter().position(over).map(|n| n as u16)
        })
    }

    fn manage(&mut self, input: &mut Input, screen: &mut Screen, size: (u32, u32), camera: &mut Camera, battle: &mut Battle, scenery: &[Obstacle]) {
        let aspect = size.0 as f32 / size.1 as f32;
        if !battle.based {
            return;
        }
        self.sites.retain(|&n| battle.board.sites.get(n as usize).is_some_and(|s| s.alive() && s.army == battle.side));
        self.groups.iter_mut().for_each(|g| g.retain(|&u| battle.units.get(u as usize).is_some_and(|u| u.figure != FALLEN)));
        if let Some(n) = input.menu {
            let make = MENU[n].0;
            if battle.board.tier[battle.side as usize] < make.tier() {
                return;
            }
            self.placing = if self.placing == Some(make) { None } else { Some(make) };
        }
        if input.rotate && self.placing.is_some() {
            self.turn = (self.turn + 1) % 4;
        }
        let radios: Vec<u16> = self.radios(battle).into_iter().filter(|r| r.1 == 0).map(|r| r.0).collect();
        if let Some(n) = input.call {
            self.calling = if self.calling == Some(n) || radios.is_empty() { None } else { Some(n) };
            self.placing = None;
        }
        if self.placing.is_some() || radios.is_empty() {
            self.calling = None;
        }
        if let Some(what) = input.duty {
            let units = Self::trucks(battle);
            if !units.is_empty() {
                battle.order(Order { army: battle.side, units, act: Act::Duty { what: what as u8 } });
            }
        }
        for &site in self.sites.iter().filter(|_| input.upgrade) {
            battle.order(Order { army: battle.side, units: Vec::new(), act: Act::Upgrade { site } });
        }
        let asks = input.out && self.topped(battle) && !self.sure(battle);
        if asks {
            self.sure = self.picked_site().map(|n| (n, battle.board.now + PATIENCE));
        } else if input.out || input.cancel {
            self.sure = None;
        }
        for &site in self.sites.iter().filter(|_| input.out && !asks) {
            battle.order(Order { army: battle.side, units: Vec::new(), act: Act::Out { site } });
        }
        let marked = self.site(battle).is_some_and(|s| s.doomed);
        for &site in self.sites.iter().filter(|_| input.melt) {
            if battle.board.sites[site as usize].doomed != marked || !battle.board.meltable(site as usize, battle.side) {
                continue;
            }
            battle.order(Order { army: battle.side, units: Vec::new(), act: Act::Burn { target: site | SITE } });
        }
        let mut line = self.sites.clone();
        line.sort_by_key(|&n| battle.board.sites[n as usize].queue);
        if input.undo {
            line.reverse();
        }
        for n in 0..if input.shift { 5 } else { 1 } {
            let Some(&site) = line.get(n % line.len().max(1)) else { break };
            if let Some(pick) = input.train {
                battle.order(Order { army: battle.side, units: Vec::new(), act: Act::Train { site, pick: pick as u8 } });
            }
            if input.undo {
                battle.order(Order { army: battle.side, units: Vec::new(), act: Act::Cancel { site } });
            }
        }
        if let Some((at, _)) = input.press {
            self.mouse = at;
            let press = screen.press(at, size);
            match press {
                Press::Table => {
                    self.sure = None;
                    if let Some(what) = self.calling {
                        let at = camera.ground(at, aspect).map(|p| p.map(fixed)).filter(|p| battle.board.sees(battle.side, *p));
                        if let Some([x, z]) = at {
                            battle.order(Order { army: battle.side, units: radios.clone(), act: Act::Call { what: what as u8, x, z } });
                            self.calling = None;
                        }
                        input.press = None;
                    }
                    if let Some(make) = self.placing {
                        if let Some((_, turn, [x, z], true)) = self.ghost(camera, aspect, battle, scenery) {
                            battle.order(Order { army: battle.side, units: Self::trucks(battle), act: Act::Build { make: make as u8, turn, x: fixed(x), z: fixed(z) } });
                            if !input.shift {
                                self.placing = None;
                            }
                        }
                        input.press = None;
                    }
                }
                Press::Panel => {
                    if let Some(kind) = screen.kind([at[0] * size.0 as f32, at[1] * size.1 as f32]) {
                        let same = |u: &u16| crate::extras::kind(battle, *u as usize) == Some(kind);
                        let kept: Vec<u16> = battle.picked().into_iter().filter(|u| same(u) != input.shift).collect();
                        battle.choose(&kept, false);
                    }
                    input.press = None;
                }
                Press::Map(at) => {
                    camera.look(at);
                    self.mapping = true;
                    input.press = None;
                }
            }
        }
        if self.mapping {
            if let Some(at) = input.mouse
                && let Press::Map(at) = screen.press(at, size)
            {
                camera.look(at);
            }
            self.mapping = input.release.is_none();
        }
        if let Some(at) = input.send {
            if self.placing.take().is_some() {
                input.send = None;
                return;
            }
            let mut ground = camera.ground(at, aspect);
            match screen.press(at, size) {
                Press::Table => {}
                Press::Map(at) => ground = Some(at),
                _ => ground = None,
            }
            let Some([x, z]) = ground else {
                input.send = None;
                return;
            };
            if battle.count() == 0 {
                let table = matches!(screen.press(at, size), Press::Table);
                let foe = self.under(|a| battle.foe(a), at, camera, aspect, battle).filter(|_| table);
                let fort = self.building(at, camera, aspect, battle).filter(|&n| table && battle.foe(battle.board.sites[n as usize].army));
                let target = foe.or(fort.map(|n| n | SITE));
                for &site in &self.sites {
                    let s = &battle.board.sites[site as usize];
                    if !s.make.trains().is_empty() {
                        battle.order(Order { army: battle.side, units: Vec::new(), act: Act::Rally { site, x: fixed(x), z: fixed(z) } });
                        self.marker = Some(([x, z], 0.0, false));
                    } else if let Some(target) = target.filter(|_| s.manned()) {
                        battle.order(Order { army: battle.side, units: Vec::new(), act: Act::Aim { site, target } });
                        self.flash = Some((target, true, 0.0));
                    }
                }
                input.send = None;
            }
        }
    }

    pub fn watch(&mut self, input: &mut Input, screen: &mut Screen, camera: &mut Camera, size: (u32, u32)) {
        self.mapping |= input.press.is_some();
        if let Some(at) = input.mouse.or(input.press.map(|p| p.0)).filter(|_| self.mapping)
            && let Press::Map(at) = screen.press(at, size)
        {
            camera.look(at);
        }
        self.mapping &= input.release.is_none();
    }

    fn haul(&self, at: [f32; 2], camera: &Camera, aspect: f32, battle: &Battle) -> Option<u16> {
        if let Some(n) = self.building(at, camera, aspect, battle) {
            return (battle.board.sites[n as usize].army == battle.side).then_some(u16::MAX);
        }
        let p = camera.ground(at, aspect)?;
        let away = |q: &Pile| {
            let d = q.at.map(|v| v as f32 / ONE as f32);
            (d[0] - p[0]).hypot(d[1] - p[1])
        };
        let piles = battle.board.piles.iter().enumerate();
        let near = piles.filter(|(_, q)| q.amount > 0 && battle.explored(q.at) && away(q) < if q.scrap { 5.0 } else if q.prize { 10.0 } else { 7.0 });
        near.min_by(|a, b| away(a.1).total_cmp(&away(b.1))).map(|(n, _)| n as u16)
    }

    pub fn update(&mut self, input: &mut Input, screen: &mut Screen, camera: &mut Camera, size: (u32, u32), battle: &mut Battle, scenery: &[Obstacle], dt: f32) {
        self.manage(input, screen, size, camera, battle, scenery);
        let (camera, aspect) = (&*camera, size.0 as f32 / size.1 as f32);
        if let Some((_, age, _)) = &mut self.marker {
            *age += dt;
            if *age >= MARKER {
                self.marker = None;
            }
        }
        if let Some((_, _, age)) = &mut self.flash {
            *age += dt;
            if *age >= FLASHES {
                self.flash = None;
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
                        let mut found = Self::seen(camera, aspect, battle, inside);
                        if found.iter().any(|&u| !battle.truck(u as usize)) {
                            found.retain(|&u| !battle.truck(u as usize));
                        }
                        self.sites.clear();
                        battle.choose(&found, input.shift);
                    }
                    None => match self.under(|a| a == battle.side, at, camera, aspect, battle) {
                        Some(u) if input.shift && battle.chosen(u) => battle.drop(u),
                        Some(u) => {
                            battle.choose(&[u], input.shift);
                            self.sites.clear();
                        }
                        None if !input.shift => {
                            battle.choose(&[], false);
                            self.sites = self.building(at, camera, aspect, battle).filter(|&n| battle.board.sites[n as usize].army == battle.side).into_iter().collect();
                            return self.press = None;
                        }
                        None => {}
                    },
                }
            }
            self.press = None;
        }
        if input.everyone {
            let all: Vec<u16> = (0..battle.units.len()).filter(|&i| battle.units[i].army & 127 == battle.side && battle.units[i].figure != FALLEN && !battle.truck(i) && !battle.posted(i)).map(|i| i as u16).collect();
            self.sites.clear();
            battle.choose(&all, false);
        }
        if let Some((n, save)) = input.group {
            if save {
                self.groups[n] = battle.picked();
            } else if !self.groups[n].is_empty() {
                self.sites.clear();
                battle.choose(&self.groups[n], input.shift);
            }
        }
        if input.assault {
            self.assault = !self.assault;
            self.placing = None;
        }
        self.assault &= self.placing.is_none() && !input.halt && Self::fighters(battle) > 0;
        if input.halt {
            battle.order(Order { army: battle.side, units: battle.picked(), act: Act::Halt });
        }
        if let Some(at) = input.send
            && battle.count() > 0
            && let Some(ground) = match screen.press(at, size) {
                Press::Map(at) => Some(at),
                _ => camera.ground(at, aspect),
            }
        {
            let table = matches!(screen.press(at, size), Press::Table);
            let foe = self.under(|a| battle.foe(a), at, camera, aspect, battle).filter(|_| table);
            let fort = self.building(at, camera, aspect, battle).filter(|&n| table && battle.foe(battle.board.sites[n as usize].army));
            let [x, z] = match (foe, fort) {
                (Some(u), _) => battle.place(u as usize),
                (_, Some(n)) => battle.board.sites[n as usize].at.map(|v| v as f32 / ONE as f32),
                _ => ground,
            };
            let hunt = foe.is_some() || fort.is_some() || input.hunt || self.assault;
            self.assault = false;
            let mark = foe.or(fort.map(|n| n | SITE));
            let (mut trucks, mut soldiers): (Vec<u16>, Vec<u16>) = battle.picked().into_iter().partition(|&u| battle.truck(u as usize));
            let army = battle.side;
            let own = self.building(at, camera, aspect, battle).filter(|&n| table && input.hunt && battle.board.meltable(n as usize, army));
            if let Some(target) = mark.or(own.map(|n| n | SITE)).filter(|_| !trucks.is_empty()) {
                battle.order(Order { army, units: std::mem::take(&mut trucks), act: Act::Burn { target } });
            }
            let half = self.building(at, camera, aspect, battle).filter(|&n| {
                let s = &battle.board.sites[n as usize];
                table && s.army == army && s.needy()
            });
            if let Some(site) = half.filter(|_| !trucks.is_empty()) {
                battle.order(Order { army, units: std::mem::take(&mut trucks), act: Act::Work { site } });
                self.flash = Some((site | SITE, false, 0.0));
            }
            if let Some(pile) = self.haul(at, camera, aspect, battle).filter(|_| table && !trucks.is_empty()) {
                battle.order(Order { army, units: std::mem::take(&mut trucks), act: Act::Gather { pile } });
            }
            let post = self.building(at, camera, aspect, battle).filter(|&n| table && battle.board.sites[n as usize].army == army && battle.board.sites[n as usize].welcomes());
            let patient = self.under(|a| !battle.foe(a), at, camera, aspect, battle).filter(|&u| table && mark.is_none() && battle.ailing(u as usize));
            if let Some(unit) = patient {
                let wheels = matches!(battle.units[unit as usize].figure & 15, TRUCK..=WINDUP);
                let cures = |u: &u16| *u != unit && battle.units[*u as usize].figure & 15 == if wheels { FIXER } else { MEDIC };
                let (healers, rest): (Vec<u16>, Vec<u16>) = soldiers.into_iter().partition(cures);
                soldiers = rest;
                if !healers.is_empty() {
                    battle.order(Order { army, units: healers, act: Act::Aid { unit } });
                    self.flash = Some((unit, false, 0.0));
                }
            }
            soldiers.append(&mut trucks);
            let enters = |site: u16, u: u16| match battle.board.sites[site as usize].make {
                Make::Bunker => matches!(battle.units[u as usize].figure & 15, 0 | 1),
                _ => matches!(battle.units[u as usize].figure & 15, 0..TRUCK | RADIO | MEDIC),
            };
            if let Some(site) = post.filter(|&site| soldiers.iter().any(|&u| enters(site, u))) {
                battle.order(Order { army, units: soldiers, act: Act::Enter { site } });
                self.flash = Some((site | SITE, false, 0.0));
            } else if !soldiers.is_empty() {
                let (x, z) = (fixed(x), fixed(z));
                let act = match mark {
                    Some(target) => Act::Strike { target },
                    None if hunt => Act::Hunt { x, z },
                    None => Act::March { x, z },
                };
                battle.order(Order { army, units: soldiers, act });
            }
            self.marker = Some(([x, z], 0.0, hunt));
        }
    }

    fn seen(camera: &Camera, aspect: f32, battle: &Battle, inside: impl Fn([f32; 3]) -> bool) -> Vec<u16> {
        let mine = |i: &usize| battle.units[*i].army & 127 == battle.side && battle.units[*i].figure != FALLEN;
        let shown = |i: &usize| {
            let [x, z] = battle.place(*i);
            camera.project(vec3(x, 2.2, z), aspect).is_some_and(&inside)
        };
        (0..battle.units.len()).filter(mine).filter(shown).filter(|&i| !battle.posted(i)).map(|i| i as u16).collect()
    }

    fn under(&self, army: impl Fn(u8) -> bool, at: [f32; 2], camera: &Camera, aspect: f32, battle: &Battle) -> Option<u16> {
        let mut best = None;
        let mut least = f32::MAX;
        for (i, u) in battle.units.iter().enumerate() {
            if !army(u.army & 127) || u.figure == FALLEN {
                continue;
            }
            let [x, z] = battle.place(i);
            let Some(p) = camera.project(vec3(x, 2.2 + battle.lift(i), z), aspect) else { continue };
            let gap = ((p[0] - at[0]) * aspect).hypot(p[1] - at[1]);
            let reach = (REACH / p[2]).max(0.012);
            let score = gap + p[2] * 1e-5;
            if gap < reach && score < least && !(u.army & 127 == battle.side && battle.posted(i)) {
                least = score;
                best = Some(i as u16);
            }
        }
        best
    }

    fn akin(&mut self, at: [f32; 2], camera: &Camera, aspect: f32, battle: &mut Battle) {
        let sites = &battle.board.sites;
        let Some(first) = self.building(at, camera, aspect, battle).filter(|&n| sites[n as usize].army == battle.side) else { return };
        let seen = |s: &Site| {
            let [x, z] = s.at.map(|v| v as f32 / ONE as f32);
            camera.project(vec3(x, 3.0, z), aspect).is_some_and(|p| (0..2).all(|i| (0.0..=1.0).contains(&p[i])))
        };
        let same = |s: &Site| s.alive() && s.army == battle.side && s.make == sites[first as usize].make && seen(s);
        let others = sites.iter().enumerate().filter(|(n, s)| *n != first as usize && same(s)).map(|(n, _)| n as u16);
        self.sites = std::iter::once(first).chain(others).collect();
        battle.choose(&[], false);
    }

    fn alike(&mut self, at: [f32; 2], camera: &Camera, aspect: f32, battle: &mut Battle) {
        let Some(u) = self.under(|a| a == battle.side, at, camera, aspect, battle) else {
            return self.akin(at, camera, aspect, battle);
        };
        let figure = battle.units[u as usize].figure & 15;
        let mut found = Self::seen(camera, aspect, battle, |p| (0..2).all(|i| (0.0..=1.0).contains(&p[i])));
        found.retain(|&i| battle.units[i as usize].figure & 15 == figure);
        battle.choose(&found, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Kind, Start};
    use crate::battle::Setup;
    use crate::scene::Scene;

    #[test]
    fn choosing_a_group_lets_go_of_the_building() {
        let scene = Scene::corners();
        let mut battle = Battle::new(Setup::new(0, sim::Rules { roam: [false; 2], fight: true }), &scene, 0, None);
        battle.skip(1);
        let own = battle.units.iter().position(|u| u.army & 127 == battle.side).unwrap() as u16;
        let mut command = Command { sites: vec![0], ..Default::default() };
        command.groups[2] = vec![own];
        let (mut screen, mut camera) = (Screen::new().unwrap(), Camera::new(crate::camera::START));
        let mut input = Input { group: Some((2, false)), ..Default::default() };
        command.update(&mut input, &mut screen, &mut camera, (1600, 900), &mut battle, &scene.obstacles, 0.02);
        assert_eq!((battle.picked(), command.picked_site()), (vec![own], None));
    }

    #[test]
    fn a_double_click_chooses_every_building_of_that_kind() {
        let scene = Scene::corners();
        let start = Start { plastic: 9000, trucks: 1, ..Start::default() };
        let mut battle = Battle::new(Setup { start, ..Setup::new(0, sim::Rules { roam: [false; 2], fight: true }) }, &scene, 0, None);
        battle.skip(1);
        let home = battle.board.sites[0].at;
        let trucks: Vec<u16> = (0..battle.units.len()).filter(|&i| battle.units[i].army & 127 == battle.side).map(|i| i as u16).collect();
        for (x, z) in [(24, 0), (0, 24), (24, 24), (-24, 0), (0, -24), (24, -24)] {
            battle.order(Order { army: 0, units: trucks.clone(), act: Act::Build { make: Make::Barracks as u8, turn: 0, x: home[0] + x * ONE, z: home[1] + z * ONE } });
        }
        battle.skip(3);
        let own: Vec<u16> = (0..battle.board.sites.len()).filter(|&n| battle.board.sites[n].army == 0 && battle.board.sites[n].make == Make::Barracks).map(|n| n as u16).collect();
        assert!(own.len() > 1, "{own:?}");
        let focus = vec3((home[0] / ONE) as f32, 1.0, (home[1] / ONE) as f32);
        let (mut screen, mut camera) = (Screen::new().unwrap(), Camera::new(crate::camera::Pose { focus, distance: 160.0, yaw: 0.0, pitch: 0.85 }));
        let aspect = 1600.0 / 900.0;
        let [x, z] = battle.board.sites[own[0] as usize].at.map(|v| v as f32 / ONE as f32);
        let p = camera.project(vec3(x, 0.0, z), aspect).unwrap();
        let mut command = Command::default();
        let mut go = |command: &mut Command, battle: &mut Battle, mut input: Input| command.update(&mut input, &mut screen, &mut camera, (1600, 900), battle, &scene.obstacles, 0.02);
        go(&mut command, &mut battle, Input { press: Some(([p[0], p[1]], 1)), release: Some([p[0], p[1]]), ..Default::default() });
        assert_eq!(command.picked_sites(), [own[0]]);
        go(&mut command, &mut battle, Input { press: Some(([p[0], p[1]], 2)), release: Some([p[0], p[1]]), ..Default::default() });
        assert!(command.picked_sites().len() > 1 && command.picked_site() == Some(own[0]));
        let picked = command.picked_sites().to_vec();
        go(&mut command, &mut battle, Input { send: Some([0.5, 0.5]), ..Default::default() });
        battle.skip(3);
        let rally = battle.board.sites[own[0] as usize].rally;
        assert!(rally.is_some() && picked.iter().all(|&n| battle.board.sites[n as usize].rally == rally));
    }

    #[test]
    fn a_tile_chooses_one_kind_of_unit() {
        let scene = Scene::corners();
        let mut battle = Battle::new(Setup { start: Start { soldiers: 3, trucks: 2, ..Start::default() }, ..Setup::new(0, sim::Rules { roam: [false; 2], fight: true }) }, &scene, 0, None);
        battle.skip(1);
        let all: Vec<u16> = (0..battle.units.len()).filter(|&i| battle.units[i].army & 127 == battle.side).map(|i| i as u16).collect();
        let (mut screen, mut camera, mut command) = (Screen::new().unwrap(), Camera::new(crate::camera::START), Command::default());
        for (shift, trucks) in [(false, 2), (true, 0)] {
            battle.choose(&all, false);
            let keys = crate::keys::Keys::usual();
            screen.ui.values.flag("playing", true);
            crate::panel::show(&mut screen.ui.values, &battle, &command, &keys, [0; 2]);
            screen.lists(&battle, &command);
            screen.ui.update([1280.0, 720.0], 0.8, None, false);
            let [x, _, wide, _] = screen.ui.place("deck").unwrap();
            assert!(x + wide < 1280.0, "{wide}");
            let truck = (0..1280 * 720 / 16).map(|n| [(n % 320 * 4) as f32, (n / 320 * 4) as f32]).find(|at| screen.kind(*at).is_some_and(|k| crate::extras::label(k) == Kind::Truck.name())).unwrap();
            screen.gather(&battle, Some(truck));
            screen.ui.update([1280.0, 720.0], 0.8, Some(truck), false);
            assert_eq!(screen.ui.values.list("squad.lines").unwrap().1, 1);
            assert!(screen.ui.place("grid").is_some());
            let mut input = Input { press: Some(([truck[0] / 1280.0, truck[1] / 720.0], 1)), shift, ..Default::default() };
            command.update(&mut input, &mut screen, &mut camera, (1280, 720), &mut battle, &scene.obstacles, 0.02);
            let left = battle.picked();
            assert_eq!(left.iter().filter(|&&u| battle.truck(u as usize)).count(), trucks);
            assert_eq!(left.len(), if shift { all.len() - 2 } else { 2 });
        }
    }

    #[test]
    fn attack_move_is_for_one_order() {
        let scene = Scene::corners();
        let mut battle = Battle::new(Setup { start: Start { soldiers: 1, trucks: 0, ..Start::default() }, ..Setup::new(0, sim::Rules { roam: [false; 2], fight: true }) }, &scene, 0, None);
        battle.skip(1);
        let own = battle.units.iter().position(|u| u.army & 127 == battle.side).unwrap() as u16;
        let (mut screen, mut camera) = (Screen::new().unwrap(), Camera::new(crate::camera::START));
        let mut command = Command::default();
        let mut go = |command: &mut Command, battle: &mut Battle, mut input: Input| command.update(&mut input, &mut screen, &mut camera, (1600, 900), battle, &scene.obstacles, 0.02);
        let press = || Input { assault: true, ..Default::default() };
        go(&mut command, &mut battle, press());
        assert!(!command.assault());
        battle.choose(&[own], false);
        go(&mut command, &mut battle, press());
        assert!(command.assault());
        go(&mut command, &mut battle, press());
        assert!(!command.assault());
        go(&mut command, &mut battle, press());
        assert!(command.escape() && !command.assault());
        go(&mut command, &mut battle, press());
        go(&mut command, &mut battle, Input { send: Some([0.5, 0.5]), ..Default::default() });
        assert!(!command.assault() && command.marker().2);
    }
}
