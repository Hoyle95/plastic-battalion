use crate::*;

const CLOSE: i64 = 2 * ONE as i64;
const LEASH: i64 = 46 * ONE as i64;
const FARTHEST: i64 = 80 * ONE as i64;
const STEP: i64 = 12 * ONE as i64;
const MATES: i64 = 12 * ONE as i64;
const SHY: i64 = 30 * ONE as i64;

impl World {
    fn idle(&self, i: usize) -> bool {
        self.alive[i] && self.prey[i] == ALONE && self.target[i] == ALONE && self.squad_of[i] == ALONE && self.post[i] == ALONE && !self.drops(i) && self.gap(i) < CLOSE
    }

    fn stroll_to(&mut self, i: usize, to: [i32; 2], bold: bool) {
        let rough = to.map(|v| (v + v.signum() * 5 * ONE) / (10 * ONE) * 10 * ONE);
        self.go(i as u16, rough, to);
        self.bold[i] = bold;
    }

    pub(crate) fn alarm(&mut self, i: usize, by: u16) {
        if !self.based || by & SITE != 0 || by as usize == i || self.away(i, self.position[by as usize]) < 30 * ONE as i64 {
            return;
        }
        let (here, army) = (self.position[i], self.army_of[i] as usize);
        let (cx, cz) = ((here[0] + HALF_X * ONE) / CAMP, (here[1] + HALF_Z * ONE) / CAMP);
        let mut near = Vec::new();
        for z in (cz - 1).max(0)..=(cz + 1).min(CAMPS_Z - 1) {
            let from = self.camp_start[army][((cx - 1).max(0) + z * CAMPS_X) as usize] as usize;
            let to = self.camp_start[army][((cx + 1).min(CAMPS_X - 1) + z * CAMPS_X + 1) as usize] as usize;
            near.extend(self.camp_units[army][from..to].iter().map(|u| *u as usize).filter(|&u| self.army_of[u] as usize == army && self.away(u, here) < MATES));
        }
        near.into_iter().for_each(|u| self.answer(u, by));
    }

    fn answer(&mut self, i: usize, by: u16) {
        let b = by as usize;
        if !self.based || by & SITE != 0 || self.den[i].is_some() || !self.idle(i) || self.kind[i] == Kind::Windup || self.post[b] != ALONE || !self.alive[b] || !self.harms(i, by) {
            return;
        }
        if !self.foes(self.army_of[b], self.army_of[i]) || !self.spotted(self.army_of[i], b) || self.holds_fire(i, by) {
            return;
        }
        let (here, there) = (self.position[i], self.position[b]);
        let away = self.away(i, there);
        let arms = self.arms(i);
        let walk = (away - arms.range * 3 / 4).min(LEASH);
        if away < arms.range || away > FARTHEST || walk < CLOSE {
            return;
        }
        let way = unit((there[0] - here[0]) as i64, (there[1] - here[1]) as i64);
        let to = [0, 1].map(|k| here[k] + (way[k] as i64 * walk / ONE as i64) as i32);
        self.stroll_to(i, to, true);
        self.den[i] = Some(here);
    }

    pub(crate) fn liking(&self, i: usize, u: usize) -> i64 {
        if self.kind[i] == Kind::Sniper {
            (3000 / self.kind[u].cost().max(20) as i64).clamp(20, 150)
        } else {
            100
        }
    }

    fn threat(&self, i: usize, reach: i64) -> Option<[i32; 2]> {
        let here = self.position[i];
        let wide = (reach / CAMP as i64) as i32 + 1;
        let (cx, cz) = ((here[0] + HALF_X * ONE) / CAMP, (here[1] + HALF_Z * ONE) / CAMP);
        let mut best = (reach, None);
        for foe in (0..ARMIES).filter(|&a| self.foes(self.army_of[i], a as u8)) {
            for z in (cz - wide).max(0)..=(cz + wide).min(CAMPS_Z - 1) {
                let from = self.camp_start[foe][((cx - wide).max(0) + z * CAMPS_X) as usize] as usize;
                let to = self.camp_start[foe][((cx + wide).min(CAMPS_X - 1) + z * CAMPS_X + 1) as usize] as usize;
                for &u in &self.camp_units[foe][from..to] {
                    let u = u as usize;
                    let away = self.away(i, self.position[u]);
                    if away < best.0 && self.kind[u].armed() && !self.flying(u) && self.post[u] == ALONE && self.spotted(self.army_of[i], u) {
                        best = (away, Some(self.position[u]));
                    }
                }
            }
        }
        best.1
    }

    pub(crate) fn wits(&mut self) {
        if !self.based {
            return;
        }
        for i in 0..self.position.len() {
            let turn = self.tick + i as u64;
            if !self.alive[i] || !turn.is_multiple_of(10) {
                continue;
            }
            if self.post[i] != ALONE || self.prey[i] != ALONE {
                self.den[i] = None;
                continue;
            }
            let reach = match self.kind[i] {
                Kind::Mortar => self.kind[i].arms().least,
                Kind::Sniper => STEP,
                Kind::Medic if self.base.board.fixers.iter().any(|f| f.unit as usize == i && f.busy) => 0,
                Kind::Medic | Kind::Radio => STEP * 3 / 2,
                _ => 0,
            };
            if reach > 0 && self.squad_of[i] == ALONE && self.gap(i) < CLOSE && !self.drops(i) {
                let den = self.den[i].unwrap_or(self.position[i]);
                if self.away(i, den) < SHY
                    && let Some(foe) = self.threat(i, reach)
                {
                    let here = self.position[i];
                    let way = unit((here[0] - foe[0]) as i64, (here[1] - foe[1]) as i64);
                    let to = [0, 1].map(|k| here[k] + (way[k] as i64 * STEP / ONE as i64) as i32);
                    self.stroll_to(i, to, false);
                    self.den[i] = Some(den);
                    continue;
                }
            }
            let Some(den) = self.den[i] else { continue };
            if self.target[i] == ALONE && self.wary[i] == 0 && self.gap(i) < CLOSE {
                self.stroll_to(i, den, true);
                self.den[i] = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn begin() -> World {
        let start = Start { ai: [Skill::Person, Skill::Person, Skill::Empty, Skill::Empty], trucks: 1, soldiers: 0, fog: false, ..Start::default() };
        World::with_bases(&[], &[], [-140 * ONE, 0], 3, start)
    }

    fn put(world: &mut World, army: u8, kind: Kind, x: i32) -> usize {
        world.spawn(army, kind, [x * ONE, 0]).unwrap()
    }

    #[test]
    fn a_soldier_shot_from_afar_goes_for_it_and_comes_back() {
        let mut world = begin();
        let own = [-3, 0, 3].map(|z| world.spawn(0, Kind::Soldier, [0, z * ONE]).unwrap());
        let foe = put(&mut world, 1, Kind::Sniper, 50);
        let mut went = false;
        for _ in 0..3000 {
            world.step(&[]);
            went |= own.iter().any(|&i| world.position[i][0] > 12 * ONE);
        }
        assert!(went && !world.alive[foe]);
        let left: Vec<usize> = own.into_iter().filter(|&i| world.alive[i]).collect();
        assert!(!left.is_empty() && left.iter().all(|&i| world.position[i][0].abs() < 8 * ONE), "they didn't come back");
    }

    #[test]
    fn a_soldier_told_to_halt_forgets_the_way_back() {
        let mut world = begin();
        let own = put(&mut world, 0, Kind::Soldier, 0);
        put(&mut world, 0, Kind::Soldier, 3);
        put(&mut world, 1, Kind::Sniper, 50);
        for _ in 0..400 {
            world.step(&[]);
            if world.den[own].is_some() {
                break;
            }
        }
        assert!(world.den[own].is_some());
        world.step(&[Order { army: 0, units: vec![own as u16], act: Act::Halt }]);
        assert!(world.den[own].is_none());
    }

    #[test]
    fn a_mortar_steps_back_from_a_soldier_beside_it() {
        let mut world = begin();
        let mortar = put(&mut world, 0, Kind::Mortar, 0);
        let foe = put(&mut world, 1, Kind::Soldier, 8);
        let first = world.away(mortar, world.position[foe]);
        let mut far = first;
        for _ in 0..200 {
            world.step(&[]);
            if world.alive[mortar] && world.alive[foe] {
                far = far.max(world.away(mortar, world.position[foe]));
            }
        }
        assert!(far > first + 5 * ONE as i64, "{far}");
    }
}
