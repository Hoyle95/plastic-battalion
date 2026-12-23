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

const TRUCKS: [u16; 3] = [12, 13, 14];

fn crew(units: &[u16], act: Act) -> Order {
    Order { army: 0, units: units.to_vec(), act }
}

fn barracks() -> Act {
    Act::Build { make: Make::Barracks as u8, x: -96 * ONE, z: 34 * ONE }
}

fn until_ready(world: &mut World, site: usize) -> u32 {
    for t in 0..6000 {
        if world.board().sites[site].ready() {
            return t;
        }
        world.step(&[]);
    }
    panic!("never finished: {:?}", world.board().sites[site]);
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
    world.step(&[crew(&TRUCKS, barracks())]);
    assert_eq!(world.board().sites.len(), 3);
    assert_eq!(world.board().plastic[0], 400);
    until_ready(&mut world, 2);
    let site = world.board().sites[2];
    assert_eq!((site.paid, site.health), (200, 6000));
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
fn more_trucks_build_faster() {
    let times = [1, 2, 3].map(|n| {
        let mut world = begin([false; 2]);
        world.step(&[crew(&TRUCKS[..n], barracks())]);
        until_ready(&mut world, 2)
    });
    println!("one, two and three trucks: {times:?} steps");
    assert!(times[0] > times[1] && times[1] > times[2]);
}

#[test]
fn trucks_can_join_in_later() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS[..1], barracks())]);
    for _ in 0..100 {
        world.step(&[]);
    }
    world.step(&[crew(&TRUCKS[1..], Act::Work { site: 2 })]);
    assert!(world.board().hoses.iter().filter(|h| h.work == Some(2)).count() == 3);
    until_ready(&mut world, 2);
    for _ in 0..400 {
        world.step(&[]);
    }
    assert!(world.board().hoses.iter().all(|h| h.work.is_none()));
}

#[test]
fn building_uses_exactly_its_price() {
    let mut world = begin([false; 2]);
    let total = |w: &World| {
        let b = w.board();
        let loads: i32 = b.hoses.iter().filter(|h| TRUCKS.contains(&h.unit)).map(|h| h.load).sum();
        b.plastic[0] + b.sites[2].paid + loads
    };
    world.step(&[crew(&TRUCKS, barracks())]);
    let mut made = 0;
    while !world.board().sites[2].ready() {
        let before = total(&world);
        world.step(&[]);
        let rise = total(&world) - before;
        assert!((0..=1).contains(&rise), "{rise}");
        made += rise;
    }
    assert_eq!(total(&world), 400 + made);
}

#[test]
fn a_site_can_be_cancelled() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS, barracks())]);
    while world.board().sites[2].paid < 60 {
        world.step(&[]);
    }
    let (paid, before) = (world.board().sites[2].paid, world.board().plastic[0]);
    world.step(&[give(Act::Cancel { site: 2 })]);
    assert!(!world.board().sites[2].alive());
    assert!(world.board().plastic[0] >= before + paid - 6);
    for _ in 0..200 {
        world.step(&[]);
    }
    assert!(world.board().hoses.iter().all(|h| h.work.is_none()));
}

#[test]
fn one_crew_builds_several_things() {
    let mut world = begin([false; 2]);
    let tower = |z: i32| crew(&TRUCKS, Act::Build { make: Make::Tower as u8, x: -96 * ONE, z: z * ONE });
    world.step(&[tower(20), tower(34), tower(48)]);
    assert_eq!(world.board().sites.len(), 5);
    for n in 2..5 {
        until_ready(&mut world, n);
    }
}

#[test]
fn bad_orders_do_nothing() {
    let mut world = begin([false; 2]);
    let build = |make, x, z| crew(&TRUCKS, Act::Build { make, x, z });
    world.step(&[
        build(1, 100 * ONE, 0),
        build(1, HOME[0], HOME[1]),
        build(9, -96 * ONE, 34 * ONE),
        build(1, i32::MIN, i32::MAX),
        build(1, i32::MAX, 0),
        give(barracks()),
        crew(&[0, 1, 15], barracks()),
        crew(&TRUCKS, Act::Work { site: 0 }),
        crew(&TRUCKS, Act::Work { site: 1 }),
        crew(&TRUCKS, Act::Work { site: 99 }),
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
        let orders = if t == 0 { vec![crew(&TRUCKS, barracks())] } else { vec![give(Act::Train { site: 2 })] };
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
    assert_eq!(a.checksum(), 0x552cfc095a30bb73);
}

#[test]
fn soldiers_step_out_of_a_new_building() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS, Act::Build { make: Make::Barracks as u8, x: -98 * ONE, z: 34 * ONE })]);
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
#[ignore]
fn neither_side_has_the_edge() {
    let next = std::sync::atomic::AtomicU64::new(0);
    let ends = std::sync::Mutex::new(Vec::new());
    let play = || loop {
        let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if n >= 96 {
            return;
        }
        let mut world = World::with_bases(&scenery(), &piles(), HOME, 31 + n * 991, [true; 2]);
        let end = (0..60000).find_map(|t| {
            world.step(&[]);
            world.board().over.map(|army| (t / 1200, army))
        });
        ends.lock().unwrap().push(end);
    };
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(play);
        }
    });
    let mut ends: Vec<_> = ends.into_inner().unwrap().into_iter().flatten().collect();
    ends.sort_unstable();
    let green = ends.iter().filter(|e| e.1 == 0).count();
    println!("fair: {} finished, green won {green}, minutes {} to {}, middle {}", ends.len(), ends[0].0, ends[ends.len() - 1].0, ends[ends.len() / 2].0);
    assert!(ends.len() == 96 && (30..=66).contains(&green));
}

#[test]
fn broken_things_become_pools_worth_less() {
    let mut world = begin([true; 2]);
    let pools = |w: &World| w.board().piles.iter().filter(|p| p.scrap).map(|p| (p.at, p.amount)).collect::<Vec<_>>();
    let (mut made, mut drunk) = (0, 0);
    let mut before = pools(&world);
    for _ in 0..40000 {
        world.step(&[]);
        let after = pools(&world);
        for (n, &(at, amount)) in after.iter().enumerate() {
            let old = before.get(n).filter(|b| b.0 == at).map_or(0, |b| b.1);
            made += (amount - old).max(0);
            if old > 0 && amount == 0 {
                drunk += 1;
            }
        }
        before = after;
        let now = world.board().count;
        assert!(world.board().hoses.len() as i32 <= now[0] as i32 + now[1] as i32);
        if world.board().over.is_some() {
            break;
        }
    }
    println!("pools: {made} plastic spilt, {drunk} pools emptied, {} left", before.iter().filter(|p| p.1 > 0).count());
    assert!(world.board().over.is_some() && made > 0 && drunk > 0);
    assert!(sim::SCRAP * 2 < Kind::Soldier.cost() && 30 + sim::TANK / 2 < Kind::Truck.cost() && 30 + sim::LOAD / 2 < Kind::Truck.cost());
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
