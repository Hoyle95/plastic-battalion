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
    pub units: Vec<UnitView>,
    pub version: u64,
    pub cost: f32,
    clock: f32,
}

impl Battle {
    pub fn new(count: usize, obstacles: &[Obstacle], version: u64) -> Battle {
        let (send, work) = channel::<Work>();
        let (finish, receive) = channel::<Done>();
        let mut world = World::new(count, obstacles, 20261222);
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
        Battle { send, receive, orders: Vec::with_capacity(8), units, version, cost: 0.0, clock: 0.0 }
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
            self.version += 1;
        }
    }

    pub fn blend(&self) -> f32 {
        self.clock / TICK
    }
}
