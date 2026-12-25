use crate::*;

const LOSE: i64 = 2 * ONE as i64;
const STRAY: i64 = 6 * ONE as i64;
const THERE: i64 = 4 * ONE as i64;

impl World {
    pub(crate) fn mark(&self, army: u8, target: u16) -> Option<u16> {
        if target == ALONE {
            return None;
        }
        if target & SITE != 0 {
            let site = self.base.board.sites.get((target & !SITE) as usize)?;
            return (site.alive() && self.foes(site.army, army) && self.base.board.knows(army, site)).then_some(target);
        }
        let t = target as usize;
        if !*self.alive.get(t)? || !self.foes(self.army_of[t], army) || !self.spotted(army, t) {
            return None;
        }
        Some(self.inside(t).filter(|_| self.covered(t)).map_or(target, |n| n as u16 | SITE))
    }

    fn middle(&self, target: u16) -> [i32; 2] {
        if target & SITE != 0 { self.base.board.sites[(target & !SITE) as usize].at } else { self.position[target as usize] }
    }

    pub(crate) fn harms(&self, i: usize, target: u16) -> bool {
        let class = if target & SITE != 0 { Class::Building } else { self.kind[target as usize].class() };
        self.kind[i].armed() && self.arms(i).good[class as usize] > 0
    }

    pub(crate) fn strike(&mut self, army: u8, units: Vec<u16>, target: u16) {
        let Some(target) = self.mark(army, target) else { return };
        let to = self.middle(target);
        let (able, rest): (Vec<u16>, Vec<u16>) = units.into_iter().partition(|&u| {
            let grounded = target & SITE != 0 || self.kind[target as usize] != Kind::Copter;
            self.harms(u as usize, target) || self.kind[u as usize] == Kind::Fixer && grounded
        });
        if !rest.is_empty() {
            self.march(rest, to, true);
        }
        if !able.is_empty() {
            self.march(able.clone(), to, false);
            able.iter().for_each(|&u| self.prey[u as usize] = target);
        }
    }

    pub(crate) fn focus(&mut self, army: u8, n: usize, target: u16) {
        let Some(target) = self.mark(army, target) else { return };
        let site = &self.base.board.sites[n];
        for u in site.guard.into_iter().chain(site.crew).filter(|u| *u != ALONE) {
            if self.harms(u as usize, target) {
                self.prey[u as usize] = target;
            }
        }
    }

    pub(crate) fn reaches(&self, i: usize, target: u16) -> bool {
        let here = self.position[i];
        let Some(p) = self.aimed(&self.position, here, target) else { return false };
        let arms = self.arms(i);
        let away = length((p[0] - here[0]) as i64, (p[1] - here[1]) as i64);
        let range = arms.range + if self.target[i] == target { LOSE } else { 0 };
        let over = match self.base.board.sites.get((target & !SITE) as usize) {
            Some(site) if target & SITE != 0 => site.edge(here, 4 * ONE),
            _ => self.outlook(target as usize, here),
        };
        (arms.least..range).contains(&away) && self.clear(i, target, self.outlook(i, p), over)
    }

    pub(crate) fn chase(&mut self) {
        if !self.tick.is_multiple_of(10) {
            return;
        }
        for i in 0..self.prey.len() {
            if self.prey[i] == ALONE || !self.alive[i] {
                continue;
            }
            if self.inside(i).is_some() {
                let kept = self.mark(self.army_of[i], self.prey[i]);
                self.prey[i] = kept.unwrap_or(ALONE);
                continue;
            }
            let lost = self.prey[i];
            if lost & SITE == 0 && self.alive[lost as usize] && !self.spotted(self.army_of[i], lost as usize) {
                (self.prey[i], self.bold[i]) = (ALONE, true);
                continue;
            }
            let Some(prey) = self.mark(self.army_of[i], self.prey[i]) else {
                self.stop(i);
                continue;
            };
            self.prey[i] = prey;
            if self.target[i] == prey {
                continue;
            }
            let (here, to, aim) = (self.position[i], self.middle(prey), self.aim[i]);
            let gap = |a: [i32; 2], b: [i32; 2]| length((a[0] - b[0]) as i64, (a[1] - b[1]) as i64);
            let near = self.aimed(&self.position, here, prey).map_or(0, |p| gap(p, here));
            if near < self.arms(i).least {
                self.aim[i] = here;
                continue;
            }
            let goal = self.fields[self.route[i] as usize].goal;
            let moved = gap(goal, self.open_spot(to, 0)) > STRAY;
            let idle = gap(here, aim) < THERE && gap(aim, to) > THERE;
            if moved || idle {
                let spot = if idle { to } else { [0, 1].map(|k| to[k] + aim[k] - goal[k]) };
                self.go(i as u16, to, spot);
                self.prey[i] = prey;
            }
        }
    }
}
