use sim::{ARMIES, Act, Flow, HALF_X, HALF_Z, Kind, Make, ONE, Obstacle, Order, SITE, Skill, Start, World};

const HOME: [i32; 2] = [-118 * ONE, 34 * ONE];

fn scenery() -> Vec<Obstacle> {
    let book = |x: i32, z: i32| Obstacle::Rect { x: x * ONE, z: z * ONE, half_x: 11 * ONE, half_z: 8 * ONE, cos: ONE, sin: 0 };
    vec![book(-40, -20), book(40, 20)]
}

fn piles() -> Vec<[i32; 2]> {
    [[-126, -6], [-84, 62], [-20, 50], [126, 6], [84, -62], [20, -50]].iter().map(|p| p.map(|v| v * ONE)).collect()
}

fn seats(ai: [Skill; 2]) -> [Skill; ARMIES] {
    [ai[0], ai[1], Skill::Empty, Skill::Empty]
}

fn computers(ai: [bool; 2]) -> Start {
    Start { ai: seats(ai.map(|a| if a { Skill::Normal } else { Skill::Person })), trucks: 3, soldiers: 12, fog: false, ..Default::default() }
}

fn begin(ai: [bool; 2]) -> World {
    World::with_bases(&scenery(), &piles(), HOME, 5, computers(ai))
}

const TRUCKS: [u16; 3] = [12, 13, 14];

fn crew(units: &[u16], act: Act) -> Order {
    Order { army: 0, units: units.to_vec(), act }
}

fn barracks() -> Act {
    Act::Build { make: Make::Barracks as u8, turn: 0, x: -96 * ONE, z: 34 * ONE }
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
        world.step(&[give(Act::Train { site: 2, pick: 0 })]);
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
fn a_half_built_site_can_be_melted() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS, barracks())]);
    while world.board().sites[2].paid < 60 {
        world.step(&[]);
    }
    world.step(&[give(Act::Cancel { site: 2 })]);
    assert!(world.board().sites[2].alive());
    let paid = world.board().sites[2].paid;
    world.step(&[give(Act::Burn { target: 2 | SITE })]);
    for _ in 0..600 {
        world.step(&[]);
    }
    assert!(!world.board().sites[2].alive() && world.board().sites[2].paid == paid);
    assert!(world.board().hoses.iter().all(|h| h.work.is_none()));
}

#[test]
fn one_crew_builds_several_things() {
    let mut world = begin([false; 2]);
    let tower = |z: i32| crew(&TRUCKS, Act::Build { make: Make::Tower as u8, turn: 0, x: -96 * ONE, z: z * ONE });
    world.step(&[tower(20), tower(34), tower(48)]);
    assert_eq!(world.board().sites.len(), 5);
    for n in 2..5 {
        until_ready(&mut world, n);
    }
}

#[test]
fn placed_buildings_are_built_in_turn_by_themselves() {
    let mut world = begin([false; 2]);
    let tower = |z: i32| give(Act::Build { make: Make::Tower as u8, turn: 0, x: -96 * ONE, z: z * ONE });
    world.step(&[tower(20), tower(34), tower(48)]);
    assert_eq!(world.board().sites.len(), 5);
    let mut done = Vec::new();
    for _ in 0..12000 {
        world.step(&[]);
        let busy = world.board().hoses.iter().filter(|h| h.work.is_some() && world.army(h.unit as usize) == 0).count();
        assert!(busy <= 1, "only one truck should have changed to building");
        for n in 2..5 {
            if world.board().sites[n].ready() && !done.contains(&n) {
                done.push(n);
            }
        }
    }
    assert_eq!(done, [2, 3, 4]);
    assert!(world.board().hoses.iter().all(|h| h.work.is_none()));
    let had = world.board().plastic[0];
    for _ in 0..1200 {
        world.step(&[]);
    }
    assert!(world.board().plastic[0] > had + 140, "the trucks should be collecting again");
}

#[test]
fn a_stopped_builder_does_not_hold_up_a_new_building() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS[..1], Act::Duty { what: 1 })]);
    world.step(&[crew(&TRUCKS[..1], Act::Halt)]);
    world.step(&[give(barracks())]);
    until_ready(&mut world, 2);
}

#[test]
fn the_first_truck_builds_and_new_ones_collect() {
    let start = Start { ai: seats([Skill::Person; 2]), plastic: 5000, ..Start::default() };
    let mut world = World::with_bases(&scenery(), &piles(), HOME, 9, start);
    let duties = |w: &World| w.board().hoses.iter().filter(|h| h.unit != 1).map(|h| h.duty as u8).collect::<Vec<_>>();
    let [collect, build] = [sim::Duty::Collect as u8, sim::Duty::Build as u8];
    world.step(&[]);
    assert_eq!(duties(&world), [build]);
    world.step(&[give(Act::Train { site: 0, pick: 0 })]);
    (0..2000).find(|_| {
        world.step(&[]);
        duties(&world).len() == 2
    });
    assert_eq!(duties(&world), [build, collect]);
    world.step(&[give(barracks())]);
    until_ready(&mut world, 2);
    assert_eq!(duties(&world), [build, collect]);
}

#[test]
fn trucks_keep_to_their_job() {
    let mut world = begin([false; 2]);
    let working = |w: &World| TRUCKS.map(|t| w.board().hoses.iter().any(|h| h.unit == t && h.work.is_some()));
    world.step(&[crew(&TRUCKS[..1], Act::Duty { what: 0 }), crew(&[13, 14], Act::Duty { what: 1 }), give(barracks())]);
    for _ in 0..40 {
        world.step(&[]);
    }
    assert_eq!(working(&world), [false, true, true]);
    world.step(&[crew(&TRUCKS, Act::Duty { what: 0 })]);
    for _ in 0..400 {
        world.step(&[]);
        assert_eq!(working(&world), [false; 3]);
    }
    world.step(&[crew(&TRUCKS[..1], Act::Duty { what: 1 })]);
    until_ready(&mut world, 2);
}

#[test]
fn builders_without_plastic_fetch_their_own() {
    let mut world = World::with_bases(&scenery(), &piles(), HOME, 5, Start { plastic: 240, ..computers([false; 2]) });
    let tower = |x: i32, z: i32| crew(&TRUCKS, Act::Build { make: Make::Tower as u8, turn: 0, x: x * ONE, z: z * ONE });
    world.step(&[tower(-96, 20), tower(-96, 34), tower(-96, 48), tower(-84, 34)]);
    assert_eq!(world.board().sites.len(), 6);
    let mut straight = false;
    for _ in 0..20000 {
        let before = world.board().plastic[0];
        world.step(&[]);
        let b = world.board();
        if b.sites[2..].iter().all(|s| s.ready()) {
            break;
        }
        let wanted: i32 = b.sites[2..].iter().map(|s| s.wants()).sum();
        let carried: i32 = b.hoses.iter().filter(|h| TRUCKS.contains(&h.unit)).map(|h| h.load).sum();
        assert!(b.plastic[0] <= before + 1 || wanted <= carried + sim::LOAD, "builders took plastic home with {wanted} still to build");
        straight |= b.hoses.iter().any(|h| h.work.is_some() && matches!(h.flow, Some(Flow::Pile(_))));
    }
    assert!(straight && world.board().sites[2..].iter().all(|s| s.ready()));
}

#[test]
fn bad_orders_do_nothing() {
    let mut world = begin([false; 2]);
    let build = |make, x, z| crew(&TRUCKS, Act::Build { make, turn: 0, x, z });
    world.step(&[
        build(1, 100 * ONE, 0),
        build(1, HOME[0], HOME[1]),
        build(9, -96 * ONE, 34 * ONE),
        build(1, i32::MIN, i32::MAX),
        build(1, i32::MAX, 0),
        Order { army: 0, units: vec![0, 1, 60000], act: Act::Duty { what: 200 } },
        crew(&TRUCKS, Act::Duty { what: 200 }),
        give(Act::Upgrade { site: 0 }),
        give(Act::Upgrade { site: 1 }),
        give(Act::Build { make: Make::Garage as u8, turn: 0, x: -96 * ONE, z: 34 * ONE }),
        crew(&TRUCKS, Act::Work { site: 0 }),
        crew(&TRUCKS, Act::Work { site: 1 }),
        crew(&TRUCKS, Act::Work { site: 99 }),
        give(Act::Train { site: 1, pick: 0 }),
        give(Act::Train { site: 77, pick: 0 }),
        give(Act::Train { site: 0, pick: 9 }),
        give(Act::Cancel { site: 0 }),
        give(Act::Rally { site: 0, x: i32::MIN, z: i32::MAX }),
        give(Act::Rally { site: 1, x: 0, z: 0 }),
        Order { army: 0, units: vec![0, 12, 13, 60000], act: Act::Gather { pile: 999 } },
        Order { army: 7, units: vec![1], act: Act::Build { make: 1, turn: 0, x: 0, z: 0 } },
        Order { army: 0, units: vec![1, 2], act: Act::March { x: i32::MIN, z: i32::MAX } },
    ]);
    assert_eq!(world.board().sites.len(), 2);
    assert_eq!(world.board().plastic, [400, 400, 0, 0]);
    for _ in 0..200 {
        world.step(&[]);
    }
}

fn play(ticks: u32) -> World {
    let mut world = begin([false, true]);
    for t in 0..ticks {
        let orders = if t == 0 { vec![crew(&TRUCKS, barracks())] } else { vec![give(Act::Train { site: 2, pick: 0 })] };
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
    assert_eq!(b.out[..2], [true, false]);
}

#[test]
fn same_match_every_time() {
    let (a, b) = (play(6000), play(6000));
    println!("match {:#x}, {:?}", a.checksum(), a.board().count);
    assert_eq!(a.checksum(), b.checksum());
    assert_eq!(a.checksum(), 0x05bd83bb5426f22c);
}

#[test]
fn soldiers_step_out_of_a_new_building() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS, Act::Build { make: Make::Barracks as u8, turn: 0, x: -98 * ONE, z: 34 * ONE })]);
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
            let mut world = World::with_bases(&scenery(), &piles(), HOME, 31 + n * 991, computers([true; 2]));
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
        let mut world = World::with_bases(&scenery(), &piles(), HOME, 31 + n * 991, computers([true; 2]));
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
fn broken_things_become_pools_worth_half() {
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
}

#[test]
fn an_army_can_be_left_to_a_computer() {
    let mut world = begin([false; 2]);
    let run = |world: &mut World| (0..2400).for_each(|_| world.step(&[]));
    run(&mut world);
    let sites = |w: &World| w.board().sites.iter().filter(|s| s.army == 0).count();
    let before = sites(&world);
    world.step(&[give(Act::Leave)]);
    run(&mut world);
    assert!(sites(&world) > before);
}

#[test]
fn a_barracks_keeps_its_order() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS, barracks())]);
    until_ready(&mut world, 2);
    while world.board().plastic[0] < 20 + 50 + 20 {
        world.step(&[]);
    }
    let before = world.board().plastic[0];
    world.step(&[give(Act::Train { site: 2, pick: 0 }), give(Act::Train { site: 2, pick: 1 }), give(Act::Train { site: 2, pick: 0 })]);
    assert_eq!(world.board().sites[2].line[..3], [Kind::Soldier, Kind::Grenadier, Kind::Soldier]);
    world.step(&[give(Act::Cancel { site: 2 })]);
    assert!((before - 70..=before - 70 + 60).contains(&world.board().plastic[0]));
    let mut seen = Vec::new();
    let mut view = Vec::new();
    for _ in 0..Kind::Soldier.ticks() + Kind::Grenadier.ticks() + 5 {
        world.step(&[]);
        world.view(&mut view);
        for u in &view[30..] {
            seen.push(u.figure & 15);
        }
    }
    assert!(seen.contains(&2) && seen.iter().any(|f| *f < 2) && world.board().sites[2].queue == 0);
}

#[test]
#[ignore]
fn what_each_kind_is_worth() {
    use Kind::*;
    std::thread::scope(|s| {
        for kinds in [[Soldier, Grenadier], [Soldier, Bazooka], [Soldier, Gunner], [Soldier, Sniper], [Soldier, Mortar], [Soldier, Tank], [Tank, Bazooka], [Tank, Grenadier], [Tank, Gunner], [Gunner, Grenadier], [Sniper, Gunner], [Mortar, Gunner]] {
            s.spawn(move || worth(kinds));
        }
    });
}

fn charge(world: &World, army: u8) -> Option<Order> {
    let side = |a: u8| (0..world.len()).filter(move |&i| world.alive(i) && world.army(i) == a);
    let foes = side(1 - army).count() as i64;
    if foes == 0 {
        return None;
    }
    let [x, z] = [0, 1].map(|k| (side(1 - army).map(|i| world.positions()[i][k] as i64).sum::<i64>() / foes) as i32);
    Some(Order { army, units: side(army).map(|i| i as u16).collect(), act: Act::Hunt { x, z } })
}

fn worth(kinds: [Kind; 2]) {
    {
        let mut won = [0; 2];
        for seed in 0..40 {
            let mut world = World::skirmish(kinds, 1320, seed * 77 + 5);
            for step in 0..4000 {
                let orders: Vec<Order> = if step % 300 == 0 { (0..2).filter_map(|a| charge(&world, a)).collect() } else { Vec::new() };
                world.step(&orders);
            }
            let left = [0, 1].map(|a| (0..world.len()).filter(|&i| world.alive(i) && world.army(i) == a).count() as i32 * kinds[a as usize].cost());
            won[(left[1] > left[0]) as usize] += 1;
        }
        println!("worth {kinds:?}: {won:?}");
    }
}

#[test]
fn the_second_tier_brings_tanks() {
    let mut world = begin([false; 2]);
    let garage = Act::Build { make: Make::Garage as u8, turn: 0, x: HOME[0] + 22 * ONE, z: HOME[1] + 22 * ONE };
    world.step(&[give(Act::Upgrade { site: 0 }), crew(&TRUCKS, garage)]);
    assert!(!world.board().sites[0].rising && world.board().sites.len() == 2);
    world.step(&[crew(&TRUCKS, barracks())]);
    until_ready(&mut world, 2);
    world.step(&[give(Act::Train { site: 2, pick: 2 }), give(Act::Upgrade { site: 0 })]);
    assert_eq!(world.board().sites[2].queue, 0);
    assert!(world.board().sites[0].rising && world.board().sites[0].ready());
    let whole = world.board().sites[0].health;
    let mut steps = 0;
    while world.board().tier[0] < 2 {
        world.step(&[]);
        steps += 1;
        assert!(steps < 6000);
    }
    println!("upgraded in {steps} steps");
    world.step(&[give(Act::Train { site: 2, pick: 2 })]);
    assert_eq!(world.board().sites[2].queue, 0, "a bazooka needs a better barracks, not a better headquarters");
    assert!(world.board().sites[0].health > whole);
    while world.board().plastic[0] < Make::Garage.plan().cost {
        world.step(&[]);
    }
    for (x, z) in [(22, 22), (-22, 0), (0, 24), (0, -24), (22, -22), (44, 0), (-22, 24)] {
        if world.board().sites.len() < 4 {
            world.step(&[crew(&TRUCKS, Act::Build { make: Make::Garage as u8, turn: 0, x: HOME[0] + x * ONE, z: HOME[1] + z * ONE })]);
        }
    }
    assert_eq!(world.board().sites.len(), 4);
    until_ready(&mut world, 3);
    while world.board().plastic[0] < Kind::Tank.cost() {
        world.step(&[]);
    }
    world.step(&[give(Act::Train { site: 3, pick: 0 })]);
    for _ in 0..Kind::Tank.ticks() + 20 {
        world.step(&[]);
    }
    assert_eq!(world.board().guns.len(), 1);
    let tank = world.board().guns[0].unit as usize;
    let from = world.positions()[tank];
    let far = [from[0] + 50 * ONE, from[1]];
    world.step(&[Order { army: 0, units: vec![tank as u16], act: Act::March { x: far[0], z: far[1] } }]);
    for _ in 0..400 {
        world.step(&[]);
    }
    assert!((world.positions()[tank][0] - from[0]).abs() > 35 * ONE);
}

#[test]
fn stopping_an_upgrade_gives_the_plastic_back() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS, barracks())]);
    until_ready(&mut world, 2);
    world.step(&[give(Act::Upgrade { site: 0 })]);
    for _ in 0..400 {
        world.step(&[]);
    }
    let (had, spent) = (world.board().plastic[0], world.board().sites[0].extra);
    assert!(spent > 0);
    world.step(&[give(Act::Cancel { site: 0 })]);
    assert!(world.board().plastic[0] >= had + spent && !world.board().sites[0].rising);
    assert_eq!(world.board().sites[0].level, 1);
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

#[test]
#[ignore]
fn harder_computers_win_more() {
    for (weak, strong) in [(Skill::Easy, Skill::Normal), (Skill::Normal, Skill::Hard)] {
        let next = std::sync::atomic::AtomicU64::new(0);
        let ends = std::sync::Mutex::new(Vec::new());
        let play = || loop {
            let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if n >= 32 {
                return;
            }
            let ai = if n % 2 == 0 { [weak, strong] } else { [strong, weak] };
            let mut world = World::with_bases(&scenery(), &piles(), HOME, 77 + n * 991, Start { ai: seats(ai), ..Default::default() });
            let end = (0..60000).find_map(|t| {
                world.step(&[]);
                world.board().over.map(|army| (t / 1200, ai[army as usize] == strong))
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
        let won = ends.iter().filter(|e| e.1).count();
        println!("{strong:?} beat {weak:?} {won} of {}, middle {} minutes", ends.len(), ends[ends.len() / 2].0);
        assert!(won >= 24);
    }
}

#[test]
fn the_start_can_be_chosen() {
    let start = Start { ai: seats([Skill::Normal; 2]), plastic: 5000, most: 40, ..Default::default() };
    let mut world = World::with_bases(&scenery(), &piles(), HOME, 5, start);
    assert_eq!(world.board().plastic, [5000, 5000, 0, 0]);
    let mut peak = 0;
    for _ in 0..6000 {
        world.step(&[]);
        peak = peak.max(*world.board().count.iter().max().unwrap());
    }
    assert!((36..=42).contains(&peak), "{peak}");
}

#[test]
fn computers_get_nothing_for_free() {
    for skill in [Skill::Easy, Skill::Normal, Skill::Hard] {
        let mut world = World::with_bases(&scenery(), &[], HOME, 9, Start { ai: seats([Skill::Person, skill]), trucks: 3, soldiers: 12, fog: false, ..Default::default() });
        let worth = |w: &World| {
            let board = w.board();
            let units: i32 = (0..w.len()).filter(|&i| i >= 30).map(|i| w.kind(i).cost()).sum();
            let sites: i32 = board.sites.iter().filter(|s| s.army == 1).map(|s| {
                let started = if s.make == Make::Quarters && s.paid == s.make.plan().cost { 0 } else { s.paid };
                started + s.extra + s.line[..s.queue as usize].iter().map(|k| k.cost()).sum::<i32>()
            }).sum();
            board.plastic[1] + units + sites
        };
        let first = worth(&world);
        for t in 1..=3400 {
            world.step(&[]);
            let all = worth(&world);
            assert!(all <= first + t / 10 + 1, "{skill:?} has {all} at {t}");
        }
        assert!(world.board().plastic[0] == 400 + 340 && worth(&world) > first);
        assert!(world.board().sites.iter().filter(|s| s.army == 1).count() > 1);
    }
}

#[test]
fn trucks_melt_a_building_then_collect_it() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS, barracks())]);
    until_ready(&mut world, 2);
    world.step(&[crew(&TRUCKS, Act::Duty { what: 0 }), crew(&TRUCKS[..1], Act::Burn { target: 2 | SITE })]);
    let mut burnt = false;
    for _ in 0..2000 {
        world.step(&[]);
        burnt |= world.board().hoses.iter().any(|h| h.unit == TRUCKS[0] && h.flow == Some(Flow::Burn(2 | SITE)));
        if !world.board().sites[2].alive() {
            break;
        }
    }
    assert!(burnt && !world.board().sites[2].alive());
    let pool = world.board().piles.iter().position(|p| p.scrap).unwrap();
    assert_eq!(world.board().piles[pool].amount, Make::Barracks.plan().cost / 2);
    for _ in 0..40 {
        world.step(&[]);
        assert_eq!(world.board().piles[pool].amount, 100, "nobody may collect a pool before it shows");
    }
    for _ in 0..4000 {
        world.step(&[]);
    }
    assert_eq!(world.board().piles[pool].amount, 0);
}

#[test]
fn the_last_building_cannot_be_melted() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS, Act::Burn { target: SITE })]);
    for _ in 0..600 {
        world.step(&[]);
    }
    assert_eq!(world.board().sites[0].health, world.board().sites[0].most());
}

#[test]
fn melting_can_be_stopped() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS, barracks())]);
    until_ready(&mut world, 2);
    let burning = |w: &World| w.board().hoses.iter().filter(|h| h.prey == Some(2 | SITE)).count();
    world.step(&[give(Act::Burn { target: 2 | SITE }), give(Act::Train { site: 2, pick: 0 })]);
    assert!(world.board().sites[2].doomed && world.board().sites[2].queue == 0);
    while world.board().sites[2].melted < 2000 {
        world.step(&[]);
        assert!((0..=2).contains(&burning(&world)));
    }
    world.step(&[give(Act::Burn { target: 2 | SITE }), give(Act::Train { site: 2, pick: 0 })]);
    let count = world.board().count[0];
    assert_eq!((burning(&world), world.board().sites[2].queue), (0, 1));
    let mut mended = false;
    for _ in 0..2000 {
        let whole = !world.board().sites[2].hurt();
        world.step(&[]);
        assert!(whole || world.board().count[0] == count, "a damaged barracks made a soldier");
        mended |= whole;
    }
    let site = world.board().sites[2];
    assert!(mended && site.melted == 0 && site.health == 6000 && world.board().count[0] == count + 1);
}

fn hit(world: &mut World, site: usize, part: i32) {
    let soldiers: Vec<u16> = (0..world.len()).filter(|&i| world.army(i) == 1 && world.kind(i) != Kind::Truck).map(|i| i as u16).collect();
    let [x, z] = world.board().sites[site].at;
    let most = world.board().sites[site].most();
    world.step(&[Order { army: 1, units: soldiers.clone(), act: Act::Hunt { x, z } }]);
    for _ in 0..12000 {
        if world.board().sites[site].health <= most * part / 100 {
            world.step(&[Order { army: 1, units: soldiers, act: Act::March { x: 118 * ONE, z: -34 * ONE } }]);
            return;
        }
        world.step(&[]);
    }
    panic!("never hit: {:?}", world.board().sites[site]);
}

#[test]
fn builders_repair_before_they_build() {
    let start = Start { plastic: 3000, ..computers([false; 2]) };
    let mut world = World::with_bases(&scenery(), &piles(), HOME, 5, start);
    world.step(&[crew(&TRUCKS, barracks())]);
    until_ready(&mut world, 2);
    let soldiers: Vec<u16> = (0..12).collect();
    world.step(&[crew(&soldiers, Act::March { x: -140 * ONE, z: -80 * ONE }), crew(&TRUCKS, Act::Duty { what: 0 }), give(Act::Train { site: 2, pick: 0 })]);
    hit(&mut world, 2, 60);
    let queue = world.board().sites[2].queue;
    world.step(&[give(Act::Train { site: 2, pick: 0 })]);
    let (count, health) = (world.board().count[0], world.board().sites[2].health);
    for _ in 0..900 {
        world.step(&[]);
    }
    let site = world.board().sites[2];
    assert!(site.health <= health && site.queue == queue + 1 && world.board().count[0] <= count, "nobody was told to repair it");
    world.step(&[crew(&TRUCKS[1..], Act::Halt), crew(&TRUCKS[..1], Act::Duty { what: 1 }), give(Act::Build { make: Make::Tower as u8, turn: 0, x: -130 * ONE, z: 60 * ONE })]);
    let worth = |w: &World| w.board().plastic[0] + w.board().hoses.iter().filter(|h| TRUCKS.contains(&h.unit)).map(|h| h.load).sum::<i32>();
    let (full, mut spent) = (worth(&world), 0);
    while world.board().sites[2].hurt() {
        world.step(&[]);
        assert!(!world.board().sites[2].hurt() || world.board().sites[3].paid == 0);
        spent = full - worth(&world);
        assert!(spent < 400);
    }
    let lost = 6000 - site.health;
    assert!(spent <= lost / 60 + 60, "{spent} plastic to repair {lost}");
    until_ready(&mut world, 3);
    let site = world.board().sites[2];
    assert!(site.health == 6000 && site.paid == 200 && site.queue == 0);
}

#[test]
fn units_can_be_queued_before_the_barracks_is_built() {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS, barracks())]);
    world.step(&[give(Act::Train { site: 2, pick: 0 }), give(Act::Train { site: 2, pick: 0 })]);
    assert_eq!((world.board().sites[2].queue, world.board().plastic[0] / 10), (2, 35));
    let count = world.board().count[0];
    while !world.board().sites[2].ready() {
        assert_eq!((world.board().sites[2].progress, world.board().count[0]), (0, count));
        world.step(&[]);
    }
    for _ in 0..Kind::Soldier.ticks() * 2 + 20 {
        world.step(&[]);
    }
    assert_eq!(world.board().count[0], count + 2);
}

#[test]
fn a_damaged_headquarters_can_replace_the_last_truck() {
    let mut world = begin([false; 2]);
    let soldiers: Vec<u16> = (0..12).collect();
    world.step(&[crew(&soldiers, Act::March { x: -140 * ONE, z: -80 * ONE }), crew(&TRUCKS, Act::March { x: 0, z: 60 * ONE })]);
    let foes: Vec<u16> = (0..world.len()).filter(|&i| world.army(i) == 1).map(|i| i as u16).collect();
    for t in 0..12000 {
        let hunt = Order { army: 1, units: foes.clone(), act: Act::Hunt { x: 0, z: 60 * ONE } };
        world.step(&if t % 400 == 399 { vec![hunt, crew(&TRUCKS, Act::Halt)] } else { Vec::new() });
        if TRUCKS.iter().all(|&t| !world.alive(t as usize)) {
            break;
        }
    }
    let mut view = Vec::new();
    world.view(&mut view);
    assert!(TRUCKS.iter().all(|&t| !world.alive(t as usize)), "{:?} {:?}", TRUCKS.map(|t| view[t as usize].to), foes.iter().filter(|&&f| world.alive(f as usize)).map(|&f| view[f as usize].to).collect::<Vec<_>>());
    hit(&mut world, 0, 90);
    let count = world.board().count[0];
    world.step(&[give(Act::Train { site: 0, pick: 0 }), give(Act::Train { site: 0, pick: 0 })]);
    for _ in 0..400 {
        world.step(&[]);
    }
    assert!(world.board().sites[0].hurt());
    assert_eq!((world.board().count[0], world.board().sites[0].queue), (count + 1, 1), "one truck, and no more until it is repaired");
}

#[test]
fn trucks_only_burn_enemy_buildings_when_told() {
    for told in [false, true] {
        let mut world = begin([false; 2]);
        let guards = (0..world.len()).filter(|&i| world.army(i) == 1).map(|i| i as u16).collect::<Vec<_>>();
        let away = Order { army: 1, units: guards, act: Act::March { x: 0, z: -80 * ONE } };
        world.step(&[away]);
        for _ in 0..600 {
            world.step(&[]);
        }
        world.step(&[crew(&TRUCKS, Act::March { x: 104 * ONE, z: -34 * ONE })]);
        for _ in 0..500 {
            world.step(&[]);
        }
        let full = world.board().sites[1].health;
        if told {
            world.step(&[crew(&TRUCKS, Act::Burn { target: 1 | SITE })]);
        }
        for _ in 0..300 {
            world.step(&[]);
        }
        assert_eq!(world.board().sites[1].health < full, told);
    }
}

fn meet(foes: usize, kind: Kind) -> (World, usize) {
    let start = Start { plastic: 5000, ..computers([false; 2]) };
    let mut world = World::with_bases(&scenery(), &piles(), HOME, 5, start);
    world.gift(5000);
    world.step(&[]);
    if kind == Kind::Tank {
        world.step(&[Order { army: 1, units: Vec::new(), act: Act::Build { make: Make::Garage as u8, turn: 0, x: 96 * ONE, z: -34 * ONE } }]);
        until_ready(&mut world, 2);
        world.step(&[Order { army: 1, units: Vec::new(), act: Act::Train { site: 2, pick: 0 } }]);
        for _ in 0..Kind::Tank.ticks() + 40 {
            world.step(&[]);
        }
    }
    let found = (0..world.len()).filter(|&i| world.army(i) == 1 && world.kind(i) == kind).take(foes).map(|i| i as u16).collect::<Vec<_>>();
    assert_eq!(found.len(), foes);
    let own = (0..12).collect::<Vec<u16>>();
    world.step(&[crew(&own, Act::March { x: -130 * ONE, z: -80 * ONE }), Order { army: 1, units: found.clone(), act: Act::March { x: -100 * ONE, z: 50 * ONE } }]);
    (world, found[0] as usize)
}

#[test]
fn trucks_run_from_tanks() {
    let (mut world, tank) = meet(1, Kind::Tank);
    let mut ran = 0;
    for _ in 0..2400 {
        world.step(&[]);
        for h in world.board().hoses.iter().filter(|h| TRUCKS.contains(&h.unit)) {
            assert!(!matches!(h.flow, Some(Flow::Burn(_))), "a truck attacked a tank by itself");
        }
        let there = world.positions()[tank];
        ran += TRUCKS.iter().filter(|&&t| world.alive(t as usize) && {
            let p = world.positions()[t as usize];
            (p[0] - there[0]).abs().max((p[1] - there[1]).abs()) < 30 * ONE
        }).count();
    }
    println!("truck ticks near the tank: {ran}");
}

#[test]
fn trucks_burn_a_soldier_who_comes_close() {
    let (mut world, foe) = meet(1, Kind::Soldier);
    let mut burnt = false;
    for t in 0..3000 {
        let [x, z] = world.positions()[foe];
        let near = t % 40 == 0 && t > 400;
        world.step(&if near { vec![crew(&TRUCKS, Act::March { x, z })] } else { Vec::new() });
        burnt |= world.board().hoses.iter().any(|h| h.flow == Some(Flow::Burn(foe as u16)));
        if !world.alive(foe) {
            break;
        }
    }
    assert!(burnt && !world.alive(foe));
}

#[test]
fn trucks_stay_away_from_guarded_piles() {
    let (mut world, _) = meet(6, Kind::Soldier);
    let guards = (0..world.len()).filter(|&i| world.army(i) == 1 && world.kind(i) == Kind::Soldier).map(|i| i as u16).collect::<Vec<_>>();
    let [x, z] = [-84 * ONE, 62 * ONE];
    world.step(&[Order { army: 1, units: guards, act: Act::March { x: x + 12 * ONE, z } }, crew(&TRUCKS, Act::March { x: -140 * ONE, z: -60 * ONE })]);
    for _ in 0..900 {
        world.step(&[]);
    }
    assert!(TRUCKS.iter().any(|&t| world.alive(t as usize)));
    world.step(&[crew(&TRUCKS, Act::Gather { pile: 1 })]);
    let mut safe = false;
    for _ in 0..1500 {
        world.step(&[]);
        for h in world.board().hoses.iter().filter(|h| TRUCKS.contains(&h.unit)) {
            assert!(h.flow != Some(Flow::Pile(1)), "a truck went to a guarded pile");
            safe |= h.flow == Some(Flow::Pile(0));
        }
    }
    assert!(safe, "no truck chose the safe pile");
}

#[test]
fn buildings_that_are_gone_leave_room_for_more() {
    let mut world = begin([false; 2]);
    for _ in 0..250 {
        let site = world.board().sites.len() as u16;
        world.step(&[give(barracks())]);
        assert_eq!(world.board().sites.len(), site as usize + 1);
        world.step(&[give(Act::Burn { target: site | SITE })]);
        assert!(!world.board().sites[site as usize].alive());
    }
    assert!(world.board().plastic[0] >= 400);
    assert!(world.board().sites.iter().filter(|s| s.alive()).count() == 2);
}

fn face_off(strangers: [i32; 2], mark: [i32; 2]) -> (World, Vec<u16>, u16, u16) {
    let mut world = World::with_bases(&[], &[], HOME, 5, computers([false; 2]));
    let of = |world: &World, army: u8| -> Vec<u16> { (0..world.len()).filter(|&i| world.army(i) == army && world.kind(i) == Kind::Soldier).map(|i| i as u16).collect() };
    let (own, foes) = (of(&world, 0), of(&world, 1));
    let send = |army: u8, units: &[u16], [x, z]: [i32; 2]| Order { army, units: units.to_vec(), act: Act::March { x: x * ONE, z: z * ONE } };
    let others: Vec<u16> = (0..world.len() as u16).filter(|&i| world.army(i as usize) == 1 && i != foes[0] && i != foes[1]).collect();
    world.step(&[send(0, &own, [-60, 0]), send(1, &foes[..1], strangers), send(1, &foes[1..2], mark), send(1, &others, [140, -80])]);
    for _ in 0..1600 {
        world.step(&[]);
    }
    assert!(own.iter().chain(&foes[..2]).all(|&u| world.alive(u as usize)));
    (world, own, foes[0], foes[1])
}

fn first_down(world: &mut World, order: Order, pair: [u16; 2]) -> u16 {
    world.step(&[order]);
    for _ in 0..3000 {
        if let Some(&u) = pair.iter().find(|&&u| !world.alive(u as usize)) {
            return u;
        }
        world.step(&[]);
    }
    panic!("nobody fell");
}

#[test]
fn an_attack_goes_past_closer_enemies() {
    let (mut world, own, near, far) = face_off([0, 0], [60, 0]);
    world.step(&[Order { army: 0, units: own.clone(), act: Act::Strike { target: far } }]);
    let mut met = false;
    for _ in 0..3000 {
        if !world.alive(far as usize) {
            break;
        }
        world.step(&[]);
        met |= own.iter().any(|&u| world.positions()[u as usize][0] > 10 * ONE);
    }
    assert!(met && !world.alive(far as usize));
    let last = own.iter().map(|&u| world.positions()[u as usize]).collect::<Vec<_>>();
    for _ in 0..200 {
        world.step(&[]);
    }
    let moved = own.iter().zip(&last).filter(|(u, p)| world.alive(**u as usize) && (world.positions()[**u as usize][0] - p[0]).abs() > 12 * ONE).count();
    println!("near left {}, moved {moved}", world.alive(near as usize));
    assert_eq!(moved, 0);
}

#[test]
fn an_attack_move_fights_the_first_it_meets() {
    let (mut world, own, near, far) = face_off([0, 0], [60, 0]);
    let order = Order { army: 0, units: own, act: Act::Hunt { x: 60 * ONE, z: 0 } };
    assert_eq!(first_down(&mut world, order, [near, far]), near);
}

#[test]
fn an_attack_follows_someone_who_runs() {
    let (mut world, own, _, far) = face_off([140, 80], [20, 0]);
    let run = Order { army: 1, units: vec![far], act: Act::March { x: 60 * ONE, z: 80 * ONE } };
    world.step(&[Order { army: 0, units: own[..3].to_vec(), act: Act::Strike { target: far } }, run]);
    for _ in 0..3000 {
        world.step(&[]);
    }
    assert!(!world.alive(far as usize));
}

#[test]
fn an_attack_on_a_building_keeps_to_it() {
    let (mut world, own, _, _) = face_off([60, 80], [60, -80]);
    let health = world.board().sites[1].health;
    world.step(&[Order { army: 0, units: own, act: Act::Strike { target: 1 | SITE } }]);
    for _ in 0..3000 {
        world.step(&[]);
    }
    assert!(world.board().sites[1].health < health);
}

#[test]
fn attacks_on_friends_or_nothing_are_ignored() {
    let (mut world, own, _, far) = face_off([0, 60], [60, 0]);
    let mut same = World::with_bases(&[], &[], HOME, 5, computers([false; 2]));
    assert_eq!(same.army(own[0] as usize), 0);
    same.step(&[]);
    let before = world.positions().to_vec();
    let bad = [own[1], SITE, 9000, 77 | SITE, u16::MAX].map(|target| Order { army: 0, units: own.clone(), act: Act::Strike { target } });
    world.step(&bad);
    world.step(&[Order { army: 0, units: vec![far], act: Act::Strike { target: own[0] } }]);
    for _ in 0..100 {
        world.step(&[]);
    }
    assert!(own.iter().all(|&u| (world.positions()[u as usize][0] - before[u as usize][0]).abs() < 4 * ONE));
}

#[test]
fn armies_start_where_they_are_told() {
    let start = Start { spot: [3, 2, 0, 1], ..computers([true; 2]) };
    let mut world = World::with_bases(&scenery(), &piles(), HOME, 5, start);
    let at = |world: &World, army: usize| world.board().sites[army].at;
    assert_eq!((at(&world, 0), at(&world, 1)), ([-HOME[0], HOME[1]], [HOME[0], -HOME[1]]));
    assert_eq!(world.board().sites[1].door()[0], at(&world, 1)[0] + (world.board().sites[1].door()[0] - at(&world, 1)[0]).abs());
    for _ in 0..4000 {
        world.step(&[]);
    }
    for army in 0..2 {
        assert!(world.board().sites.iter().filter(|s| s.army == army).count() > 1);
    }
}

fn pair() -> World {
    let mut world = begin([false; 2]);
    world.step(&[crew(&TRUCKS, barracks())]);
    until_ready(&mut world, 2);
    while world.board().plastic[0] < 200 {
        world.step(&[]);
    }
    let spot = (-140..0).step_by(4).flat_map(|x| (-80..80).step_by(4).map(move |z| (x, z)));
    for (x, z) in spot {
        world.step(&[crew(&TRUCKS, Act::Build { make: Make::Barracks as u8, turn: 0, x: x * ONE, z: z * ONE })]);
        if world.board().sites.len() > 3 {
            break;
        }
    }
    until_ready(&mut world, 3);
    while world.board().plastic[0] < 200 {
        world.step(&[]);
    }
    world
}

#[test]
fn barracks_share_their_queue() {
    let mut world = pair();
    let queues = |w: &World| [2, 3].map(|n: usize| w.board().sites[n].queue);
    world.step(&vec![give(Act::Train { site: 2, pick: 0 }); 6]);
    assert_eq!(queues(&world), [3, 3]);
    world.step(&[give(Act::Cancel { site: 2 }), give(Act::Cancel { site: 2 })]);
    assert_eq!(queues(&world), [2, 2]);
    let before = world.board().count[0];
    for _ in 0..Kind::Soldier.ticks() * 2 + 4 {
        world.step(&[]);
    }
    assert_eq!((world.board().count[0], queues(&world)), (before + 4, [0, 0]));
}

#[test]
fn a_marked_barracks_hands_its_queue_over() {
    let mut world = pair();
    world.step(&vec![give(Act::Train { site: 2, pick: 0 }); 4]);
    let before = world.board().count[0];
    world.step(&[crew(&TRUCKS, Act::Duty { what: 0 }), give(Act::Burn { target: 2 | SITE })]);
    for _ in 0..Kind::Soldier.ticks() * 4 + 8 {
        world.step(&[]);
    }
    assert!(world.board().sites[2].doomed);
    assert_eq!((world.board().sites[2].queue, world.board().count[0]), (0, before + 4));
}

#[test]
fn a_truck_sent_to_a_building_goes_back_to_its_job() {
    let mut world = begin([false; 2]);
    let duty = |w: &World| w.board().hoses.iter().find(|h| h.unit == TRUCKS[0]).unwrap().duty as u8;
    world.step(&[give(Act::Build { make: Make::Barracks as u8, turn: 0, x: -96 * ONE, z: 34 * ONE }), crew(&TRUCKS, Act::Duty { what: 0 })]);
    world.step(&[crew(&TRUCKS[..1], Act::Work { site: 2 })]);
    until_ready(&mut world, 2);
    assert_eq!(duty(&world), sim::Duty::Collect as u8);
    hit(&mut world, 2, 60);
    world.step(&[crew(&TRUCKS[..1], Act::Work { site: 2 })]);
    let mut mended = 0;
    while world.board().sites[2].hurt() && mended < 8000 {
        world.step(&[]);
        mended += 1;
    }
    assert!(!world.board().sites[2].hurt(), "{:?}", world.board().hoses);
    let before = world.board().plastic[0];
    for _ in 0..1200 {
        world.step(&[]);
    }
    assert_eq!(duty(&world), sim::Duty::Collect as u8);
    assert!(world.board().plastic[0] > before + 130, "{before} {}", world.board().plastic[0]);
}

#[test]
fn a_truck_told_to_attack_does_not_give_up() {
    for (kind, seed) in [(Kind::Soldier, 1), (Kind::Truck, 2), (Kind::Soldier, 3)] {
        let mut world = World::with_bases(&scenery(), &piles(), HOME, seed, Start { plastic: 3000, ..computers([false; 2]) });
        world.step(&[]);
        let foe = (0..world.len()).find(|&i| world.army(i) == 1 && world.kind(i) == kind).unwrap() as u16;
        world.step(&[crew(&TRUCKS[..1], Act::Burn { target: foe })]);
        for t in 0..6000 {
            if t % 200 == 0 {
                let way = if t % 400 == 0 { 60 } else { 110 };
                world.step(&[Order { army: 1, units: vec![foe], act: Act::March { x: way * ONE, z: 60 * ONE } }]);
            }
            world.step(&[]);
            if !world.alive(TRUCKS[0] as usize) || !world.alive(foe as usize) {
                break;
            }
            let prey = world.board().hoses.iter().find(|h| h.unit == TRUCKS[0]).unwrap().prey;
            assert_eq!(prey, Some(foe), "gave up on {kind:?} after {t}");
        }
        assert!(!world.alive(TRUCKS[0] as usize) || !world.alive(foe as usize), "never got there: {kind:?}");
    }
}

#[test]
fn a_truck_keeps_burning_a_building_or_a_hidden_soldier() {
    let keeps = |world: &mut World, target: u16, name: &str| {
        world.step(&[crew(&TRUCKS, Act::Burn { target })]);
        let start = world.board().hoses.iter().filter(|h| TRUCKS.contains(&h.unit) && h.prey.is_some()).count();
        assert!(start > 0, "{name}: nobody went");
        for t in 0..9000 {
            world.step(&[]);
            let over = if target & SITE != 0 { !world.board().sites[(target & !SITE) as usize].alive() } else { !world.alive(target as usize) };
            if over || TRUCKS.iter().all(|&u| !world.alive(u as usize)) {
                println!("{name}: ended after {t}, target gone: {over}");
                return;
            }
            for h in world.board().hoses.iter().filter(|h| TRUCKS.contains(&h.unit)) {
                assert!(h.prey.is_some(), "{name}: truck {} gave up after {t}", h.unit);
            }
        }
        panic!("{name}: never got there {:?}", world.board().hoses);
    };
    let mut world = begin([false; 2]);
    world.step(&[]);
    keeps(&mut world, 1 | SITE, "headquarters");
    let mut world = World::with_bases(&scenery(), &piles(), HOME, 5, Start { plastic: 5000, ..computers([false; 2]) });
    world.step(&[]);
    let theirs: Vec<u16> = (0..world.len()).filter(|&i| world.army(i) == 1).map(|i| i as u16).collect();
    let (men, trucks): (Vec<u16>, Vec<u16>) = theirs.into_iter().partition(|&u| world.kind(u as usize) == Kind::Soldier);
    let order = |units: &[u16], act: Act| Order { army: 1, units: units.to_vec(), act };
    world.step(&[order(&trucks, Act::Build { make: Make::Tower as u8, turn: 0, x: 96 * ONE, z: -34 * ONE })]);
    until_ready(&mut world, 2);
    world.step(&[order(&trucks, Act::Upgrade { site: 2 })]);
    for _ in 0..4000 {
        world.step(&[]);
    }
    assert_eq!(world.board().sites[2].level, 2);
    world.step(&[order(&men[1..], Act::March { x: 120 * ONE, z: 70 * ONE })]);
    world.step(&[crew(&TRUCKS, Act::Burn { target: men[0] }), order(&men[..1], Act::Enter { site: 2 })]);
    for _ in 0..200 {
        world.step(&[]);
    }
    keeps(&mut world, men[0], "soldier in a tower");
}

#[test]
fn a_prize_fills_a_truck_three_times_over() {
    let start = Start { trucks: 1, soldiers: 0, ..computers([false; 2]) };
    let mut world = World::with_prizes(&[], &[[-100 * ONE, 0]], &[[-60 * ONE, 0]], HOME, 5, start);
    let truck = (0..world.len()).find(|&i| world.army(i) == 0 && world.kind(i) == Kind::Truck).unwrap() as u16;
    let full = world.board().piles[1].full;
    assert!(world.board().piles[1].prize && !world.board().piles[0].prize && full > world.board().piles[0].full);
    world.step(&[Order { army: 0, units: vec![truck], act: Act::Gather { pile: 1 } }]);
    let mut most = 0;
    for _ in 0..1200 {
        world.step(&[]);
        most = most.max(world.board().hoses.iter().filter(|h| h.unit == truck).map(|h| h.load).max().unwrap_or(0));
    }
    let piles = &world.board().piles;
    assert_eq!(most, sim::LOAD * 3);
    assert_eq!((full - piles[1].amount) % (sim::LOAD * 3), 0);
    assert!(piles[1].amount < full && piles[0].amount == piles[0].full);
}

#[test]
fn computers_go_for_the_prizes() {
    let mut world = World::with_prizes(&scenery(), &piles(), &[[0, -40 * ONE], [0, 40 * ONE]], HOME, 5, computers([true; 2]));
    for _ in 0..7200 {
        world.step(&[]);
    }
    let taken: i32 = world.board().piles.iter().filter(|p| p.prize).map(|p| p.full - p.amount).sum();
    println!("{taken} taken from the prizes");
    assert!(taken > 200, "{taken}");
}

#[test]
fn a_building_can_face_four_ways() {
    let mut doors = Vec::new();
    for turn in 0..4u8 {
        let mut world = begin([false; 2]);
        world.gift(90000);
        world.step(&[]);
        let home = world.board().sites[0].at;
        let at = [home[0] + 32 * ONE, home[1] - 4 * ONE];
        world.step(&[crew(&TRUCKS, Act::Build { make: Make::Barracks as u8, turn, x: at[0], z: at[1] })]);
        let n = world.board().sites.iter().position(|s| s.make == Make::Barracks).expect("nothing was placed");
        until_ready(&mut world, n);
        let site = world.board().sites[n];
        let plan = site.make.plan().half;
        assert_eq!(site.half(), if turn % 2 == 0 { plan } else { [plan[1], plan[0]] });
        let door = site.door();
        doors.push([(door[0] - at[0]).signum(), (door[1] - at[1]).signum()]);
        assert_eq!((door[0] - at[0]).abs() + (door[1] - at[1]).abs(), plan[0] + 3 * ONE);
        let had = world.len();
        world.step(&[crew(&[], Act::Train { site: n as u16, pick: 0 })]);
        for _ in 0..400 {
            world.step(&[]);
        }
        let made = world.len() - 1;
        assert!(made >= had, "nobody was made");
        let p = world.positions()[made];
        let ahead = (p[0] - at[0]) * doors[turn as usize][0] + (p[1] - at[1]) * doors[turn as usize][1];
        assert!(ahead > plan[0], "they came out of the wrong side");
    }
    assert_eq!(doors, [[1, 0], [0, -1], [-1, 0], [0, 1]]);
    let mut world = begin([false; 2]);
    let home = world.board().sites[0].at;
    world.step(&[crew(&TRUCKS, Act::Build { make: Make::Barracks as u8, turn: 4, x: home[0] + 32 * ONE, z: home[1] })]);
    assert!(world.board().sites.iter().all(|s| s.make != Make::Barracks));
}

#[test]
fn buildings_stand_side_by_side_and_nobody_is_shut_in() {
    let mut world = begin([false; 2]);
    world.gift(90000);
    world.step(&[]);
    let home = world.board().sites[0].at;
    let half = |m: Make| m.plan().half;
    let place = |world: &mut World, make: Make, x: i32, z: i32| {
        let had = world.board().sites.len();
        world.step(&[crew(&TRUCKS, Act::Build { make: make as u8, turn: 0, x, z })]);
        world.board().sites.len() > had
    };
    let x = home[0] + half(Make::Quarters)[0] + half(Make::Depot)[0];
    assert!(!place(&mut world, Make::Depot, x - ONE, home[1]), "it would stand in the headquarters");
    assert!(place(&mut world, Make::Depot, x + ONE / 2, home[1]));
    until_ready(&mut world, 2);
    let (mut row, mut towers) = (0, 0);
    while towers < 6 && row < 60 {
        towers += place(&mut world, Make::Tower, home[0] + (24 + row % 3 * 6) * ONE, home[1] + (-24 + row / 3 * 6) * ONE) as i32;
        for _ in 0..200 {
            world.step(&[]);
        }
        row += 1;
    }
    assert_eq!(towers, 6);
    let n = world.board().sites.len();
    for (i, a) in world.board().sites.iter().enumerate() {
        for b in &world.board().sites[i + 1..n] {
            let (p, q) = (half(a.make), half(b.make));
            assert!((a.at[0] - b.at[0]).abs() >= p[0] + q[0] || (a.at[1] - b.at[1]).abs() >= p[1] + q[1]);
        }
    }
    for t in TRUCKS {
        world.step(&[crew(&[t], Act::March { x: 0, z: 0 })]);
    }
    let mut out = [false; 3];
    for _ in 0..1500 {
        world.step(&[]);
        for (k, t) in TRUCKS.into_iter().enumerate() {
            out[k] |= world.positions()[t as usize][0].abs() < 40 * ONE;
        }
    }
    assert_eq!(out, [true; 3], "a truck is shut in: {:?}", TRUCKS.map(|t| world.positions()[t as usize]));
}

#[test]
#[ignore]
fn how_fast_a_battle_runs() {
    for n in 0..4u64 {
        let mut world = World::with_bases(&scenery(), &piles(), HOME, 31 + n * 991, Start { ai: [Skill::Hard; 4], ..Default::default() });
        let start = std::time::Instant::now();
        let (mut worst, mut ticks) = (0.0f64, 0);
        for _ in 0..24000 {
            let one = std::time::Instant::now();
            world.step(&[]);
            worst = worst.max(one.elapsed().as_secs_f64() * 1000.0);
            ticks += 1;
            if world.board().over.is_some() {
                break;
            }
        }
        println!("{ticks} ticks, {:.3} ms each, worst {worst:.1} ms, units {:?}", start.elapsed().as_secs_f64() * 1000.0 / ticks as f64, world.board().count);
    }
}
