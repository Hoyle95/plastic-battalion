use crate::sight::{self, SIGHT_X, SIGHT_Z};
use crate::{EDGE, HALF_X, HALF_Z, ONE, Obstacle, unit};

const CELL: i32 = 2 * ONE;
const WIDTH: i32 = HALF_X;
const DEPTH: i32 = HALF_Z;
const CLEARANCE: i32 = ONE + ONE / 2;
const WALL: u32 = u32::MAX >> 1;
const PLAIN: u32 = 1 << 31;
const RINGS: usize = 32;
const POCKET: usize = 40;
const AROUND: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];

pub struct Ground {
    state: Vec<u8>,
    ways: Vec<u8>,
    pub walls: Vec<bool>,
}

pub struct Field {
    pub goal: [i32; 2],
    cost: Vec<u32>,
}

fn cell(p: [i32; 2]) -> usize {
    let x = ((p[0] + HALF_X * ONE) / CELL).clamp(0, WIDTH - 1);
    let z = ((p[1] + HALF_Z * ONE) / CELL).clamp(0, DEPTH - 1);
    (x + z * WIDTH) as usize
}

fn middle(x: i32, z: i32) -> [i32; 2] {
    [x * CELL + CELL / 2 - HALF_X * ONE, z * CELL + CELL / 2 - HALF_Z * ONE]
}

impl Ground {
    pub fn new(obstacles: &[Obstacle]) -> Ground {
        let mut state = vec![0u8; (WIDTH * DEPTH) as usize];
        for z in 0..DEPTH {
            for x in 0..WIDTH {
                let p = middle(x, z);
                if p[0].abs() > HALF_X * ONE - EDGE || p[1].abs() > HALF_Z * ONE - EDGE {
                    state[(x + z * WIDTH) as usize] = 2;
                }
            }
        }
        for o in obstacles {
            let [low, high] = o.bounds(CLEARANCE + 3 * CELL).map(|p| cell(p) as i32);
            for z in low / WIDTH..=high / WIDTH {
                for x in low % WIDTH..=high % WIDTH {
                    let (p, s) = (middle(x, z), &mut state[(x + z * WIDTH) as usize]);
                    if *s < 2 && o.covers(p[0], p[1], CLEARANCE + 3 * CELL) {
                        *s = if o.covers(p[0], p[1], CLEARANCE) { 2 } else { 1 };
                    }
                }
            }
        }
        let mut seen: Vec<bool> = state.iter().map(|s| *s == 2).collect();
        let mut pocket = Vec::new();
        for from in 0..state.len() {
            if seen[from] {
                continue;
            }
            pocket.clear();
            pocket.push(from);
            seen[from] = true;
            let mut next = 0;
            while let Some(&at) = pocket.get(next) {
                next += 1;
                let (x, z) = (at as i32 % WIDTH, at as i32 / WIDTH);
                for (dx, dz) in &AROUND[..4] {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx < 0 || nz < 0 || nx >= WIDTH || nz >= DEPTH || seen[(nx + nz * WIDTH) as usize] {
                        continue;
                    }
                    seen[(nx + nz * WIDTH) as usize] = true;
                    pocket.push((nx + nz * WIDTH) as usize);
                }
            }
            if pocket.len() < POCKET {
                pocket.iter().for_each(|&at| state[at] = 2);
            }
        }
        let mut walls = vec![false; SIGHT_X * SIGHT_Z];
        for o in obstacles {
            let [low, high] = o.bounds(0).map(sight::cell);
            for z in low / SIGHT_X..=high / SIGHT_X {
                for x in low % SIGHT_X..=high % SIGHT_X {
                    let p = sight::middle(x, z);
                    walls[x + z * SIGHT_X] |= o.covers(p[0], p[1], ONE / 2);
                }
            }
        }
        let shut = |x: i32, z: i32| x < 0 || z < 0 || x >= WIDTH || z >= DEPTH || state[(x + z * WIDTH) as usize] == 2;
        let ways = (0..WIDTH * DEPTH).map(|at| {
            let (x, z) = (at % WIDTH, at / WIDTH);
            let open = |n: &usize| {
                let (dx, dz) = AROUND[*n];
                !shut(x + dx, z + dz) && !shut(x + dx, z) && !shut(x, z + dz)
            };
            let straight = |n: &usize| !shut(x + AROUND[*n].0, z + AROUND[*n].1);
            (0..4).filter(straight).chain((4..8).filter(open)).fold(0, |all, n| all | 1 << n)
        }).collect();
        Ground { state, ways, walls }
    }

    pub fn open(&self, p: [i32; 2]) -> bool {
        p[0].abs() <= HALF_X * ONE - EDGE && p[1].abs() <= HALF_Z * ONE - EDGE && self.state[cell(p)] != 2
    }

    pub fn sees(&self, a: [i32; 2], b: [i32; 2]) -> bool {
        let (dx, dz) = ((b[0] - a[0]) as i64, (b[1] - a[1]) as i64);
        let steps = (dx.abs().max(dz.abs()) * 2 / CELL as i64 + 1) as i32;
        let step = [(dx * 256 / steps as i64) as i32, (dz * 256 / steps as i64) as i32];
        (1..=steps).all(|i| self.state[cell([a[0] + step[0] * i / 256, a[1] + step[1] * i / 256])] != 2)
    }
}

impl Field {
    pub fn new(ground: &Ground, goal: [i32; 2]) -> Field {
        let state = &ground.state;
        let size = state.len();
        let mut cost = vec![WALL; size];
        let mut rings: [Vec<u32>; RINGS] = Default::default();
        cost[cell(goal)] = 0;
        rings[0].push(cell(goal) as u32);
        let (mut c, mut waiting) = (0u32, 1);
        while waiting > 0 {
            let Some(at) = rings[c as usize % RINGS].pop() else {
                c += 1;
                continue;
            };
            waiting -= 1;
            if c > cost[at as usize] {
                continue;
            }
            let mut ways = ground.ways[at as usize];
            while ways != 0 {
                let n = ways.trailing_zeros() as usize;
                ways &= ways - 1;
                let next = (at as i32 + AROUND[n].0 + AROUND[n].1 * WIDTH) as usize;
                let total = c + if n < 4 { 10 } else { 14 } + state[next] as u32 * 4;
                if total < cost[next] {
                    cost[next] = total;
                    rings[total as usize % RINGS].push(next as u32);
                    waiting += 1;
                }
            }
        }
        for (c, s) in cost.iter_mut().zip(state) {
            *c |= if *s == 0 { PLAIN } else { 0 };
        }
        Field { goal, cost }
    }

    pub fn lane(&self, p: [i32; 2]) -> [i32; 2] {
        let at = cell(p);
        let (x, z) = (at as i32 % WIDTH, at as i32 / WIDTH);
        let cost = |x: i32, z: i32| if x < 0 || z < 0 || x >= WIDTH || z >= DEPTH { WALL } else { self.cost[(x + z * WIDTH) as usize] & !PLAIN };
        let whole = |(dx, dz): &(i32, i32)| *dx == 0 || *dz == 0 || cost(x + dx, z) != WALL && cost(x, z + dz) != WALL;
        let next = AROUND.into_iter().filter(whole).map(|(dx, dz)| (cost(x + dx, z + dz), dx, dz)).min_by_key(|n| n.0);
        match next.filter(|n| n.0 < cost(x, z)) {
            Some((_, dx, dz)) => {
                let own = middle(x, z);
                let to = middle(x + dx, z + dz);
                let off = if dx == 0 { (p[0] - own[0]).abs() } else if dz == 0 { (p[1] - own[1]).abs() } else { ((p[0] - own[0]) * dz - (p[1] - own[1]) * dx).abs() };
                let to = if off > ONE / 2 { own } else { to };
                unit((to[0] - p[0]) as i64, (to[1] - p[1]) as i64)
            }
            None => [0, 0],
        }
    }

    pub fn direction(&self, p: [i32; 2]) -> [i32; 2] {
        let at = cell(p);
        let (x, z) = (at as i32 % WIDTH, at as i32 / WIDTH);
        let own = self.cost[at] & !PLAIN;
        let mut pull = [0i64; 2];
        let mut best = own;
        let mut lowest = [0i32; 2];
        for (dx, dz) in AROUND {
            let (nx, nz) = (x + dx, z + dz);
            if nx < 0 || nz < 0 || nx >= WIDTH || nz >= DEPTH {
                continue;
            }
            let c = self.cost[(nx + nz * WIDTH) as usize] & !PLAIN;
            if c == WALL {
                continue;
            }
            if c < best {
                best = c;
                lowest = [dx, dz];
            }
            if own != WALL {
                let gain = own as i64 - c as i64;
                pull[0] += dx as i64 * gain;
                pull[1] += dz as i64 * gain;
            }
        }
        let smooth = unit(pull[0], pull[1]);
        if self.cost[at] & PLAIN != 0 {
            return smooth;
        }
        let sharp = unit(lowest[0] as i64, lowest[1] as i64);
        unit((smooth[0] + sharp[0] * 2) as i64, (smooth[1] + sharp[1] * 2) as i64)
    }
}
