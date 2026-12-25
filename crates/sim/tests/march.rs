use sim::{Act, HALF_X, HALF_Z, ONE, Obstacle, Order, Rules, SPACING, World};

fn clutter() -> Vec<Obstacle> {
    vec![
        Obstacle::Circle { x: -20 * ONE, z: 10 * ONE, radius: 6 * ONE },
        Obstacle::Circle { x: 40 * ONE, z: -30 * ONE, radius: 4 * ONE },
        Obstacle::Rect { x: 10 * ONE, z: -5 * ONE, half_x: 11 * ONE, half_z: 8 * ONE, cos: 1003, sin: 203 },
    ]
}

const PEACE: Rules = Rules { roam: [true; 2], fight: false };
const HOLD: Rules = Rules { roam: [false; 2], fight: false };
const WAR: Rules = Rules { roam: [false, true], fight: true };

fn living(world: &World, side: usize) -> usize {
    army(world, side).iter().filter(|&&u| world.alive(u as usize)).count()
}

fn army(world: &World, army: usize) -> Vec<u16> {
    (0..world.len()).filter(|i| i / 48 % 2 == army).map(|i| i as u16).collect()
}

fn send(units: Vec<u16>, x: i32, z: i32) -> Order {
    Order { army: 0, units, act: Act::March { x: x * ONE, z: z * ONE } }
}

fn march(units: usize, ticks: u32) -> World {
    let mut world = World::new(units, &clutter(), 7, PEACE);
    for t in 0..ticks {
        let orders = if t == 100 { vec![send(army(&world, 0), 60, 20)] } else { Vec::new() };
        world.step(&orders);
    }
    world
}

#[test]
fn same_result_every_time() {
    let sums = [march(1000, 400).checksum(), march(1000, 400).checksum()];
    assert_eq!(sums[0], sums[1]);
    println!("checksum {:#x}", sums[0]);
    assert_eq!(sums[0], 0xe97ef20d2f331391);
}

#[test]
fn nobody_enters_an_obstacle_or_leaves_the_table() {
    let mut world = World::new(2000, &clutter(), 3, PEACE);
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
    let mut world = World::new(1000, &clutter(), 7, PEACE);
    let limit = (SPACING as i64 * 6 / 10).pow(2);
    let (mut close, mut looks) = (0, 0);
    for t in 0..1800 {
        let orders = if t == 100 { vec![send(army(&world, 0), 60, 20)] } else { Vec::new() };
        world.step(&orders);
        if t < 300 || t % 50 > 0 {
            continue;
        }
        looks += 1;
        let p = world.positions();
        for a in 0..p.len() {
            for b in a + 1..p.len() {
                let (x, z) = ((p[a][0] - p[b][0]) as i64, (p[a][1] - p[b][1]) as i64);
                close += (x * x + z * z < limit) as usize;
            }
        }
    }
    let usual = close / looks;
    println!("{usual} pairs too close");
    assert!(usual < world.len() / 10, "{usual} pairs overlap");
}

#[test]
fn an_ordered_army_arrives() {
    let world = march(400, 1000);
    let goal = [60 * ONE, 20 * ONE];
    let near = (0..world.len()).filter(|&i| world.army(i) == 0).filter(|&i| {
        let p = world.positions()[i];
        (p[0] - goal[0]).abs() < 40 * ONE && (p[1] - goal[1]).abs() < 40 * ONE
    });
    let army = (0..world.len()).filter(|&i| world.army(i) == 0).count();
    assert!(near.count() * 100 >= army * 97);
}

fn war(ticks: u32) -> World {
    let mut world = World::new(1000, &clutter(), 7, WAR);
    for t in 0..ticks {
        let orders = if t == 60 {
            vec![Order { army: 0, units: army(&world, 0), act: Act::Hunt { x: 60 * ONE, z: 20 * ONE } }]
        } else {
            Vec::new()
        };
        world.step(&orders);
    }
    world
}

#[test]
fn same_battle_every_time() {
    let (a, b) = (war(1200), war(1200));
    assert_eq!(a.checksum(), b.checksum());
    println!("battle {:#x}, left {} and {}", a.checksum(), living(&a, 0), living(&a, 1));
    assert_eq!(a.checksum(), 0xaa486e2faf3b9637);
}

#[test]
fn battles_end() {
    let world = war(8000);
    println!("left {} and {}", living(&world, 0), living(&world, 1));
    assert!(living(&world, 0) == 0 || living(&world, 1) == 0);
}

#[test]
fn nobody_dies_in_peace() {
    let world = march(1000, 600);
    assert!((0..world.len()).all(|i| world.alive(i)));
}

#[test]
fn only_the_chosen_go() {
    let mut world = World::new(400, &clutter(), 7, HOLD);
    let before = world.positions().to_vec();
    let chosen: Vec<u16> = (3..40).step_by(3).collect();
    let mut asked = chosen.clone();
    asked.extend([50, 51, 9999]);
    world.step(&[send(asked, 10, 60)]);
    for _ in 0..900 {
        world.step(&[]);
    }
    for (i, (a, b)) in before.iter().zip(world.positions()).enumerate() {
        let moved = (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
        if chosen.contains(&(i as u16)) {
            assert!((b[0] - 10 * ONE).abs() < 14 * ONE && (b[1] - 60 * ONE).abs() < 14 * ONE, "{i} at {b:?}");
        } else {
            assert!(moved < 6 * ONE, "{i} moved {moved}");
        }
    }
}

#[test]
fn halted_soldiers_stay() {
    let mut world = World::new(400, &clutter(), 7, HOLD);
    let all = army(&world, 0);
    world.step(&[send(all.clone(), 100, 0)]);
    for _ in 0..80 {
        world.step(&[]);
    }
    world.step(&[Order { army: 0, units: all.clone(), act: Act::Halt }]);
    let before = world.positions().to_vec();
    for _ in 0..200 {
        world.step(&[]);
    }
    let furthest = all.iter().map(|&u| {
        let (a, b) = (before[u as usize], world.positions()[u as usize]);
        (a[0] - b[0]).abs().max((a[1] - b[1]).abs())
    });
    assert!(furthest.max().unwrap() < 5 * ONE);
}

#[test]
fn everyone_arrives_everywhere() {
    for (x, z) in [(10, -5), (148, 88), (-148, 0), (0, -88), (22, -5), (-20, 10)] {
        let mut world = World::new(1500, &clutter(), 7, HOLD);
        let all = army(&world, 0);
        let count = all.len();
        world.step(&[send(all.clone(), x, z)]);
        for _ in 0..1500 {
            world.step(&[]);
        }
        let home = all.iter().filter(|&&u| world.gap(u as usize) < 3 * ONE as i64).count();
        println!("{x},{z}: {home} of {count} in place");
        assert!(home * 100 >= count * 95);
    }
}

#[test]
#[ignore]
fn speed() {
    for (n, rules) in [(1000, PEACE), (5000, PEACE), (1000, WAR), (5000, WAR), (10000, WAR)] {
        let mut world = World::new(n, &clutter(), 3, rules);
        let start = std::time::Instant::now();
        for _ in 0..400 {
            world.step(&[]);
        }
        println!("{n} units: {:.3} ms a step", start.elapsed().as_secs_f64() * 1000.0 / 400.0);
        let start = std::time::Instant::now();
        world.step(&[send(army(&world, 0), 60, 20)]);
        println!("  order: {:.3} ms", start.elapsed().as_secs_f64() * 1000.0);
    }
}

#[test]
fn both_armies_are_the_same_size() {
    for count in [2, 100, 500, 1000, 2500, 5000] {
        let world = World::new(count, &[], 5, WAR);
        let mut units = Vec::new();
        world.view(&mut units);
        let tan = units.iter().filter(|u| u.army == 1).count();
        assert_eq!((units.len(), tan), (count, count / 2));
    }
}
