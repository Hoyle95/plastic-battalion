use sim::{Act, Event, HALF_X, Kind, Make, ONE, Order, SITE, Skill, Start, World};

const HOME: [i32; 2] = [-100 * ONE, 0];
const AT: [i32; 2] = [-76 * ONE, 18 * ONE];

fn begin(plastic: i32) -> World {
    let start = Start { ai: [Skill::Person, Skill::Person, Skill::Empty, Skill::Empty], plastic, trucks: 3, soldiers: 12, fog: false, ..Start::default() };
    World::with_bases(&[], &[[-120 * ONE, 30 * ONE], [120 * ONE, -30 * ONE]], HOME, 7, start)
}

fn give(army: u8, units: &[u16], act: Act) -> Order {
    Order { army, units: units.to_vec(), act }
}

fn run(world: &mut World, ticks: usize) -> Vec<Event> {
    let mut all = Vec::new();
    for _ in 0..ticks {
        world.step(&[]);
        all.extend_from_slice(world.events());
    }
    all
}

fn until(world: &mut World, what: &str, done: impl Fn(&World) -> bool) {
    for _ in 0..12000 {
        if done(world) {
            return;
        }
        world.step(&[]);
    }
    panic!("never happened: {what}");
}

fn tower(world: &mut World) -> u16 {
    let trucks: Vec<u16> = (12..15).collect();
    world.step(&[give(0, &trucks, Act::Build { make: Make::Tower as u8, turn: 0, x: AT[0], z: AT[1] })]);
    assert_eq!(world.board().sites.len(), 3);
    until(world, "the tower is built", |w| w.board().sites[2].ready());
    2
}

fn raise(world: &mut World, level: u8) {
    world.gift(4000);
    while world.board().sites[2].level < level {
        let next = world.board().sites[2].level + 1;
        world.step(&[give(0, &[12, 13, 14], Act::Upgrade { site: 2 })]);
        assert!(world.board().sites[2].rising);
        until(world, "the tower is upgraded", |w| w.board().sites[2].level == next);
    }
}

fn man(world: &mut World, unit: u16) {
    world.step(&[give(0, &[unit], Act::Enter { site: 2 })]);
    until(world, "the soldier is at the top", |w| w.board().sites[2].manned());
    assert_eq!(world.board().sites[2].guard, Some(unit));
    assert_eq!(world.inside(unit as usize), Some(2));
}

fn raiders(world: &World, count: usize) -> Vec<u16> {
    (0..world.len()).filter(|&i| world.army(i) == 1 && world.alive(i) && world.kind(i) == Kind::Soldier).take(count).map(|i| i as u16).collect()
}

fn raid(world: &mut World, units: &[u16]) {
    world.step(&[give(1, units, Act::Hunt { x: AT[0] + 14 * ONE, z: AT[1] })]);
}

fn clear(world: &mut World, keep: u16) {
    let rest: Vec<u16> = (0..12).filter(|&u| u != keep).collect();
    world.step(&[give(0, &rest, Act::March { x: -(HALF_X - 6) * ONE, z: -70 * ONE })]);
}

#[test]
fn an_empty_tower_never_shoots() {
    let mut world = begin(400);
    tower(&mut world);
    clear(&mut world, 99);
    let foes = raiders(&world, 3);
    raid(&mut world, &foes);
    let events = run(&mut world, 1500);
    assert!(!events.iter().any(|e| matches!(e, Event::Shot { from, .. } if from & SITE != 0 || world.army(*from as usize) == 0)));
    assert!(world.board().sites[2].health < 2000, "nobody attacked the empty tower");
}

#[test]
fn a_soldier_climbs_in_shoots_and_climbs_out() {
    let mut world = begin(400);
    tower(&mut world);
    man(&mut world, 0);
    clear(&mut world, 0);
    world.step(&[give(0, &[0], Act::March { x: 0, z: 0 })]);
    assert_eq!(world.board().sites[2].guard, Some(0), "marching orders should not empty a tower");
    let foes = raiders(&world, 1);
    raid(&mut world, &foes);
    let events = run(&mut world, 1500);
    assert!(events.iter().any(|e| matches!(e, Event::Shot { from: 0, .. })));
    if world.alive(0) {
        world.step(&[give(1, &[], Act::Out { site: 2 })]);
        assert!(!world.board().sites[2].leaving, "only the owner may empty it");
        world.step(&[give(0, &[], Act::Out { site: 2 })]);
        until(&mut world, "the soldier is out", |w| w.board().sites[2].guard.is_none());
        assert_eq!(world.inside(0), None);
        let p = world.positions()[0];
        assert!((p[0] - AT[0]).abs() < 12 * ONE && (p[1] - AT[1]).abs() < 12 * ONE);
        world.step(&[give(0, &[0], Act::March { x: -60 * ONE, z: 40 * ONE })]);
        run(&mut world, 400);
        assert!(world.gap(0) < 3 * ONE as i64);
    }
}

#[test]
fn without_a_roof_the_soldier_goes_first_and_the_tower_after() {
    let mut world = begin(400);
    tower(&mut world);
    man(&mut world, 0);
    clear(&mut world, 0);
    let whole = world.board().sites[2].health;
    let foes = raiders(&world, 10);
    raid(&mut world, &foes);
    let mut fell = false;
    for _ in 0..6000 {
        world.step(&[]);
        if world.alive(0) {
            assert_eq!(world.board().sites[2].health, whole, "the tower was hurt while the soldier lived");
        } else {
            fell = true;
            assert_eq!(world.board().sites[2].guard, None);
        }
        if !world.board().sites[2].alive() {
            break;
        }
    }
    assert!(fell && !world.board().sites[2].alive());
}

#[test]
fn a_roof_keeps_the_soldier_until_the_tower_falls() {
    let mut world = begin(400);
    tower(&mut world);
    man(&mut world, 0);
    raise(&mut world, 2);
    assert_eq!(world.board().sites[2].guard, Some(0), "the soldier stays in while it is upgraded");
    clear(&mut world, 0);
    let foes = raiders(&world, 10);
    raid(&mut world, &foes);
    let mut shots = 0;
    for _ in 0..9000 {
        world.step(&[]);
        shots += world.events().iter().filter(|e| matches!(e, Event::Shot { from: 0, .. })).count();
        if !world.board().sites[2].alive() {
            break;
        }
        assert!(world.alive(0), "the soldier died before the tower");
    }
    assert!(shots > 5);
    assert!(!world.board().sites[2].alive() && !world.alive(0));
}

#[test]
fn a_grenadier_throws_grenades_from_the_tower() {
    let mut world = begin(400);
    tower(&mut world);
    assert_eq!(world.kind(5), Kind::Grenadier);
    man(&mut world, 5);
    clear(&mut world, 5);
    let foes = raiders(&world, 6);
    raid(&mut world, &foes);
    let events = run(&mut world, 1500);
    assert!(events.iter().any(|e| matches!(e, Event::Lob { from: 5, kind: Kind::Grenadier, .. })));
}

#[test]
fn the_mounted_gun_is_the_strongest() {
    let mut felled = [0; 3];
    for level in 1..=3 {
        let mut world = begin(400);
        tower(&mut world);
        man(&mut world, 0);
        raise(&mut world, level);
        clear(&mut world, 0);
        let foes = raiders(&world, 10);
        raid(&mut world, &foes);
        felled[level as usize - 1] = run(&mut world, 1400).iter().filter(|e| matches!(e, Event::Fall { by: 0, .. })).count();
    }
    println!("soldiers stopped at each level: {felled:?}");
    assert!(felled[2] >= 8 && felled[2] > felled[0]);
}

#[test]
fn the_top_level_needs_a_better_headquarters_and_bad_orders_do_nothing() {
    let mut world = begin(2000);
    tower(&mut world);
    world.step(&[give(0, &[12, 13, 14], Act::Enter { site: 2 })]);
    world.step(&[give(1, &raiders(&world, 3), Act::Enter { site: 2 }), give(0, &[0], Act::Enter { site: 0 }), give(0, &[0], Act::Enter { site: 900 }), give(0, &[], Act::Out { site: 900 }), give(0, &[], Act::Out { site: 2 })]);
    run(&mut world, 900);
    assert_eq!(world.board().sites[2].guard, None);
    world.step(&[give(0, &[12, 13, 14], Act::Upgrade { site: 2 })]);
    until(&mut world, "level two", |w| w.board().sites[2].level == 2);
    world.step(&[give(0, &[12, 13, 14], Act::Upgrade { site: 2 })]);
    assert!(!world.board().sites[2].rising, "level three needs a level two headquarters");
}

#[test]
fn melting_a_manned_tower_lets_the_soldier_out_first() {
    let mut world = begin(400);
    tower(&mut world);
    man(&mut world, 0);
    world.step(&[give(0, &[12, 13, 14], Act::Burn { target: 2 | SITE })]);
    until(&mut world, "the tower is melted", |w| !w.board().sites[2].alive());
    assert!(world.alive(0));
    assert_eq!(world.inside(0), None);
}

#[test]
fn a_new_soldier_can_be_sent_and_a_full_tower_refuses() {
    let mut world = begin(400);
    tower(&mut world);
    man(&mut world, 0);
    world.step(&[give(0, &[1, 2, 3], Act::Enter { site: 2 })]);
    run(&mut world, 400);
    assert_eq!(world.board().sites[2].guard, Some(0));
    world.step(&[give(0, &[], Act::Out { site: 2 })]);
    until(&mut world, "empty", |w| w.board().sites[2].guard.is_none());
    world.step(&[give(0, &[1, 2, 3], Act::Enter { site: 2 })]);
    until(&mut world, "another goes in", |w| w.board().sites[2].manned());
    let inside = (0..world.len()).filter(|&i| world.inside(i).is_some()).count();
    assert_eq!(inside, 1);
}

#[test]
fn the_computer_mans_and_upgrades_its_towers() {
    let start = Start { ai: [Skill::Person, Skill::Hard, Skill::Empty, Skill::Empty], trucks: 3, soldiers: 12, fog: false, ..Start::default() };
    let mut world = World::with_bases(&[], &[[-120 * ONE, 30 * ONE], [120 * ONE, -30 * ONE], [100 * ONE, 60 * ONE]], HOME, 8, start);
    let (mut manned, mut best) = (false, 0);
    for _ in 0..20 * 60 * 14 {
        world.step(&[]);
        for s in world.board().sites.iter().filter(|s| s.army == 1 && s.make == Make::Tower && s.alive()) {
            manned |= s.manned();
            best = best.max(s.level);
        }
        if manned && best == 3 || world.board().over.is_some() {
            break;
        }
    }
    assert!(manned && best > 1, "manned: {manned}, best level: {best}");
}

#[test]
fn the_top_level_goes_when_the_soldier_does() {
    let mut world = begin(400);
    tower(&mut world);
    raise(&mut world, 2);
    let paid = world.board().sites[2].paid;
    world.step(&[give(0, &[12, 13, 14], Act::Upgrade { site: 2 })]);
    assert!(!world.board().sites[2].rising, "level three needs a soldier inside");
    man(&mut world, 0);
    raise(&mut world, 3);
    assert_eq!(world.board().sites[2].paid, paid + 150);
    world.step(&[give(0, &[], Act::Out { site: 2 })]);
    until(&mut world, "the soldier is out", |w| w.board().sites[2].guard.is_none());
    world.step(&[]);
    let site = world.board().sites[2];
    assert_eq!((site.level, site.paid, site.health), (2, paid, site.most()));
    man(&mut world, 1);
    raise(&mut world, 3);
    assert_eq!(world.board().sites[2].level, 3);
}

#[test]
fn leaving_during_the_last_upgrade_gives_the_plastic_back() {
    let mut world = begin(400);
    tower(&mut world);
    man(&mut world, 0);
    raise(&mut world, 2);
    world.step(&[give(0, &[12, 13, 14], Act::Upgrade { site: 2 })]);
    until(&mut world, "some is paid", |w| w.board().sites[2].extra > 10);
    world.step(&[give(0, &[], Act::Out { site: 2 })]);
    until(&mut world, "it stops", |w| !w.board().sites[2].rising);
    assert_eq!((world.board().sites[2].level, world.board().sites[2].extra), (2, 0));
}

#[test]
fn every_soldier_makes_a_different_tower() {
    for level in 1..=3 {
        let mut world = begin(400);
        let made = world.towers(level);
        assert_eq!(made.len(), 8);
        let sites: Vec<_> = made.iter().map(|&n| world.board().sites[n]).collect();
        assert!(sites.iter().all(|s| s.manned() && s.level == level));
        let reach: Vec<i32> = sites.iter().map(|s| s.scope(Some(s.who))[0] / ONE).collect();
        println!("level {level}: {:?}", sites.iter().zip(&reach).map(|(s, r)| (s.who.name(), *r, s.scope(None)[1] / ONE)).collect::<Vec<_>>());
        assert!(reach[7] == 0 && sites[7].nurses() > 0 && sites[6].hears() > 100 * ONE);
        let foes = raiders(&world, 12);
        raid(&mut world, &foes);
        let events = run(&mut world, 1600);
        let fired = |n: usize| {
            let guard = world.board().sites[made[n]].guard;
            events.iter().any(|e| matches!(e, Event::Shot { from, .. } | Event::Lob { from, .. } if Some(*from) == guard))
        };
        println!("  fired: {:?}", (0..8).map(fired).collect::<Vec<_>>());
    }
}
