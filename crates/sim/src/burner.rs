use crate::base::Job;
use crate::*;

const FLAME: i64 = 9 * ONE as i64;
const NEAR_BY: i64 = 18 * ONE as i64;
const WALL: i32 = 9 * ONE;
pub const ALARM: i64 = 32 * ONE as i64;
const WARY: i64 = 40 * ONE as i64;
const SCORCH: u64 = 5;
const CROWD: usize = 2;
const CALM: u32 = 60;
const SAFE: i32 = 14 * ONE;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Menace {
    pub close: u16,
    pub danger: Option<[i32; 2]>,
}

impl Default for Menace {
    fn default() -> Menace {
        Menace { close: ALONE, danger: None }
    }
}

impl World {
    fn threats(&self, at: [i32; 2], army: u8, reach: i64, see: &mut dyn FnMut(usize, i64)) {
        let cell = |v: i32, half: i32, most: i32| ((v + half * ONE) / CAMP).clamp(0, most - 1);
        let r = reach as i32;
        let (x0, x1) = (cell(at[0] - r, HALF_X, CAMPS_X), cell(at[0] + r, HALF_X, CAMPS_X));
        let (z0, z1) = (cell(at[1] - r, HALF_Z, CAMPS_Z), cell(at[1] + r, HALF_Z, CAMPS_Z));
        for foe in (0..ARMIES).filter(|&a| self.foes(army, a as u8)) {
            for z in z0..=z1 {
                let from = self.camp_start[foe][(x0 + z * CAMPS_X) as usize] as usize;
                let to = self.camp_start[foe][(x1 + z * CAMPS_X + 1) as usize] as usize;
                for &u in &self.camp_units[foe][from..to] {
                    let i = u as usize;
                    let away = length((self.position[i][0] - at[0]) as i64, (self.position[i][1] - at[1]) as i64);
                    if self.alive[i] && self.kind[i].armed() && away < reach && self.spotted(army, i) {
                        see(i, away);
                    }
                }
            }
        }
    }

    pub(crate) fn guarded(&self, at: [i32; 2], army: u8) -> bool {
        let mut count = 0;
        self.threats(at, army, ALARM, &mut |_, _| count += 1);
        count > 0
    }

    pub(crate) fn besieged(&self, n: usize) -> bool {
        let site = &self.base.board.sites[n];
        let [x, z] = site.make.plan().half;
        let mut count = 0;
        self.threats(site.at, site.army, ALARM + (x.max(z) + 3 * ONE) as i64, &mut |_, _| count += 1);
        count > 0
    }

    pub(crate) fn menace(&self, i: usize) -> Menace {
        let (here, army) = (self.position[i], self.army_of[i]);
        let alarm = if self.kind[i] == Kind::Fixer { WARY } else { ALARM };
        let (mut close, mut nearest) = ((NEAR_BY, ALONE), (alarm, None));
        let (mut count, mut strong) = (0, false);
        self.threats(here, army, alarm, &mut |u, away| {
            if !self.ground.sees(here, self.outlook(u, here)) {
                return;
            }
            count += 1;
            if away < nearest.0 {
                nearest = (away, Some(self.position[u]));
            }
            if self.kind[u].class() != Class::Soldier || self.inside(u).is_some() {
                strong = true;
            } else if away < close.0 {
                close = (away, u as u16);
            }
        });
        let fair = close.1 != ALONE && !strong && count <= CROWD;
        let shot = (self.kick[i] > 0).then_some(here);
        Menace { close: close.1, danger: if fair { None } else { nearest.1.or(shot) } }
    }

    pub(crate) fn scorch(&mut self, u: u16, target: u16) {
        let i = u as usize;
        self.target[i] = target;
        if !(self.tick + u as u64).is_multiple_of(SCORCH) {
            return;
        }
        if target & SITE == 0 {
            let harm = if self.kind[target as usize].class() == Class::Soldier { 14 } else { 10 };
            self.hits.push(Hit { due: self.tick + 1, to: target, from: u, harm });
            return;
        }
        let n = (target & !SITE) as usize;
        let own = self.base.board.sites[n].army == self.army_of[i];
        if own && (self.base.board.sites[n].guard.is_some() || self.base.board.sites[n].crewed() > 0) {
            return self.dismiss(n);
        }
        let harm = if own { 100 } else { 20 };
        if own {
            self.base.board.sites[n].melted += harm;
        }
        self.batter(n, harm, u);
    }

    fn cornered(&self, k: usize) -> bool {
        let t = &self.base.trucks[k];
        t.job == Job::Fleeing && length((self.aim[t.unit as usize][0] - self.position[t.unit as usize][0]) as i64, (self.aim[t.unit as usize][1] - self.position[t.unit as usize][1]) as i64) < 4 * ONE as i64
    }

    pub(crate) fn defend(&mut self, k: usize) -> bool {
        let t = &self.base.trucks[k];
        let (u, job) = (t.unit, t.job);
        let i = u as usize;
        if job == Job::Burning && self.base.trucks[k].bidden {
            return false;
        }
        if (self.tick + u as u64).is_multiple_of(SCORCH) || self.kick[i] == KICK {
            self.base.trucks[k].menace = self.menace(i);
        }
        let Menace { close, danger } = self.base.trucks[k].menace;
        self.target[i] = ALONE;
        self.base.trucks[k].flame = None;
        let stays = matches!(job, Job::Parked | Job::Unloading(_));
        if let Some(from) = danger.filter(|_| !stays) {
            if job != Job::Fleeing {
                self.flee(k, from);
            } else {
                self.base.trucks[k].since = 0;
            }
        }
        if danger.is_some() && !stays && !self.cornered(k) {
            return false;
        }
        if !stays && job != Job::Fleeing && close != ALONE {
            let t = &mut self.base.trucks[k];
            if t.job != Job::Burning {
                t.since = 1000;
            }
            (t.job, t.prey, t.bidden) = (Job::Burning, close, false);
            return false;
        }
        if job == Job::Burning {
            let t = &mut self.base.trucks[k];
            (t.job, t.prey, t.since) = (Job::Look, ALONE, 20);
            return false;
        }
        let within = |p: [i32; 2]| length((p[0] - self.position[i][0]) as i64, (p[1] - self.position[i][1]) as i64) < FLAME + ONE as i64;
        if close == ALONE || !self.alive[close as usize] || !within(self.position[close as usize]) {
            return false;
        }
        self.bold[i] = job != Job::Parked;
        self.base.trucks[k].flame = Some(close);
        self.scorch(u, close);
        true
    }

    fn flee(&mut self, k: usize, from: [i32; 2]) {
        let t = &mut self.base.trucks[k];
        (t.job, t.since, t.work, t.prey) = (Job::Fleeing, 0, None, ALONE);
        let u = t.unit;
        self.escape(u, from);
    }

    pub(crate) fn escape(&mut self, u: u16, from: [i32; 2]) {
        let i = u as usize;
        let here = self.position[i];
        let Some(n) = self.home(here, self.army_of[i]) else {
            let away = unit((here[0] - from[0]) as i64, (here[1] - from[1]) as i64);
            let to = [here[0] + away[0] * 30, here[1] + away[1] * 30];
            return self.go(u, to, to);
        };
        let site = self.base.board.sites[n];
        let away = unit((site.at[0] - from[0]) as i64, (site.at[1] - from[1]) as i64);
        let beyond = [site.at[0] + away[0] * SAFE * 2 / ONE, site.at[1] + away[1] * SAFE * 2 / ONE];
        let to = site.edge(beyond, 4 * ONE);
        self.go(u, to, to);
    }

    pub(crate) fn hide(&mut self, k: usize) {
        let t = &self.base.trucks[k];
        let i = t.unit as usize;
        if t.load > 0
            && self.cornered(k)
            && let Some(n) = self.home(self.position[i], self.army_of[i])
        {
            let e = self.base.board.sites[n].edge(self.position[i], 0);
            if length((e[0] - self.position[i][0]) as i64, (e[1] - self.position[i][1]) as i64) < 6 * ONE as i64 {
                let t = &mut self.base.trucks[k];
                (t.job, t.store) = (Job::Unloading(16), Some(n));
                return;
            }
        }
        if t.since > CALM {
            let t = &mut self.base.trucks[k];
            (t.job, t.since) = (Job::Look, 20);
        }
    }

    fn fuel(&self, prey: u16, army: u8) -> bool {
        if prey & SITE == 0 {
            let i = prey as usize;
            return i < self.position.len() && self.alive[i] && self.foes(self.army_of[i], army) && self.spotted(army, i);
        }
        let n = (prey & !SITE) as usize;
        self.base.board.sites.get(n).is_some_and(|s| s.alive() && (self.foes(s.army, army) && self.base.board.knows(army, s) || s.army == army && s.doomed))
    }

    pub(crate) fn ignite(&mut self, army: u8, units: &[u16], prey: u16) {
        let n = (prey & !SITE) as usize;
        if prey & SITE != 0 && self.base.board.sites.get(n).is_some_and(|s| s.army == army && s.alive()) {
            return self.condemn(army, units, n);
        }
        if !self.fuel(prey, army) {
            return;
        }
        self.scald(units, prey);
    }

    fn condemn(&mut self, army: u8, units: &[u16], n: usize) {
        let site = self.base.board.sites[n];
        if site.doomed && units.is_empty() {
            return self.spare(n);
        }
        if !site.doomed && !self.base.board.meltable(n, army) {
            return;
        }
        if site.unfinished() && site.paid == 0 {
            let queue: i32 = site.line[..site.queue as usize].iter().map(|k| k.cost()).sum();
            self.base.board.plastic[army as usize] += queue;
            let site = &mut self.base.board.sites[n];
            (site.health, site.queue) = (0, 0);
            return self.rebuild();
        }
        self.base.board.sites[n].doomed = true;
        self.scald(units, n as u16 | SITE);
        if units.is_empty() {
            self.appoint(army, site.at);
        }
    }

    pub(crate) fn spare(&mut self, n: usize) {
        self.base.board.sites[n].doomed = false;
        let (prey, army) = (n as u16 | SITE, self.base.board.sites[n].army);
        for t in self.base.trucks.iter_mut().filter(|t| t.prey == prey && self.army_of[t.unit as usize] == army) {
            (t.job, t.prey, t.flame, t.since) = (Job::Look, ALONE, None, 20);
            self.target[t.unit as usize] = ALONE;
        }
    }

    pub(crate) fn scald(&mut self, units: &[u16], prey: u16) {
        for t in self.base.trucks.iter_mut().filter(|t| units.contains(&t.unit)) {
            (t.job, t.prey, t.bidden, t.work, t.flame, t.since) = (Job::Burning, prey, true, None, None, 1000);
        }
    }

    pub(crate) fn burn(&mut self, k: usize) {
        let t = &self.base.trucks[k];
        let (u, since) = (t.unit, t.since);
        let i = u as usize;
        let prey = self.mark(self.army_of[i], t.prey).unwrap_or(t.prey);
        self.base.trucks[k].prey = prey;
        let (here, army) = (self.position[i], self.army_of[i]);
        self.base.trucks[k].flame = None;
        if !self.fuel(prey, army) {
            self.target[i] = ALONE;
            let site = self.base.board.sites.get((prey & !SITE) as usize).filter(|s| prey & SITE != 0 && !s.alive());
            let pool = site.and_then(|s| self.base.board.piles.iter().position(|p| p.scrap && p.amount > 0 && length((p.at[0] - s.at[0]) as i64, (p.at[1] - s.at[1]) as i64) < base::MERGE as i64));
            let t = &mut self.base.trucks[k];
            (t.job, t.prey, t.since) = (Job::Look, ALONE, 20);
            t.pile = pool.or(t.pile);
            return;
        }
        let Some(p) = self.aimed(&self.position, here, prey) else { return };
        let away = length((p[0] - here[0]) as i64, (p[1] - here[1]) as i64);
        if away < if prey & SITE == 0 { FLAME } else { WALL as i64 } {
            self.bold[i] = true;
            self.base.trucks[k].flame = Some(prey);
            let site = (prey & !SITE) as usize;
            let queue: i32 = match self.base.board.sites.get(site) {
                Some(s) if prey & SITE != 0 && s.army == army => s.line[..s.queue as usize].iter().map(|k| k.cost()).sum::<i32>() + s.extra,
                _ => 0,
            };
            self.scorch(u, prey);
            if queue > 0 && !self.base.board.sites[site].alive() {
                self.base.board.plastic[army as usize] += queue;
            }
            return;
        }
        self.target[i] = ALONE;
        if since < if prey & SITE == 0 { 20 } else { 300 } {
            return;
        }
        self.base.trucks[k].since = 0;
        if prey & SITE == 0 {
            return self.go(u, p, p);
        }
        let mates = || self.base.trucks.iter().filter(|t| t.prey == prey && self.army_of[t.unit as usize] == army);
        let (rank, count) = (mates().filter(|m| m.unit < u).count() as i32, mates().count() as i32);
        let site = self.base.board.sites[(prey & !SITE) as usize];
        self.go(u, site.at, site.around(here, (rank * 2 - count + 1) * BERTH * 3 / 4));
    }
}
