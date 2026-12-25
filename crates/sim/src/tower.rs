use crate::arms::Arms;
use crate::*;

pub const DECK: i32 = 6451;
pub const CLIMB: u8 = 30;
const WALK: i32 = 6;
const RUNGS: i32 = 18;
pub const BEHIND: i32 = 1075;
pub(crate) const HIGH: i64 = 8 * ONE as i64;
const HAND: i64 = 3 * ONE as i64;
const POST: u8 = 3;
pub const NURSED: [i32; 2] = [16 * ONE, 28 * ONE];

impl Site {
    pub fn covered(&self) -> bool {
        self.make == Make::Tower && self.level > 1 || self.make == Make::Bunker
    }

    pub fn exposed(&self) -> bool {
        self.make == Make::Tower && self.level == 1 && self.guard.is_some()
    }

    pub fn mounted(&self) -> bool {
        self.make == Make::Tower && self.level > 2
    }

    pub fn manned(&self) -> bool {
        self.guard.is_some() && self.climb == CLIMB && !self.leaving || self.crewed() > 0
    }

    pub fn topped(&self) -> bool {
        self.make == Make::Tower && self.level == POST
    }

    pub fn hears(&self) -> i32 {
        match (self.make, self.who) {
            (Make::Tower, Kind::Radio) if self.manned() => sight::LISTEN + if self.topped() { 70 } else { 30 } * ONE,
            _ => sight::LISTEN,
        }
    }

    pub fn nurses(&self) -> i32 {
        if self.make == Make::Tower && self.who == Kind::Medic && self.manned() { NURSED[self.topped() as usize] } else { 0 }
    }

    pub fn admits(&self, kind: Kind) -> bool {
        match self.make {
            Make::Bunker => kind == Kind::Soldier,
            _ => kind.class() == Class::Soldier && kind != Kind::Windup,
        }
    }

    pub fn welcomes(&self) -> bool {
        self.room() > 0 && self.ready() && !self.doomed
    }

    fn foot(&self) -> [i32; 2] {
        self.from(self.at, self.half()[self.turn as usize % 2] + ONE / 2, 0)
    }
}

impl World {
    pub fn inside(&self, i: usize) -> Option<usize> {
        let n = self.post[i];
        if n == ALONE {
            return None;
        }
        let n = n as usize;
        (self.base.board.sites[n].guard == Some(i as u16) || self.base.board.sites[n].crew.contains(&(i as u16))).then_some(n)
    }

    pub(crate) fn gunning(&self, i: usize) -> bool {
        self.inside(i).is_some_and(|n| self.base.board.sites[n].mounted() && self.base.board.sites[n].manned())
    }

    pub(crate) fn covered(&self, i: usize) -> bool {
        self.inside(i).is_some_and(|n| self.base.board.sites[n].covered())
    }

    pub(crate) fn outlook(&self, i: usize, toward: [i32; 2]) -> [i32; 2] {
        self.inside(i).map_or(self.position[i], |n| self.base.board.sites[n].edge(toward, 4 * ONE))
    }

    pub(crate) fn arms(&self, i: usize) -> Arms {
        let own = self.kind[i].arms();
        let Some(n) = self.inside(i) else { return own };
        let site = &self.base.board.sites[n];
        if site.make == Make::Bunker {
            return Arms { range: own.range + HIGH + 2 * ONE as i64, odds: own.odds + 12, ..own };
        }
        arms::posted(self.kind[i], site.topped())
    }

    fn lower(&mut self, n: usize) {
        let site = &mut self.base.board.sites[n];
        if site.make != Make::Tower || site.guard.is_some() || site.doomed || !site.alive() {
            return;
        }
        if site.topped() {
            let lost = site.price_of(POST);
            site.level -= 1;
            site.paid -= lost;
            site.health = site.health.min(site.most());
            site.melted = site.melted.min(site.most() - site.health);
        } else if site.rising && site.level + 1 == POST {
            let back = std::mem::take(&mut site.extra);
            site.rising = false;
            let army = site.army as usize;
            self.base.board.plastic[army] += back;
        }
    }

    pub(crate) fn enter(&mut self, army: u8, n: usize, units: &[u16]) {
        let at = self.base.board.sites[n].at;
        let fit = |u: &u16| self.base.board.sites[n].admits(self.kind[*u as usize]) && self.inside(*u as usize).is_none();
        let mut chosen: Vec<u16> = units.iter().copied().filter(fit).collect();
        if chosen.is_empty() {
            return;
        }
        chosen.sort_by_key(|&u| (self.away(u as usize, at), u));
        chosen.truncate(self.base.board.sites[n].room());
        for i in 0..self.post.len() {
            if self.post[i] == n as u16 && self.army_of[i] == army && self.inside(i).is_none() {
                self.post[i] = ALONE;
            }
        }
        chosen.into_iter().for_each(|u| self.approach(u, n));
    }

    fn gate(&self, n: usize) -> [i32; 2] {
        let site = &self.base.board.sites[n];
        let door = site.door();
        self.beside_site(site, door, door).unwrap_or(door)
    }

    fn approach(&mut self, u: u16, n: usize) {
        let door = self.gate(n);
        self.post[u as usize] = n as u16;
        self.go(u, door, door);
    }

    pub(crate) fn dismiss(&mut self, n: usize) {
        if self.base.board.sites[n].make == Make::Bunker {
            return self.evict(n, false);
        }
        let door = self.open_spot(self.base.board.sites[n].door(), 0);
        let site = &mut self.base.board.sites[n];
        if site.guard.is_some() && !site.leaving {
            (site.leaving, site.step) = (true, door);
        }
    }

    fn board_tower(&mut self, i: usize, n: usize) {
        let site = &mut self.base.board.sites[n];
        site.who = self.kind[i];
        (site.guard, site.climb, site.leaving, site.step) = (Some(i as u16), 0, false, self.position[i]);
        self.aim[i] = site.at;
        self.release(i);
        self.route[i] = 0;
        self.users[0] += 1;
        self.velocity[i] = [0; 2];
        self.target[i] = ALONE;
        self.settle[i] = 0;
        self.bold[i] = false;
    }

    pub(crate) fn tend(&mut self) {
        for n in 0..self.base.board.sites.len() {
            self.lower(n);
            let site = &mut self.base.board.sites[n];
            let Some(u) = site.guard else { continue };
            if !site.leaving {
                site.climb = (site.climb + 1).min(CLIMB);
                continue;
            }
            site.climb = site.climb.saturating_sub(1);
            if site.climb > 0 {
                continue;
            }
            (site.guard, site.leaving) = (None, false);
            let (i, step, front) = (u as usize, site.step, site.front());
            self.post[i] = ALONE;
            self.position[i] = step;
            self.aim[i] = step;
            self.lift[i] = [0; 2];
            self.front[i] = front;
        }
        for i in 0..self.post.len() {
            let n = self.post[i] as usize;
            if self.post[i] == ALONE || !self.alive[i] || self.inside(i).is_some() {
                continue;
            }
            let site = self.base.board.sites[n];
            if !site.welcomes() {
                self.post[i] = ALONE;
            } else if self.away(i, self.aim[i]) < if self.aim[i] == site.door() { HAND } else { 2 * HAND } && self.away(i, site.edge(self.position[i], 0)) < 4 * HAND {
                if site.make == Make::Bunker { self.man(i, n) } else { self.board_tower(i, n) }
            } else if (self.tick + i as u64).is_multiple_of(100) {
                self.approach(i as u16, n);
            }
        }
    }

    pub(crate) fn perch(&mut self, i: usize) -> bool {
        let Some(n) = self.inside(i) else { return false };
        let site = self.base.board.sites[n];
        if site.make == Make::Bunker {
            self.peer(i, n);
            return true;
        }
        let (climb, foot) = (site.climb as i32, site.foot());
        let mix = |a: [i32; 2], b: [i32; 2], part: i32, whole: i32| [0, 1].map(|k| a[k] + (b[k] - a[k]) * part / whole);
        let look = if climb < CLIMB as i32 {
            site.front().map(|v| -v)
        } else if let Some(p) = self.aimed(&self.previous, site.at, if self.target[i] == ALONE { self.prey[i] } else { self.target[i] }) {
            unit((p[0] - site.at[0]) as i64, (p[1] - site.at[1]) as i64)
        } else {
            site.front()
        };
        self.turn(i, look);
        let stand = if site.mounted() { [0, 1].map(|k| site.at[k] - self.facing[i][k] * BEHIND / ONE) } else { site.at };
        let (place, lift) = match climb {
            t if t < WALK => (mix(site.step, foot, t, WALK), 0),
            t if t < WALK + RUNGS => (foot, DECK * (t - WALK) / RUNGS),
            t => (mix(foot, stand, t - WALK - RUNGS, CLIMB as i32 - WALK - RUNGS), DECK),
        };
        let moving = climb < CLIMB as i32;
        self.position[i] = place;
        self.lift[i] = [self.lift[i][1], lift as u16];
        self.velocity[i] = [0; 2];
        let s = self.stride[i][1] & 2047;
        self.stride[i] = [s, s + if moving { 170 } else { 0 }];
        let g = self.gait[i][1];
        self.gait[i] = [g, if moving { (g + 40).min(170) } else { (g - 40).max(0) }];
        true
    }

    pub(crate) fn turn(&mut self, i: usize, look: [i32; 2]) {
        let was = self.facing[i];
        self.facing_before[i] = was;
        let agree = (was[0] * look[0] + was[1] * look[1]) / ONE;
        let bend = if agree < -900 { [-was[1], was[0]] } else { look };
        let turned = unit((was[0] * 3 + bend[0]) as i64, (was[1] * 3 + bend[1]) as i64);
        self.facing[i] = if turned == [0, 0] { was } else { turned };
    }

    pub(crate) fn garrison(&mut self, army: u8) {
        for n in 0..self.base.board.sites.len() {
            let site = self.base.board.sites[n];
            if site.army != army || !site.welcomes() || self.post.iter().filter(|p| **p == n as u16).count() >= if site.make == Make::Bunker { CREW } else { 1 } {
                continue;
            }
            let wanted = if self.outgunned(army) { Kind::Bazooka } else { Kind::Soldier };
            let fit = |i: &usize| self.army_of[*i] == army && site.admits(self.kind[*i]) && (matches!(self.kind[*i], Kind::Soldier | Kind::Grenadier | Kind::Gunner) || self.kind[*i] == wanted) && self.away(*i, site.at) < 70 * ONE as i64;
            let own: Vec<usize> = self.fighters().filter(fit).collect();
            if own.len() < 4 {
                continue;
            }
            let Some(&i) = own.iter().min_by_key(|&&i| (site.make == Make::Tower && wanted == Kind::Bazooka && self.kind[i] != wanted, self.away(i, site.at), i)) else { continue };
            self.command(&Order { army, units: vec![i as u16], act: Act::Enter { site: n as u16 } });
        }
    }
}
