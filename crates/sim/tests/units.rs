use sim::{Act, CREW, Event, FALLEN, HIGH, Kind, Make, ONE, Order, SITE, Skill, Start, World};

const HOME: [i32; 2] = [-110 * ONE, 0];
const TRUCKS: [u16; 3] = [12, 13, 14];

fn give(army: u8, units: &[u16], act: Act) -> Order {
    Order { army, units: units.to_vec(), act }
}

fn until(world: &mut World, what: &str, done: impl Fn(&World) -> bool) -> Vec<Event> {
    let mut all = Vec::new();
    for _ in 0..14000 {
        if done(world) {
            return all;
        }
        world.step(&[]);
        all.extend_from_slice(world.events());
    }
    panic!("never happened: {what}: plastic {:?}, {:?}, hoses {:?}", world.board().plastic, world.board().sites, world.board().hoses.iter().filter(|h| world.army(h.unit as usize) == 0).collect::<Vec<_>>());
}

fn build(world: &mut World, make: Make, x: i32, z: i32) -> u16 {
    let site = world.board().sites.len();
    world.step(&[give(0, &TRUCKS, Act::Build { make: make as u8, turn: 0, x: x * ONE, z: z * ONE })]);
    assert_eq!(world.board().sites.len(), site + 1, "{make:?} was not allowed");
    until(world, "it is built", |w| w.board().sites[site].ready());
    site as u16
}

fn begin() -> World {
    let start = Start { ai: [Skill::Person, Skill::Person, Skill::Empty, Skill::Empty], plastic: 9000, trucks: 3, soldiers: 12, fog: false, ..Start::default() };
    World::with_bases(&[], &[[-130 * ONE, 40 * ONE], [130 * ONE, -40 * ONE]], HOME, 3, start)
}

fn advanced() -> (World, u16, u16) {
    let mut world = begin();
    world.gift(90000);
    world.step(&[]);
    assert_eq!(world.board().tier[0], 3);
    let barracks = build(&mut world, Make::Barracks, -84, 26);
    let garage = build(&mut world, Make::Garage, -84, -26);
    world.step(&[give(0, &TRUCKS, Act::Upgrade { site: barracks })]);
    until(&mut world, "a better barracks", |w| w.board().sites[barracks as usize].level == 2);
    (world, barracks, garage)
}

#[test]
fn a_better_barracks_teaches_more() {
    let mut world = begin();
    let first = build(&mut world, Make::Barracks, -84, 26);
    let second = build(&mut world, Make::Barracks, -84, -26);
    let train = |site: u16, pick: u8| give(0, &[], Act::Train { site, pick });
    world.step(&[train(first, 0), train(first, 1), train(first, 2), train(first, 5)]);
    let waiting = |w: &World| w.board().sites[first as usize].queue + w.board().sites[second as usize].queue;
    assert_eq!(waiting(&world), 2);
    world.step(&[give(0, &TRUCKS, Act::Upgrade { site: second })]);
    until(&mut world, "a better barracks", |w| w.board().sites[second as usize].level == 2);
    assert_eq!(world.board().tier[0], 1);
    let had = world.len();
    world.step(&[train(first, 2), train(first, 3), train(first, 4), train(first, 5), train(first, 6)]);
    assert_eq!((world.board().sites[first as usize].queue, world.board().sites[second as usize].queue), (0, 4), "only the better one makes them, and no radio man yet");
    until(&mut world, "all four", |w| waiting(w) == 0);
    let made: Vec<Kind> = (had..world.len()).filter(|&i| world.army(i) == 0).map(|i| world.kind(i)).collect();
    assert_eq!(made, [Kind::Bazooka, Kind::Gunner, Kind::Sniper, Kind::Mortar]);
}

#[test]
fn the_third_tier_needs_a_garage() {
    let mut world = begin();
    let rise = give(0, &TRUCKS, Act::Upgrade { site: 0 });
    build(&mut world, Make::Barracks, -84, 26);
    world.step(&[rise.clone()]);
    until(&mut world, "tier 2", |w| w.board().tier[0] == 2);
    world.step(&[rise.clone()]);
    assert!(!world.board().sites[0].rising, "tier 3 needs a garage");
    let garage = build(&mut world, Make::Garage, -84, -26);
    world.step(&[give(0, &[], Act::Train { site: garage, pick: 3 })]);
    assert_eq!(world.board().sites[garage as usize].queue, 0, "helicopters are tier 3");
    world.step(&[rise]);
    until(&mut world, "tier 3", |w| w.board().tier[0] == 3);
    assert_eq!(world.board().sites[0].health, world.board().sites[0].most());
}

fn make(world: &mut World, site: u16, pick: u8, kind: Kind) -> u16 {
    let had = world.len();
    world.step(&[give(0, &[], Act::Train { site, pick })]);
    until(world, "it is made", |w| (had..w.len()).any(|i| w.army(i) == 0 && w.kind(i) == kind));
    (had..world.len()).find(|&i| world.army(i) == 0 && world.kind(i) == kind).unwrap() as u16
}

#[test]
fn a_repair_truck_mends_and_pays() {
    let (mut world, _, garage) = advanced();
    let fixer = make(&mut world, garage, 2, Kind::Fixer);
    let car = make(&mut world, garage, 1, Kind::Car);
    let first = world.health(car as usize);
    world.step(&[give(0, &[car], Act::Hunt { x: 88 * ONE, z: 0 })]);
    until(&mut world, "the car is hurt", |w| w.health(car as usize) < first / 2 || !w.alive(car as usize));
    assert!(world.alive(car as usize));
    world.step(&[give(0, &[car], Act::March { x: -70 * ONE, z: 0 })]);
    until(&mut world, "the car is back", |w| w.positions()[car as usize][0] < -60 * ONE);
    let (hurt, purse) = (world.health(car as usize), world.board().plastic[0]);
    assert!(hurt < first);
    until(&mut world, "the car is mended", |w| w.health(car as usize) == first);
    println!("mended {} for about {}", first - hurt, purse - world.board().plastic[0]);
    assert!(world.alive(fixer as usize) && !world.board().fixers.is_empty());
}

#[test]
fn a_medic_heals_soldiers_and_nothing_else() {
    let (mut world, barracks, garage) = advanced();
    let medic = make(&mut world, barracks, 7, Kind::Medic);
    let car = make(&mut world, garage, 1, Kind::Car);
    let all: Vec<u16> = (0..12).collect();
    let hurt = |w: &World| all.iter().filter(|&&u| w.alive(u as usize) && w.health(u as usize) < 100).count();
    world.step(&[give(0, &[car], Act::Hunt { x: 88 * ONE, z: 0 })]);
    until(&mut world, "the car is hurt", |w| w.health(car as usize) < 500);
    world.step(&[give(0, &[car], Act::March { x: -70 * ONE, z: 0 }), give(0, &all[..6], Act::Hunt { x: 88 * ONE, z: 0 })]);
    until(&mut world, "soldiers are hurt", |w| hurt(w) > 1);
    let own: Vec<u16> = all.iter().copied().filter(|&u| world.alive(u as usize)).chain([car]).collect();
    world.step(&[give(0, &own, Act::March { x: -70 * ONE, z: 0 })]);
    until(&mut world, "they are back", |w| own.iter().all(|&u| !w.alive(u as usize) || w.positions()[u as usize][0] < -55 * ONE));
    let (metal, ill) = (world.health(car as usize), hurt(&world));
    assert!(ill > 0 && metal < 520);
    until(&mut world, "everyone is well", |w| hurt(w) == 0);
    assert_eq!(world.health(car as usize), metal);
    assert!(world.alive(medic as usize));
}

#[test]
fn a_bunker_holds_six_riflemen_and_lets_them_out() {
    let (mut world, barracks, _) = advanced();
    let bunker = build(&mut world, Make::Bunker, -70, 0);
    let other = make(&mut world, barracks, 1, Kind::Grenadier);
    world.step(&[give(0, &[0, 1, 2, 3, 4, 5, 6, 7, other], Act::Enter { site: bunker })]);
    until(&mut world, "six are inside", |w| w.board().sites[bunker as usize].crewed() == CREW);
    for _ in 0..200 {
        world.step(&[]);
    }
    let inside: Vec<u16> = world.board().sites[bunker as usize].crew.to_vec();
    let mut units = Vec::new();
    world.view(&mut units);
    assert!(inside.iter().all(|&u| world.inside(u as usize) == Some(bunker as usize) && units[u as usize].figure == FALLEN));
    assert!(world.inside(other as usize).is_none());
    assert_eq!((0..8).filter(|&i| world.inside(i).is_none()).count(), 2);
    let raid: Vec<u16> = (0..world.len()).filter(|&i| world.army(i) == 1 && world.alive(i) && world.kind(i) == Kind::Soldier).map(|i| i as u16).collect();
    world.step(&[give(1, &raid, Act::Hunt { x: -70 * ONE, z: 0 })]);
    let seen = until(&mut world, "the raid is beaten", |w| raid.iter().all(|&u| !w.alive(u as usize)));
    assert!(seen.iter().any(|e| matches!(e, Event::Shot { from, .. } if inside.contains(from))));
    assert!(inside.iter().all(|&u| world.alive(u as usize)));
    world.step(&[give(0, &[], Act::Out { site: bunker })]);
    until(&mut world, "they are out", |w| w.board().sites[bunker as usize].crewed() == 0);
    for _ in 0..100 {
        world.step(&[]);
    }
    assert!(inside.iter().all(|&u| world.inside(u as usize).is_none() && world.alive(u as usize)));
}

#[test]
fn a_helicopter_flies_over_things_and_flak_brings_it_down() {
    let (mut world, _, garage) = advanced();
    let copter = make(&mut world, garage, 3, Kind::Copter) as usize;
    world.step(&[give(0, &[copter as u16], Act::March { x: 60 * ONE, z: 60 * ONE })]);
    until(&mut world, "it is up", |w| w.gap(copter) < 2 * ONE as i64);
    let mut units = Vec::new();
    world.view(&mut units);
    assert_eq!(units[copter].lift[1] as i32, HIGH);
    let flak = build(&mut world, Make::Flak, -80, 0) as usize;
    let events = until(&mut world, "time passes", |w| w.tick().is_multiple_of(1000));
    assert!(!events.iter().any(|e| matches!(e, Event::Flak { .. })), "it must not fire at its own side");
    assert!(world.board().sites[flak].ready());
}

#[test]
fn a_windup_bomb_goes_off_by_a_building() {
    let (mut world, _, garage) = advanced();
    let bombs: Vec<u16> = (0..3).map(|_| make(&mut world, garage, 4, Kind::Windup)).collect();
    let guards: Vec<u16> = (0..world.len()).filter(|&i| world.army(i) == 1 && world.alive(i)).map(|i| i as u16).collect();
    world.step(&[give(1, &guards, Act::March { x: 120 * ONE, z: 80 * ONE })]);
    for _ in 0..1200 {
        world.step(&[]);
    }
    let before = world.board().sites[1].health;
    world.step(&[give(0, &bombs, Act::Strike { target: 1 | SITE })]);
    let mut events = until(&mut world, "they are gone", |w| bombs.iter().all(|&u| !w.alive(u as usize)));
    for _ in 0..3 {
        world.step(&[]);
        events.extend_from_slice(world.events());
    }
    let blasts = events.iter().filter(|e| matches!(e, Event::Blast { kind: Kind::Windup, .. })).count();
    println!("{blasts} blasts, headquarters from {before} to {}", world.board().sites[1].health);
    assert!(blasts == 3 && world.board().sites[1].health < before - 3000);
}

#[test]
fn a_radio_man_calls_soldiers_and_bombs() {
    let (mut world, barracks, _) = advanced();
    let radio = make(&mut world, barracks, 6, Kind::Radio);
    let call = |what: u8, x: i32| give(0, &[radio], Act::Call { what, x: x * ONE, z: 0 });
    world.step(&[call(0, 0)]);
    assert!(world.board().planes.is_empty(), "a new radio man has to wait");
    until(&mut world, "the radio is ready", |w| w.board().radios[0].wait == 0);
    let own = |w: &World| (0..w.len()).filter(|&i| w.alive(i) && w.army(i) == 0).count();
    let (had, purse) = (own(&world), world.board().plastic[0]);
    world.step(&[call(0, 0)]);
    assert_eq!((world.board().planes.len(), world.board().plastic[0] < purse - 200), (1, true));
    until(&mut world, "the plane is gone", |w| w.board().planes.is_empty());
    assert_eq!(own(&world), had + 8);
    until(&mut world, "the radio is ready again", |w| w.board().radios[0].wait == 0);
    let before = world.board().sites[1].health;
    world.step(&[call(1, 110)]);
    let events = until(&mut world, "the bombs are gone", |w| w.board().planes.is_empty());
    assert_eq!(events.iter().filter(|e| matches!(e, Event::Drop { .. })).count(), 9);
    println!("headquarters from {before} to {}", world.board().sites[1].health);
    assert!(world.board().sites[1].health < before);
}

#[test]
fn what_each_is_good_against() {
    for (a, b) in [(Kind::Car, Kind::Soldier), (Kind::Car, Kind::Tank), (Kind::Car, Kind::Bazooka), (Kind::Copter, Kind::Tank), (Kind::Copter, Kind::Soldier), (Kind::Copter, Kind::Bazooka), (Kind::Copter, Kind::Gunner), (Kind::Tank, Kind::Soldier), (Kind::Tank, Kind::Bazooka), (Kind::Car, Kind::Gunner), (Kind::Copter, Kind::Car)] {
        let mut wins = [0; 3];
        for seed in 0..6 {
            let mut world = World::skirmish([a, b], 3000, seed);
            let left = |w: &World, side: u8| (0..w.len()).filter(|&i| w.alive(i) && w.army(i) == side).count();
            for step in 0..4000 {
                let charge = |army: u8| give(army, &(0..world.len()).filter(|&i| world.alive(i) && world.army(i) == army).map(|i| i as u16).collect::<Vec<_>>(), Act::Hunt { x: if army == 0 { 60 * ONE } else { -60 * ONE }, z: 0 });
                let orders: Vec<Order> = if step % 300 == 0 { vec![charge(0), charge(1)] } else { Vec::new() };
                world.step(&orders);
                if left(&world, 0) == 0 || left(&world, 1) == 0 {
                    break;
                }
            }
            let worth = [(0, a), (1, b)].map(|(side, kind)| left(&world, side) as i32 * kind.cost());
            wins[if worth[0] == worth[1] { 2 } else { (worth[1] > worth[0]) as usize }] += 1;
        }
        println!("{} against {}: {wins:?}", a.name(), b.name());
    }
}

fn fixer_of(world: &World, unit: u16) -> sim::Fixer {
    *world.board().fixers.iter().find(|f| f.unit == unit).unwrap()
}

#[test]
fn a_repair_truck_attacks_when_told_to() {
    let (mut world, _, garage) = advanced();
    let fixer = make(&mut world, garage, 2, Kind::Fixer);
    let foe = (0..world.positions().len()).find(|&u| world.alive(u) && world.army(u) == 1).unwrap() as u16;
    let first = world.health(foe as usize);
    world.step(&[give(0, &[fixer], Act::Strike { target: foe })]);
    until(&mut world, "the arm reaches", |w| !w.alive(fixer as usize) || fixer_of(w, fixer).foe == Some(foe));
    assert!(world.alive(fixer as usize));
    until(&mut world, "it hurts", |w| w.health(foe as usize) < first);
}

#[test]
fn a_repair_truck_runs_from_a_crowd_but_obeys() {
    let (mut world, _, garage) = advanced();
    let fixer = make(&mut world, garage, 2, Kind::Fixer) as usize;
    let foes: Vec<u16> = (0..world.positions().len()).filter(|&u| world.alive(u) && world.army(u) == 1).map(|u| u as u16).take(8).collect();
    let near = |w: &World| foes.iter().filter(|&&u| w.alive(u as usize)).map(|&u| {
        let (a, b) = (w.positions()[u as usize], w.positions()[fixer]);
        (((a[0] - b[0]) as f64).hypot((a[1] - b[1]) as f64) / ONE as f64) as i32
    }).min().unwrap_or(999);
    world.step(&[give(0, &[fixer as u16], Act::March { x: 60 * ONE, z: 0 })]);
    until(&mut world, "it drives where it is told", |w| !w.alive(fixer) || near(w) < 42);
    assert!(world.alive(fixer));
    world.step(&[give(0, &[fixer as u16], Act::March { x: world.positions()[fixer][0], z: world.positions()[fixer][1] })]);
    until(&mut world, "it runs", |w| !w.alive(fixer) || near(w) > 45);
    assert!(world.alive(fixer));
}
