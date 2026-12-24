use sim::{Act, ONE, Order, Rules, World};

fn army(world: &World, side: u8) -> Vec<u16> {
    (0..world.len()).filter(|&i| world.army(i) == side && world.alive(i)).map(|i| i as u16).collect()
}

fn send(units: &[u16], x: i32, z: i32) -> Order {
    Order { army: 0, units: units.to_vec(), act: Act::March { x: x * ONE, z: z * ONE } }
}

fn gap(world: &World, a: u16, b: u16) -> i64 {
    let (a, b) = (world.positions()[a as usize], world.positions()[b as usize]);
    let (x, z) = ((a[0] - b[0]) as i64, (a[1] - b[1]) as i64);
    ((x * x + z * z) as u64).isqrt() as i64
}

fn nearest(world: &World) -> i64 {
    let (own, foes) = (army(world, 0), army(world, 1));
    own.iter().flat_map(|&a| foes.iter().map(move |&b| (a, b))).map(|(a, b)| gap(world, a, b)).min().unwrap_or(i64::MAX)
}

fn walk_in(ticks: u32) -> World {
    let mut world = World::new(200, &[], 3, Rules { roam: [false; 2], fight: true });
    world.step(&[send(&army(&world, 0), 120, 0)]);
    for _ in 0..ticks {
        world.step(&[]);
        assert!(nearest(&world) > 12 * ONE as i64, "soldiers ran into the enemy");
    }
    world
}

#[test]
fn soldiers_stop_and_shoot_when_an_enemy_is_ahead() {
    let world = walk_in(1500);
    assert!(army(&world, 0).len() > army(&world, 1).len());
}

#[test]
fn soldiers_can_still_run_away() {
    let mut world = walk_in(160);
    let own = army(&world, 0);
    let before: Vec<i32> = own.iter().map(|&u| world.positions()[u as usize][0]).collect();
    world.step(&[send(&own, -130, 0)]);
    for _ in 0..100 {
        world.step(&[]);
    }
    let alive = own.iter().zip(&before).filter(|(u, _)| world.alive(**u as usize));
    assert!(alive.clone().count() > 20);
    for (&u, &x) in alive {
        assert!(x - world.positions()[u as usize][0] > 20 * ONE, "{u} stayed");
    }
}

#[test]
fn friends_step_around_each_other() {
    let mut world = World::new(480, &[], 3, Rules { roam: [false; 2], fight: false });
    let all: Vec<u16> = army(&world, 0)[..160].to_vec();
    let (a, b) = all.split_at(80);
    world.step(&[send(a, -40, 50), send(b, 60, 50)]);
    for _ in 0..900 {
        world.step(&[]);
    }
    world.step(&[send(a, 60, 50), send(b, -40, 50)]);
    let mut overlaps = 0;
    for _ in 0..900 {
        world.step(&[]);
        overlaps += all.iter().enumerate().flat_map(|(n, &a)| all[n + 1..].iter().map(move |&b| (a, b))).filter(|&(a, b)| gap(&world, a, b) < 1330).count();
    }
    let home = all.iter().filter(|&&u| world.gap(u as usize) < 2 * ONE as i64).count();
    println!("{overlaps} overlaps, {home} in place");
    assert!(overlaps < 400, "{overlaps} overlaps");
    assert!(home > 145, "{home} in place");
}

#[test]
fn nobody_shoots_while_walking() {
    let mut world = World::new(240, &[], 5, Rules { roam: [false; 2], fight: true });
    let foes = army(&world, 1);
    world.step(&[send(&army(&world, 0), 120, 40), Order { army: 1, units: foes, act: Act::Hunt { x: -90 * ONE, z: 0 } }]);
    let (mut shots, mut walking) = (0, 0);
    let mut was = world.positions().to_vec();
    for _ in 0..1200 {
        world.step(&[]);
        for event in world.events() {
            if let sim::Event::Shot { from, .. } = event {
                let (a, b) = (world.positions()[*from as usize], was[*from as usize]);
                shots += 1;
                walking += ((a[0] - b[0]).abs() + (a[1] - b[1]).abs() > 220) as usize;
            }
        }
        was = world.positions().to_vec();
    }
    println!("{walking} of {shots} shots while walking");
    assert!(shots > 300 && walking * 50 < shots);
}
