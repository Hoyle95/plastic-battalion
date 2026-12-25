use crate::burner::Menace;
use crate::*;

pub const CREW: usize = 6;
const BESIDE: i64 = 10 * ONE as i64;
const TOUCH: i64 = 4 * ONE as i64;
const REACH: i64 = 45 * ONE as i64;
const STAND: i32 = 8;
const ARM: i64 = 9 * ONE as i64;
const CALM: u8 = 60;
const KNEEL: i32 = 2;
const HEAL: u64 = 3;

#[derive(Clone, Copy, Debug)]
pub struct Fixer {
    pub unit: u16,
    pub patient: Option<u16>,
    pub busy: bool,
    pub foe: Option<u16>,
    pub(crate) charge: Option<u16>,
    pub(crate) goal: Option<[i32; 2]>,
    pub(crate) menace: Menace,
    pub(crate) alarm: u8,
}

impl Fixer {
    pub(crate) fn new(unit: u16) -> Fixer {
        Fixer { unit, patient: None, busy: false, foe: None, charge: None, goal: None, menace: Menace::default(), alarm: 0 }
    }
}

impl Site {
    pub fn crewed(&self) -> usize {
        self.crew.iter().filter(|u| **u != ALONE).count()
    }

    pub fn room(&self) -> usize {
        match self.make {
            Make::Tower => self.guard.is_none() as usize,
            Make::Bunker => CREW - self.crewed(),
            _ => 0,
        }
    }
}

impl World {
    pub(crate) fn man(&mut self, i: usize, n: usize) {
        let Some(slot) = self.base.board.sites[n].crew.iter().position(|u| *u == ALONE) else { return };
        let at = self.base.board.sites[n].at;
        self.base.board.sites[n].crew[slot] = i as u16;
        self.aim[i] = at;
        self.release(i);
        self.route[i] = 0;
        self.users[0] += 1;
        self.velocity[i] = [0; 2];
        self.target[i] = ALONE;
        (self.settle[i], self.bold[i]) = (0, false);
    }

    pub(crate) fn evict(&mut self, n: usize, hurt: bool) {
        let site = self.base.board.sites[n];
        self.base.board.sites[n].crew = [ALONE; CREW];
        let door = site.door();
        for (k, u) in site.crew.into_iter().enumerate().filter(|(_, u)| *u != ALONE) {
            let i = u as usize;
            let at = self.open_spot(site.from(door, 0, (k as i32 * 2 + 1 - CREW as i32) * SLOT / 2), 0);
            self.post[i] = ALONE;
            (self.position[i], self.previous[i], self.aim[i], self.front[i]) = (at, at, at, site.front());
            if hurt {
                self.health[i] = (self.health[i] / 2).max(1);
            }
        }
    }

    pub(crate) fn peer(&mut self, i: usize, n: usize) {
        let site = self.base.board.sites[n];
        let slot = site.crew.iter().position(|u| *u == i as u16).unwrap_or(0);
        let look = match self.aimed(&self.previous, site.at, self.target[i]) {
            Some(p) => unit((p[0] - site.at[0]) as i64, (p[1] - site.at[1]) as i64),
            None => [[ONE, 0], [-ONE, 0], [0, ONE], [0, -ONE]][slot % 4],
        };
        self.turn(i, look);
        let toward = [0, 1].map(|k| site.at[k] + look[k] * 40);
        self.position[i] = site.edge(toward, -2 * ONE);
        self.velocity[i] = [0; 2];
        self.lift[i] = [0; 2];
        self.gait[i] = [0; 2];
    }

    pub(crate) fn menders(&self, army: u8, kind: Kind) -> usize {
        self.base.board.fixers.iter().filter(|f| self.army_of[f.unit as usize] == army && self.kind[f.unit as usize] == kind).count()
    }

    pub(crate) fn mended(&self, i: usize) -> bool {
        self.kind[i].class() != Class::Soldier && self.base.board.fixers.iter().any(|f| f.busy && f.patient == Some(i as u16))
    }

    fn accompany(&mut self, i: usize) {
        let army = self.army_of[i];
        let front = (0..self.position.len()).filter(|&u| self.alive[u] && self.army_of[u] == army && self.target[u] != ALONE && self.inside(u).is_none() && self.kind[u].armed());
        let Some(u) = front.min_by_key(|&u| (self.away(i, self.position[u]), u)).filter(|&u| self.away(i, self.position[u]) > REACH / 2) else { return };
        let (here, there) = (self.position[i], self.position[u]);
        let back = unit((here[0] - there[0]) as i64, (here[1] - there[1]) as i64);
        self.go(i as u16, there, [there[0] + back[0] * 14, there[1] + back[1] * 14]);
    }

    fn beside(&mut self, i: usize, there: [i32; 2]) {
        let here = self.position[i];
        let way = unit((there[0] - here[0]) as i64, (there[1] - here[1]) as i64);
        if way != [0, 0] {
            let side = [way[1], -way[0]];
            let along = side[0] as i64 * self.facing[i][0] as i64 + side[1] as i64 * self.facing[i][1] as i64;
            self.front[i] = if along < 0 { side.map(|v| -v) } else { side };
        }
    }

    fn jab(&mut self, k: usize, foe: u16) -> bool {
        let u = self.base.board.fixers[k].unit;
        let i = u as usize;
        let Some(p) = self.aimed(&self.position, self.position[i], foe).filter(|&p| self.away(i, p) < ARM) else { return false };
        self.base.board.fixers[k].foe = Some(foe);
        self.beside(i, p);
        self.scorch(u, foe);
        true
    }

    fn brave(&mut self, k: usize) -> bool {
        let u = self.base.board.fixers[k].unit;
        let i = u as usize;
        self.target[i] = ALONE;
        let turn = self.tick + u as u64;
        if turn.is_multiple_of(5) || self.kick[i] == KICK {
            self.base.board.fixers[k].menace = self.menace(i);
        }
        let f = &mut self.base.board.fixers[k];
        f.foe = None;
        let Menace { close, danger } = f.menace;
        if self.prey[i] != ALONE {
            (f.patient, f.busy, f.goal, f.alarm) = (None, false, None, 0);
            let prey = self.prey[i];
            self.jab(k, prey);
            return true;
        }
        let (goal, alarm) = (f.goal, f.alarm);
        let gap = self.gap(i);
        let close = if close != ALONE && self.alive[close as usize] { close } else { ALONE };
        if gap >= 3 * ONE as i64 && goal != Some(self.aim[i]) {
            self.base.board.fixers[k].alarm = 0;
            if close != ALONE && self.jab(k, close) {
                self.base.board.fixers[k].busy = false;
                return true;
            }
            return false;
        }
        if danger.is_none() && close == ALONE && alarm == 0 {
            return false;
        }
        let f = &mut self.base.board.fixers[k];
        (f.patient, f.busy) = (None, false);
        if let Some(from) = danger {
            f.alarm = CALM;
            if alarm == 0 {
                self.escape(u, from);
                self.base.board.fixers[k].goal = Some(self.aim[i]);
            } else if gap < 4 * ONE as i64 && close != ALONE {
                self.jab(k, close);
            }
            return true;
        }
        f.alarm = alarm.saturating_sub(1);
        if close != ALONE {
            if self.jab(k, close) {
                self.bold[i] = true;
            } else if turn.is_multiple_of(20) {
                let there = self.position[close as usize];
                self.go(u, there, there);
                self.base.board.fixers[k].goal = Some(self.aim[i]);
            }
        }
        true
    }

    fn nurse(&mut self, k: usize, n: usize) {
        let own = self.base.board.fixers[k].unit;
        let (i, site) = (own as usize, self.base.board.sites[n]);
        let far = site.nurses() as i64;
        let ill = |u: &usize| self.alive[*u] && self.kind[*u].class() == Class::Soldier && self.kind[*u] != Kind::Windup && self.inside(*u).is_none() && !self.drops(*u) && !self.foes(self.army_of[*u], self.army_of[i]) && self.health[*u] < self.kind[*u].health() && self.away(i, self.position[*u]) < far;
        let mut near: Vec<usize> = (0..self.position.len()).filter(ill).collect();
        near.sort_unstable_by_key(|&u| (self.away(i, self.position[u]), u));
        near.truncate(if site.topped() { 6 } else { 2 });
        let patient = near.first().map(|&u| u as u16);
        if (self.tick + i as u64).is_multiple_of(HEAL) {
            near.iter().for_each(|&u| self.health[u] += 1);
        }
        self.base.board.fixers[k] = Fixer { unit: own, patient, busy: patient.is_some(), foe: None, charge: None, goal: None, menace: Menace::default(), alarm: 0 };
    }

    fn cures(&self, i: usize, u: usize) -> bool {
        let kin = if self.kind[i] == Kind::Medic { self.kind[u].class() == Class::Soldier && self.kind[u] != Kind::Windup && self.inside(u).is_none() } else { self.kind[u].class() != Class::Soldier };
        kin && u != i && self.alive[u] && !self.foes(self.army_of[u], self.army_of[i]) && self.health[u] < self.kind[u].health()
    }

    pub(crate) fn aid(&mut self, army: u8, units: &[u16], unit: u16) {
        if unit as usize >= self.position.len() {
            return;
        }
        for k in 0..self.base.board.fixers.len() {
            let own = self.base.board.fixers[k].unit;
            if units.contains(&own) && self.army_of[own as usize] == army && self.cures(own as usize, unit as usize) {
                let there = self.position[unit as usize];
                self.go(own, there, there);
                let f = &mut self.base.board.fixers[k];
                (f.charge, f.patient, f.goal, f.alarm) = (Some(unit), Some(unit), Some(self.aim[own as usize]), 0);
            }
        }
    }

    pub(crate) fn mend(&mut self) {
        for k in 0..self.base.board.fixers.len() {
            let i = self.base.board.fixers[k].unit as usize;
            if self.kind[i] == Kind::Fixer && self.brave(k) {
                continue;
            }
            let Fixer { unit: own, patient, charge, goal, menace, alarm, .. } = self.base.board.fixers[k];
            let army = self.army_of[i];
            let medic = self.kind[i] == Kind::Medic;
            if let Some(n) = self.inside(i) {
                self.nurse(k, n);
                continue;
            }
            let (beside, stand) = if medic { (TOUCH, KNEEL) } else { (BESIDE, STAND) };
            let fits = |u: usize| if medic { self.kind[u].class() == Class::Soldier && self.kind[u] != Kind::Windup && self.inside(u).is_none() && !self.drops(u) } else { self.kind[u].class() != Class::Soldier };
            let ill = |u: usize| u != i && self.alive[u] && fits(u) && !self.foes(self.army_of[u], army) && self.health[u] < self.kind[u].health();
            let mut patient = patient.filter(|&u| ill(u as usize) && self.away(i, self.position[u as usize]) < REACH * 3 / 2);
            let charge = charge.filter(|&u| ill(u as usize));
            patient = charge.or(patient);
            let idle = self.gap(i) < 3 * ONE as i64;
            if (self.tick + i as u64).is_multiple_of(10) && patient.is_none() && idle {
                let near = (0..self.position.len()).filter(|&u| ill(u) && self.away(i, self.position[u]) < REACH);
                patient = near.min_by_key(|&u| (self.away(i, self.position[u]), u)).map(|u| u as u16);
            }
            let mut goal = goal;
            let called = charge.is_some() || patient.is_some() && goal == Some(self.aim[i]);
            let mut busy = false;
            if let Some(u) = patient.map(|u| u as usize) {
                let there = self.position[u];
                if self.away(i, there) < beside {
                    busy = true;
                    if medic {
                        let here = self.position[i];
                        let look = unit((there[0] - here[0]) as i64, (there[1] - here[1]) as i64);
                        if self.gap(i) < ONE as i64 && look != [0, 0] {
                            self.front[i] = look;
                        }
                        if (self.tick + i as u64).is_multiple_of(HEAL) {
                            self.health[u] += 1;
                        }
                        self.base.board.fixers[k] = Fixer { unit: own, patient, busy, foe: None, charge, goal, menace, alarm };
                        continue;
                    }
                    self.beside(i, there);
                    let purse = &mut self.base.board.plastic[army as usize];
                    if (self.tick + i as u64).is_multiple_of(3) && *purse > 0 {
                        *purse -= 1;
                        let most = self.kind[u].health();
                        self.health[u] = (self.health[u] + (most * 2 / self.kind[u].cost()).max(1)).min(most);
                    }
                } else if (idle || called) && (self.tick + i as u64).is_multiple_of(20) {
                    let here = self.position[i];
                    let back = unit((here[0] - there[0]) as i64, (here[1] - there[1]) as i64);
                    self.go(own, there, [there[0] + back[0] * stand, there[1] + back[1] * stand]);
                    goal = Some(self.aim[i]);
                } else if !idle && !called {
                    patient = None;
                }
            } else if idle && self.base.ai[army as usize] != Skill::Person && (self.tick + i as u64).is_multiple_of(100) {
                self.accompany(i);
                goal = Some(self.aim[i]);
            }
            self.base.board.fixers[k] = Fixer { unit: own, patient, busy, foe: None, charge, goal, menace, alarm };
        }
    }

}
