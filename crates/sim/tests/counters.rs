use sim::{Act, Kind, Make, ONE, Order, Skill, Start, World};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const KINDS: [Kind; 9] = [Kind::Soldier, Kind::Grenadier, Kind::Gunner, Kind::Bazooka, Kind::Sniper, Kind::Mortar, Kind::Car, Kind::Tank, Kind::Copter];
const SEEDS: u64 = 10;

fn give(army: u8, units: Vec<u16>, act: Act) -> Order {
    Order { army, units, act }
}

fn fight(a: Kind, b: Kind, plastic: i32, seed: u64) -> i32 {
    let mut world = World::skirmish([a, b], plastic, seed);
    let own = |w: &World, side: u8| (0..w.len()).filter(|&i| w.alive(i) && w.army(i) == side).map(|i| i as u16).collect::<Vec<_>>();
    let first = [0, 1].map(|s| own(&world, s).len().max(1));
    for step in 0..3000 {
        let orders: Vec<Order> = if step % 300 == 0 { [0u8, 1].map(|s| give(s, own(&world, s), Act::Hunt { x: if s == 0 { 60 * ONE } else { -60 * ONE }, z: 0 })).into() } else { Vec::new() };
        world.step(&orders);
        if own(&world, 0).is_empty() || own(&world, 1).is_empty() {
            break;
        }
    }
    let left = [0u8, 1].map(|s| own(&world, s).iter().map(|&u| world.health(u as usize)).sum::<i32>() * 100 / (first[s as usize] as i32 * [a, b][s as usize].health()));
    left[0] - left[1]
}

fn table() -> Vec<Vec<i32>> {
    let jobs: Vec<(usize, usize)> = (0..KINDS.len()).flat_map(|a| (a + 1..KINDS.len()).map(move |b| (a, b))).collect();
    let next = AtomicUsize::new(0);
    let table = Mutex::new(vec![vec![0; KINDS.len()]; KINDS.len()]);
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| while let Some(&(a, b)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                let score = (0..SEEDS).map(|seed| if seed % 2 == 0 { fight(KINDS[a], KINDS[b], 1800, seed) } else { -fight(KINDS[b], KINDS[a], 1800, seed) }).sum::<i32>() / SEEDS as i32;
                let mut table = table.lock().unwrap();
                (table[a][b], table[b][a]) = (score, -score);
            });
        }
    });
    table.into_inner().unwrap()
}

#[test]
#[ignore]
fn who_beats_whom() {
    let table = table();
    print!("{:>16}", "");
    KINDS.iter().for_each(|k| print!("{:>9.8}", k.name()));
    println!();
    for (a, row) in table.iter().enumerate() {
        print!("{:>16}", KINDS[a].name());
        row.iter().for_each(|v| print!("{v:>9}"));
        println!("  mean {}", row.iter().sum::<i32>() / (KINDS.len() as i32 - 1));
    }
}

#[test]
fn each_unit_has_something_that_beats_it() {
    use Kind::*;
    let pairs = [(Soldier, Bazooka), (Grenadier, Soldier), (Gunner, Bazooka), (Gunner, Copter), (Sniper, Gunner), (Sniper, Mortar), (Mortar, Grenadier), (Bazooka, Tank), (Bazooka, Car), (Bazooka, Copter), (Car, Sniper), (Tank, Car), (Copter, Tank), (Copter, Mortar)];
    std::thread::scope(|s| {
        for (a, b) in pairs {
            s.spawn(move || {
                let score = (0..6).map(|seed| if seed % 2 == 0 { fight(a, b, 1800, seed) } else { -fight(b, a, 1800, seed) }).sum::<i32>() / 6;
                println!("{} against {}: {score}", a.name(), b.name());
                assert!(score >= 10, "{} should beat {}: {score}", a.name(), b.name());
            });
        }
    });
}

#[test]
fn buildings_take_as_long_as_the_button_says() {
    let mut checked = 0;
    for make in Make::ALL {
        let start = Start { ai: [Skill::Person, Skill::Person, Skill::Empty, Skill::Empty], trucks: 1, soldiers: 0, fog: false, ..Start::default() };
        let mut world = World::with_bases(&[], &[[-130 * ONE, 40 * ONE], [130 * ONE, -40 * ONE]], [-110 * ONE, 0], 3, start);
        world.gift(90000);
        world.step(&[give(0, vec![0], Act::Build { make: make as u8, turn: 0, x: -84 * ONE, z: 24 * ONE })]);
        if world.board().sites.len() < 3 {
            continue;
        }
        let time = (0..3000).find(|_| {
            world.step(&[]);
            world.board().sites.get(2).is_some_and(|s| s.ready())
        });
        let (took, said) = (time.unwrap() / 20, Make::wait(make.plan().cost));
        println!("{}: took {took} s, said {said} s", make.plan().name);
        assert!((took - said).abs() <= 4);
        checked += 1;
    }
    assert!(checked >= 4, "{checked}");
}
