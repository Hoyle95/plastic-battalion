use crate::*;

pub const HIGH: i32 = 13 * ONE;
pub const CRUISE: i32 = 26 * ONE;
pub const CALLS: [(&str, i32); 2] = [("Paratroops", 240), ("Bombing run", 280)];
pub const COOL: u16 = 1200;
const TOP: i64 = 800;
const BERTH: i64 = 9 * ONE as i64;
pub const GLIDE: i32 = 3500;
const HULL: i32 = 150;
const SINK: u16 = 340;
const JUMP: u16 = 16 * ONE as u16;
const LOADS: [(u8, i32); 2] = [(8, 3 * ONE), (9, 5 * ONE)];
const DROP: u64 = 14;
pub(crate) const FLAK: i64 = 60 * ONE as i64;
const FLAK_REST: u8 = 12;
const FLAK_HARM: i32 = 50;
const TOUCH: i64 = 4 * ONE as i64;

#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub army: u8,
    pub what: u8,
    pub at: [i32; 2],
    pub goal: [i32; 2],
    pub way: i32,
    pub health: i32,
    pub left: u8,
    pub by: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct Radio {
    pub unit: u16,
    pub wait: u16,
}

impl World {
    pub(crate) fn flying(&self, i: usize) -> bool {
        self.kind[i].class() == Class::Air
    }

    pub(crate) fn clear(&self, i: usize, target: u16, from: [i32; 2], to: [i32; 2]) -> bool {
        self.flying(i) || target & SITE == 0 && self.flying(target as usize) || self.ground.sees(from, to)
    }

    pub(crate) fn call(&mut self, army: u8, units: &[u16], what: u8, at: [i32; 2]) {
        let Some(&(_, cost)) = CALLS.get(what as usize) else { return };
        let inside = at[0].unsigned_abs() < (HALF_X * ONE) as u32 && at[1].unsigned_abs() < (HALF_Z * ONE) as u32;
        let board = &mut self.base.board;
        if !inside || !board.sees(army, at) || board.plastic[army as usize] < cost {
            return;
        }
        let Some(radio) = board.radios.iter_mut().find(|r| r.wait == 0 && units.contains(&r.unit)) else { return };
        radio.wait = COOL;
        let by = radio.unit;
        board.plastic[army as usize] -= cost;
        let way = ways(board.spot[army as usize])[0];
        board.planes.push(Plane { army, what, at: [-way * (HALF_X + 40) * ONE, at[1]], goal: at, way, health: HULL, left: LOADS[what as usize].0, by });
    }

    pub(crate) fn sail(&mut self) {
        for k in 0..self.base.board.radios.len() {
            let top = self.inside(self.base.board.radios[k].unit as usize).is_some_and(|n| self.base.board.sites[n].topped());
            let r = &mut self.base.board.radios[k];
            r.wait = r.wait.saturating_sub(1 + top as u16);
        }
        for k in 0..self.base.board.planes.len() {
            let plane = &mut self.base.board.planes[k];
            plane.at[0] += plane.way * GLIDE;
            let (all, gap) = LOADS[plane.what as usize];
            loop {
                let plane = &mut self.base.board.planes[k];
                let place = plane.goal[0] + plane.way * ((all - plane.left) as i32 * 2 - all as i32 + 1) * gap / 2;
                if plane.left == 0 || (plane.at[0] - place) * plane.way < 0 {
                    break;
                }
                plane.left -= 1;
                let (army, what, by) = (plane.army, plane.what, plane.by);
                let at = [place.clamp(-HALF_X * ONE + EDGE, HALF_X * ONE - EDGE), plane.goal[1]];
                if what == 0 {
                    if self.base.board.count[army as usize] < self.base.board.most
                        && let Some(u) = self.spawn(army, Kind::Soldier, at)
                    {
                        self.lift[u] = [JUMP; 2];
                    }
                } else {
                    self.shells.push(Shell { due: self.tick + DROP, at, from: by, army, kind: Kind::Mortar, high: false });
                    self.events.push(Event::Drop { at, army, ticks: DROP as u8 });
                }
            }
        }
        let far = (HALF_X + 60) * ONE;
        self.base.board.planes.retain(|p| p.at[0] * p.way < far);
    }

    pub(crate) fn guard_sky(&mut self) {
        for n in 0..self.base.board.sites.len() {
            let site = self.base.board.sites[n];
            if site.make != Make::Flak || !site.working() {
                continue;
            }
            self.base.board.sites[n].reload = site.reload.saturating_sub(1);
            let gap = |p: [i32; 2]| length((p[0] - site.at[0]) as i64, (p[1] - site.at[1]) as i64);
            let fliers = (0..self.position.len()).filter(|&i| self.alive[i] && self.flying(i) && self.foes(self.army_of[i], site.army) && self.spotted(site.army, i));
            let near = fliers.map(|i| (gap(self.position[i]), i)).min().filter(|f| f.0 < FLAK);
            let planes = self.base.board.planes.iter().enumerate().filter(|(_, p)| self.foes(p.army, site.army));
            let plane = planes.map(|(k, p)| (gap(p.at), k)).min().filter(|p| p.0 < FLAK);
            let Some(at) = plane.map(|p| self.base.board.planes[p.1].at).or(near.map(|f| self.position[f.1])) else { continue };
            let look = unit((at[0] - site.at[0]) as i64, (at[1] - site.at[1]) as i64);
            let site = &mut self.base.board.sites[n];
            site.aim = unit((site.aim[0] * 3 + look[0] * 2) as i64, (site.aim[1] * 3 + look[1] * 2) as i64);
            if site.aim == [0, 0] {
                site.aim = look;
            }
            if site.reload > 0 || site.aim[0] * look[0] + site.aim[1] * look[1] < 850 * ONE {
                continue;
            }
            site.reload = FLAK_REST;
            self.events.push(Event::Flak { site: n as u16, at, plane: plane.is_some() });
            if let Some((_, k)) = plane {
                let plane = &mut self.base.board.planes[k];
                plane.health -= FLAK_HARM;
                if plane.health <= 0 {
                    let (army, at) = (plane.army, plane.at);
                    self.events.push(Event::Down { at, army });
                    self.base.board.planes.remove(k);
                }
            } else if let Some((_, i)) = near {
                self.wound(i, FLAK_HARM, n as u16 | SITE, None);
            }
        }
    }

    pub(crate) fn falling(&mut self, i: usize) -> bool {
        if self.lift[i][1] == 0 || self.flying(i) || self.inside(i).is_some() {
            return false;
        }
        let now = self.lift[i][1];
        self.lift[i] = [now, now.saturating_sub(SINK)];
        self.position[i] = self.previous[i];
        self.velocity[i] = [0; 2];
        self.facing_before[i] = self.facing[i];
        true
    }

    pub(crate) fn drops(&self, i: usize) -> bool {
        self.lift[i][1] > 0 && !self.flying(i) && self.inside(i).is_none()
    }

    pub(crate) fn fly(&mut self, i: usize) {
        let here = self.previous[i];
        if self.settle[i] > 0 {
            self.settle[i] -= 1;
            self.aim[i] = here;
        }
        let foe = self.target[i];
        let hold = foe != ALONE && if self.prey[i] == ALONE { self.bold[i] } else { foe == self.prey[i] };
        let (ax, az) = ((self.aim[i][0] - here[0]) as i64, (self.aim[i][1] - here[1]) as i64);
        let far = length(ax, az);
        let pace = if hold { 0 } else { (far / 9).min(TOP) };
        let way = unit(ax, az);
        let mut want = way.map(|w| w as i64 * pace / ONE as i64);
        for u in (0..self.previous.len()).filter(|&u| u != i && self.alive[u] && self.flying(u)) {
            let (dx, dz) = ((here[0] - self.previous[u][0]) as i64, (here[1] - self.previous[u][1]) as i64);
            let gap = length(dx, dz);
            if gap >= BERTH {
                continue;
            }
            let out = if gap == 0 { [if i < u { ONE } else { -ONE }, 0] } else { unit(dx, dz) };
            want = [0, 1].map(|k| want[k] + out[k] as i64 * (BERTH - gap) / (10 * ONE as i64));
        }
        let v = [0, 1].map(|k| (self.velocity[i][k] as i64 + (want[k] - self.velocity[i][k] as i64) / 8) as i32);
        let edge = [HALF_X * ONE - EDGE, HALF_Z * ONE - EDGE];
        self.velocity[i] = v;
        self.position[i] = [0, 1].map(|k| (here[k] + v[k]).clamp(-edge[k], edge[k]));
        let high = self.lift[i][1];
        self.lift[i] = [high, (high + 260).min(HIGH as u16)];
        let look = match self.aimed(&self.previous, here, foe) {
            Some(p) => unit((p[0] - here[0]) as i64, (p[1] - here[1]) as i64),
            None if far > 3 * ONE as i64 => way,
            None => self.front[i],
        };
        self.turn(i, look);
        let lively = (length(v[0] as i64, v[1] as i64) * 255 / TOP).min(255) as i32;
        self.gait[i] = [self.gait[i][1], lively];
    }

    pub(crate) fn wind(&mut self, i: usize, target: u16) {
        let here = self.position[i];
        let Some(to) = self.aimed(&self.position, here, target) else { return };
        let away = length((to[0] - here[0]) as i64, (to[1] - here[1]) as i64);
        if away < TOUCH {
            return self.wound(i, i32::MAX / 2, i as u16, Some(here));
        }
        if self.bold[i] || self.prey[i] == target {
            (self.aim[i], self.settle[i]) = (to, 0);
        }
    }
}
