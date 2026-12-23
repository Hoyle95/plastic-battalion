use sim::{Act, HALF_X, HALF_Z, Kind, Make, ONE, Obstacle, Order, World};

const HOME: [i32; 2] = [-118 * ONE, 34 * ONE];

fn scenery() -> Vec<Obstacle> {
    let book = |x: i32, z: i32| Obstacle::Rect { x: x * ONE, z: z * ONE, half_x: 11 * ONE, half_z: 8 * ONE, cos: ONE, sin: 0 };
    vec![book(-40, -20), book(40, 20)]
}

fn piles() -> Vec<[i32; 2]> {
    [[-126, -6], [-84, 62], [-20, 50], [126, 6], [84, -62], [20, -50]].iter().map(|p| p.map(|v| v * ONE)).collect()
}

fn begin(ai: [bool; 2]) -> World {
    World::with_bases(&scenery(), &piles(), HOME, 5, ai)
}

fn give(act: Act) -> Order {
    Order { army: 0, units: Vec::new(), act }
}

#[test]
fn trucks_bring_plastic() {
    let mut world = begin([false; 2]);
    let before = world.board().plastic;
    for _ in 0..2400 {
        world.step(&[]);
    }
    let after = world.board().plastic;
    println!("two minutes: {before:?} to {after:?}");
    assert!((0..2).all(|a| after[a] > before[a] + 300));
}

#[test]
fn a_base_grows() {
    let mut world = begin([false; 2]);
    world.step(&[give(Act::Build { make: Make::Barracks as u8, x: -96 * ONE, z: 34 * ONE })]);
    assert_eq!(world.board().sites.len(), 3);
    assert_eq!(world.board().plastic[0], 200);
    for _ in 0..320 {
        world.step(&[]);
    }
    assert!(world.board().sites[2].ready());
    let before = world.board().count[0];
    for _ in 0..5 {
        world.step(&[give(Act::Train { site: 2 })]);
    }
    for _ in 0..400 {
        world.step(&[]);
    }
    assert_eq!(world.board().count[0], before + 5);
}

#[test]
fn bad_orders_do_nothing() {
    let mut world = begin([false; 2]);
    let build = |make, x, z| give(Act::Build { make, x, z });
    world.step(&[
        build(1, 100 * ONE, 0),
        build(1, HOME[0], HOME[1]),
        build(9, -96 * ONE, 34 * ONE),
        build(1, i32::MIN, i32::MAX),
        build(1, i32::MAX, 0),
        give(Act::Train { site: 1 }),
        give(Act::Train { site: 77 }),
        give(Act::Cancel { site: 0 }),
        give(Act::Rally { site: 0, x: i32::MIN, z: i32::MAX }),
        give(Act::Rally { site: 1, x: 0, z: 0 }),
        Order { army: 0, units: vec![0, 12, 13, 60000], act: Act::Gather { pile: 999 } },
        Order { army: 7, units: vec![1], act: Act::Build { make: 1, x: 0, z: 0 } },
        Order { army: 0, units: vec![1, 2], act: Act::March { x: i32::MIN, z: i32::MAX } },
    ]);
    assert_eq!(world.board().sites.len(), 2);
    assert_eq!(world.board().plastic, [400, 400]);
    for _ in 0..200 {
        world.step(&[]);
    }
}

fn play(ticks: u32) -> World {
    let mut world = begin([false, true]);
    for t in 0..ticks {
        let orders = if t == 0 { vec![give(Act::Build { make: Make::Barracks as u8, x: -96 * ONE, z: 34 * ONE })] } else { vec![give(Act::Train { site: 2 })] };
        world.step(&orders);
        for (i, p) in world.positions().iter().enumerate() {
            assert!(p[0].abs() <= HALF_X * ONE && p[1].abs() <= HALF_Z * ONE, "{i} at {p:?}");
        }
        if world.board().over.is_some() {
            break;
        }
    }
    world
}

#[test]
fn the_computer_wins_against_a_weak_player() {
    let start = std::time::Instant::now();
    let world = play(30000);
    let trucks = (0..world.len()).filter(|&i| world.alive(i) && world.kind(i) == Kind::Truck).count();
    let b = world.board();
    println!("over {:?}, {} made, now {:?}, {trucks} trucks, plastic {:?}, {} sites, {:?}", b.over, world.len(), b.count, b.plastic, b.sites.len(), start.elapsed());
    assert_eq!(b.over, Some(1));
}

#[test]
fn same_match_every_time() {
    let (a, b) = (play(6000), play(6000));
    println!("match {:#x}, {:?}", a.checksum(), a.board().count);
    assert_eq!(a.checksum(), b.checksum());
    assert_eq!(a.checksum(), 0xdcb314ed1b5015f0);
}

#[test]
fn soldiers_step_out_of_a_new_building() {
    let mut world = begin([false; 2]);
    world.step(&[give(Act::Build { make: Make::Barracks as u8, x: -98 * ONE, z: 34 * ONE })]);
    assert_eq!(world.board().sites.len(), 3);
    for _ in 0..200 {
        world.step(&[]);
    }
    let site = world.board().sites[2];
    let half = site.make.plan().half;
    let inside = (0..world.len()).filter(|&i| {
        let p = world.positions()[i];
        (p[0] - site.at[0]).abs() < half[0] && (p[1] - site.at[1]).abs() < half[1]
    });
    assert_eq!(inside.count(), 0);
}

#[test]
fn computers_finish_their_matches() {
    let matches: Vec<_> = (0..4u64).map(|n| {
        std::thread::spawn(move || {
            let mut world = World::with_bases(&scenery(), &piles(), HOME, 31 + n * 991, [true; 2]);
            for t in 0..60000 {
                world.step(&[]);
                if let Some(army) = world.board().over {
                    return Some((army, t / 1200));
                }
            }
            None
        })
    }).collect();
    let ends: Vec<_> = matches.into_iter().map(|m| m.join().unwrap()).collect();
    println!("ends {ends:?}");
    assert!(ends.iter().all(Option::is_some));
}

#[test]
fn the_trail_goes_round_things() {
    let mut world = begin([false; 2]);
    world.step(&[give(Act::Rally { site: 0, x: -20 * ONE, z: -20 * ONE })]);
    let trail = sim::walk(&scenery(), world.board(), &world.board().sites[0]);
    assert_eq!(trail.last(), Some(&[-20 * ONE, -20 * ONE]));
    for p in trail.windows(2) {
        assert!((p[0][0] - p[1][0]).abs() <= 2 * ONE && (p[0][1] - p[1][1]).abs() <= 2 * ONE);
        assert!(scenery().iter().all(|o| !o.covers(p[0][0], p[0][1], 0)), "{:?}", p[0]);
    }
}
