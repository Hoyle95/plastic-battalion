use sim::{Obstacle, Order, TICKS_PER_SECOND, UnitView, World};
use std::sync::mpsc::{Receiver, Sender, channel};

const TICK: f32 = 1.0 / TICKS_PER_SECOND as f32;

struct Work {
    space: Vec<UnitView>,
    orders: Vec<Order>,
}

struct Done {
    units: Vec<UnitView>,
    orders: Vec<Order>,
    cost: f32,
}

pub struct Battle {
    send: Sender<Work>,
    receive: Receiver<Done>,
    orders: Vec<Order>,
    chosen: Vec<bool>,
    pub units: Vec<UnitView>,
    pub version: u64,
    pub cost: f32,
    clock: f32,
}

impl Battle {
    pub fn new(count: usize, obstacles: &[Obstacle], version: u64, roam: [bool; 2]) -> Battle {
        let (send, work) = channel::<Work>();
        let (finish, receive) = channel::<Done>();
        let mut world = World::new(count, obstacles, 20261222, roam);
        let mut units = Vec::with_capacity(count);
        world.view(&mut units);
        std::thread::spawn(move || {
            while let Ok(Work { space: mut units, mut orders }) = work.recv() {
                let start = std::time::Instant::now();
                world.step(&orders);
                world.view(&mut units);
                orders.clear();
                let cost = start.elapsed().as_secs_f32() * 1000.0;
                if finish.send(Done { units, orders, cost }).is_err() {
                    break;
                }
            }
        });
        let _ = send.send(Work { space: Vec::with_capacity(count), orders: Vec::with_capacity(8) });
        Battle { send, receive, orders: Vec::with_capacity(8), chosen: vec![false; count], units, version, cost: 0.0, clock: 0.0 }
    }

    pub fn order(&mut self, order: Order) {
        self.orders.push(order);
    }

    pub fn update(&mut self, dt: f32) {
        self.clock = (self.clock + dt).min(TICK * 4.0);
        while self.clock >= TICK {
            let Ok(done) = self.receive.recv() else { return };
            self.clock -= TICK;
            self.cost += (done.cost - self.cost) * 0.1;
            let space = std::mem::replace(&mut self.units, done.units);
            let orders = std::mem::replace(&mut self.orders, done.orders);
            let _ = self.send.send(Work { space, orders });
            self.mark();
        }
    }

    fn mark(&mut self) {
        for (u, chosen) in self.units.iter_mut().zip(&self.chosen) {
            u.army = u.army & 127 | (*chosen as u8) << 7;
        }
        self.version += 1;
    }

    pub fn choose(&mut self, units: &[u16], add: bool) {
        if !add {
            self.chosen.fill(false);
        }
        for &u in units {
            self.chosen[u as usize] = true;
        }
        self.mark();
    }

    pub fn drop(&mut self, unit: u16) {
        self.chosen[unit as usize] = false;
        self.mark();
    }

    pub fn chosen(&self, unit: u16) -> bool {
        self.chosen[unit as usize]
    }

    pub fn count(&self) -> usize {
        self.chosen.iter().filter(|c| **c).count()
    }

    pub fn picked(&self) -> Vec<u16> {
        (0..self.chosen.len()).filter(|&i| self.chosen[i]).map(|i| i as u16).collect()
    }

    pub fn place(&self, i: usize) -> [f32; 2] {
        let (u, t) = (&self.units[i], self.blend());
        [u.from[0] + (u.to[0] - u.from[0]) * t, u.from[1] + (u.to[1] - u.from[1]) * t]
    }

    pub fn blend(&self) -> f32 {
        self.clock / TICK
    }
}
