use sim::{HALF_X, HALF_Z, ONE, Obstacle, Order, SPACING, World};

fn clutter() -> Vec<Obstacle> {
    vec![
        Obstacle::Circle { x: -20 * ONE, z: 10 * ONE, radius: 6 * ONE },
        Obstacle::Circle { x: 40 * ONE, z: -30 * ONE, radius: 4 * ONE },
        Obstacle::Rect { x: 10 * ONE, z: -5 * ONE, half_x: 11 * ONE, half_z: 8 * ONE, cos: 1003, sin: 203 },
    ]
}

fn march(units: usize, ticks: u32) -> World {
    let mut world = World::new(units, &clutter(), 7);
    for t in 0..ticks {
        let orders = if t == 100 { vec![Order { army: 0, x: 60 * ONE, z: 20 * ONE }] } else { Vec::new() };
        world.step(&orders);
    }
    world
}

#[test]
fn same_result_every_time() {
    let sums = [march(1000, 400).checksum(), march(1000, 400).checksum()];
    assert_eq!(sums[0], sums[1]);
    println!("checksum {:#x}", sums[0]);
    assert_eq!(sums[0], 0xda10f80bc1929dd8);
}

#[test]
fn nobody_enters_an_obstacle_or_leaves_the_table() {
    let mut world = World::new(2000, &clutter(), 3);
    for _ in 0..600 {
        world.step(&[]);
        for p in world.positions() {
            assert!(p[0].abs() <= HALF_X * ONE && p[1].abs() <= HALF_Z * ONE);
            assert!(!clutter().iter().any(|o| o.covers(p[0], p[1], 0)), "{p:?}");
        }
    }
}

#[test]
fn soldiers_keep_apart() {
    let world = march(1000, 600);
    let p = world.positions();
    let limit = (SPACING as i64 * 6 / 10).pow(2);
    let mut close = 0;
    for a in 0..p.len() {
        for b in a + 1..p.len() {
            let (x, z) = ((p[a][0] - p[b][0]) as i64, (p[a][1] - p[b][1]) as i64);
            close += (x * x + z * z < limit) as usize;
        }
    }
    println!("{close} pairs too close");
    assert!(close < world.len() / 10, "{close} pairs overlap");
}

#[test]
fn an_ordered_army_arrives() {
    let world = march(400, 1000);
    let goal = [60 * ONE, 20 * ONE];
    let near = (0..world.len()).filter(|i| i / 48 % 2 == 0).filter(|&i| {
        let p = world.positions()[i];
        (p[0] - goal[0]).abs() < 40 * ONE && (p[1] - goal[1]).abs() < 40 * ONE
    });
    let army = (0..world.len()).filter(|i| i / 48 % 2 == 0).count();
    assert!(near.count() * 100 >= army * 97);
}

#[test]
#[ignore]
fn speed() {
    for n in [1000, 5000, 10000] {
        let mut world = World::new(n, &clutter(), 3);
        let start = std::time::Instant::now();
        for _ in 0..400 {
            world.step(&[]);
        }
        println!("{n} units: {:.3} ms a step", start.elapsed().as_secs_f64() * 1000.0 / 400.0);
    }
}
