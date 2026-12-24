use crate::*;
use std::collections::VecDeque;

const CROWD: usize = 230;
const FEWEST: usize = 10;
const TANKS: usize = 3;
const AFTER: u64 = 60;
const IDLE: i64 = 5 * ONE as i64;
const TEAM: usize = 24;

#[derive(Default)]
pub(crate) struct Waves {
    fallen: [VecDeque<(u64, u16)>; ARMIES],
}

impl World {
    pub fn with_waves(obstacles: &[Obstacle], seed: u64) -> World {
        let mut world = World::new(0, obstacles, seed, Rules { roam: [true; 2], fight: true });
        world.base.board.team = [0, 1, 0, 1];
        world.waves = Some(Waves::default());
        for deep in [128, 104, 76, 44] {
            for side in [0, 1, 0, 1, 0, 1] {
                world.send_wave(side, deep);
            }
        }
        world
    }

    pub(crate) fn bury(&mut self, i: usize) {
        if let Some(waves) = &mut self.waves {
            waves.fallen[self.army_of[i] as usize].push_back((self.tick, i as u16));
            self.base.board.guns.retain(|g| g.unit as usize != i);
        }
    }

    pub(crate) fn surge(&mut self) {
        if self.waves.is_none() || !self.tick.is_multiple_of(10) {
            return;
        }
        for side in 0..2 {
            let living = (0..self.len()).filter(|&i| self.alive[i] && self.army_of[i] & 1 == side).count();
            if living + FEWEST <= CROWD {
                self.send_wave(side, 5);
            }
            if self.tick.is_multiple_of(40) {
                self.rouse(side);
            }
        }
    }

    fn onward(&mut self, side: u8) -> [i32; 2] {
        let [way, _] = ways(side);
        let across = self.chance(2 * (HALF_Z as u64 - 16)) as i32 - HALF_Z + 16;
        [way * (20 + self.chance(80) as i32) * ONE, across * ONE]
    }

    fn rouse(&mut self, side: u8) {
        for army in [side, side + 2] {
            let idle = |&i: &usize| self.alive[i] && self.army_of[i] == army && self.target[i] == ALONE && self.gap(i) < IDLE;
            let Some(first) = (0..self.len()).find(idle) else { continue };
            let here = self.position[first];
            let near = |i: &usize| length((self.position[*i][0] - here[0]) as i64, (self.position[*i][1] - here[1]) as i64) < 24 * ONE as i64;
            let units: Vec<u16> = (first..self.len()).filter(idle).filter(near).take(TEAM).map(|i| i as u16).collect();
            let to = self.onward(side);
            self.march(units, to, true);
        }
    }

    fn send_wave(&mut self, side: u8, deep: i32) {
        let army = side + 2 * self.chance(2) as u8;
        let [way, _] = ways(army);
        let tanks = (0..self.len()).filter(|&i| self.alive[i] && self.army_of[i] & 1 == side && self.kind[i] == Kind::Tank).count();
        let theme = self.chance(7);
        let count = FEWEST + self.chance(TEAM as u64 - 8) as usize;
        let middle = self.chance(2 * (HALF_Z as u64 - 24)) as i32 - HALF_Z + 24;
        let mut units = Vec::with_capacity(count);
        for i in 0..count {
            let odd = self.chance(6);
            let kind = match (theme, i) {
                (6, 0) if tanks < TANKS => Kind::Tank,
                (1, _) if odd < 3 => Kind::Grenadier,
                (2, _) if odd < 2 => Kind::Bazooka,
                (3, _) if odd < 2 => Kind::Gunner,
                (4, 0..3) => Kind::Mortar,
                (5, 0..4) => Kind::Sniper,
                (_, _) if odd == 0 => [Kind::Grenadier, Kind::Bazooka, Kind::Gunner][self.chance(3)],
                _ => Kind::Soldier,
            };
            let (row, file) = ((i / FILE) as i32, (i % FILE) as i32 * 2 - FILE as i32 + 1);
            let at = [-way * ((HALF_X - deep) * ONE - row * SLOT), middle * ONE + file * SLOT / 2];
            units.extend(self.enlist(army, kind, at).map(|u| u as u16));
        }
        let to = self.onward(side);
        self.march(units, to, true);
    }

    fn enlist(&mut self, army: u8, kind: Kind, at: [i32; 2]) -> Option<usize> {
        let tick = self.tick;
        let spare = self.waves.as_mut().and_then(|w| w.fallen[army as usize].pop_front_if(|f| f.0 + AFTER < tick));
        let Some((_, u)) = spare else { return self.spawn(army, kind, at) };
        let i = u as usize;
        let at = self.open_spot(at, 0);
        let facing = [self.ways(army)[0] * ONE, 0];
        (self.position[i], self.previous[i], self.aim[i], self.velocity[i], self.drift[i]) = (at, at, at, [0; 2], [0; 2]);
        (self.facing[i], self.facing_before[i], self.front[i]) = (facing, facing, facing);
        (self.route[i], self.blind[i], self.settle[i], self.bold[i], self.squad_of[i]) = (0, 0, 0, false, ALONE);
        self.users[0] += 1;
        (self.alive[i], self.health[i], self.kind[i]) = (true, kind.health(), kind);
        (self.target[i], self.prey[i], self.post[i]) = (ALONE, ALONE, ALONE);
        (self.kick[i], self.wary[i], self.since[i]) = (0, 0, 255);
        (self.ready[i], self.act[i], self.lift[i], self.gait[i]) = ([0; 2], [0; 2], [0; 2], [0; 2]);
        if kind == Kind::Tank {
            self.base.board.guns.push(Gun { unit: u, from: facing, to: facing });
        }
        Some(i)
    }
}
