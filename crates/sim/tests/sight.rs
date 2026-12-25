use sim::{ARMIES, Act, Event, FALLEN, Kind, Make, Memory, ONE, Obstacle, Order, SITE, Skill, Start, UnitView, World};

const HOME: [i32; 2] = [-118 * ONE, 34 * ONE];

fn begin(team: [u8; ARMIES], seats: usize) -> World {
    let ai = std::array::from_fn(|n| if n < seats { Skill::Person } else { Skill::Empty });
    World::with_bases(&[], &[[0, 0], [-100 * ONE, 0]], HOME, 7, Start { ai, team, trucks: 1, soldiers: 12, plastic: 5000, ..Start::default() })
}

fn own(world: &World, army: u8) -> Vec<u16> {
    (0..world.len()).filter(|&i| world.army(i) == army && world.alive(i) && world.kind(i) != Kind::Truck).map(|i| i as u16).collect()
}

fn give(army: u8, units: &[u16], act: Act) -> Order {
    Order { army, units: units.to_vec(), act }
}

fn run(world: &mut World, ticks: usize) {
    for _ in 0..ticks {
        world.step(&[]);
    }
}

fn copy(world: &World, army: u8, memory: &mut Memory) -> (Vec<UnitView>, sim::Board, Vec<Event>) {
    let (mut units, mut board, mut events) = (Vec::new(), world.board().clone(), world.events().to_vec());
    world.view(&mut units);
    world.veil(army, memory, &mut units, &mut board, &mut events);
    (units, board, events)
}

fn shown(units: &[UnitView], army: u8) -> usize {
    units.iter().filter(|u| u.army == army && u.figure != FALLEN).count()
}

#[test]
fn far_enemies_are_hidden_until_someone_looks() {
    let mut world = begin([0, 1, 2, 3], 2);
    let mut memory = Memory::default();
    run(&mut world, 10);
    let (units, board, _) = copy(&world, 0, &mut memory);
    assert_eq!((shown(&units, 0), shown(&units, 1)), (13, 0));
    assert!(board.sites[0].alive() && !board.sites[1].alive() && board.count[1] == 0);
    let scouts = own(&world, 0);
    world.step(&[give(0, &scouts[..1], Act::March { x: 118 * ONE, z: 10 * ONE })]);
    for _ in 0..2000 {
        world.step(&[]);
        if copy(&world, 0, &mut memory).1.sites[1].alive() {
            break;
        }
    }
    let (units, board, _) = copy(&world, 0, &mut memory);
    assert!(board.sites[1].alive() && shown(&units, 1) > 0);
}

#[test]
fn a_building_is_remembered_as_it_was() {
    let mut world = begin([0, 1, 2, 3], 2);
    let mut memory = Memory::default();
    let scout = own(&world, 0)[0];
    world.step(&[give(0, &[scout], Act::March { x: 118 * ONE, z: 10 * ONE })]);
    let builder = (0..world.len()).find(|&i| world.army(i) == 1 && world.kind(i) == Kind::Truck).unwrap() as u16;
    for _ in 0..1200 {
        world.step(&[]);
        copy(&world, 0, &mut memory);
    }
    assert!(copy(&world, 0, &mut memory).1.sites[1].alive());
    let raiders = own(&world, 1);
    world.step(&[give(1, &raiders, Act::Hunt { x: 118 * ONE, z: 10 * ONE })]);
    for _ in 0..900 {
        world.step(&[]);
        copy(&world, 0, &mut memory);
    }
    assert!(!world.alive(scout as usize));
    world.step(&[give(1, &[builder], Act::Build { make: Make::Barracks as u8, turn: 0, x: 96 * ONE, z: -34 * ONE })]);
    run(&mut world, 1500);
    let (units, board, _) = copy(&world, 0, &mut memory);
    assert!(world.board().sites[2].alive() && !board.sites[2].alive());
    assert!(board.sites[1].alive() && shown(&units, 1) == 0);
}

#[test]
fn friends_share_what_they_see() {
    let mut world = begin([0, 1, 0, 1], 4);
    run(&mut world, 10);
    let (units, board, _) = copy(&world, 0, &mut Memory::default());
    assert_eq!((shown(&units, 2), shown(&units, 1), shown(&units, 3)), (13, 0, 0));
    assert!(board.sites[2].alive() && board.sees(0, world.board().sites[2].at));
}

#[test]
fn nobody_can_be_told_to_attack_what_is_hidden() {
    let mut world = begin([0, 1, 2, 3], 2);
    run(&mut world, 10);
    let (men, foe) = (own(&world, 0), own(&world, 1)[0]);
    let before: Vec<_> = men.iter().map(|&u| world.positions()[u as usize]).collect();
    world.step(&[give(0, &men, Act::Strike { target: foe }), give(0, &men, Act::Strike { target: 1 | SITE })]);
    run(&mut world, 100);
    let moved = men.iter().zip(&before).filter(|(u, p)| (world.positions()[**u as usize][0] - p[0]).abs() > 8 * ONE).count();
    assert_eq!(moved, 0);
}

#[test]
fn the_end_shows_everything() {
    let mut world = begin([0, 1, 2, 3], 2);
    world.gift(20000);
    let men = own(&world, 0);
    world.step(&[give(0, &men, Act::Hunt { x: 100 * ONE, z: -34 * ONE })]);
    assert!(world.board().fog);
    for t in 0..60000 {
        world.step(&[]);
        if t % 400 == 0 {
            let men = own(&world, 0);
            world.step(&[give(0, &men, Act::Hunt { x: 100 * ONE, z: -34 * ONE }), give(0, &[], Act::Train { site: 0, pick: 0 })]);
        }
        if world.board().over.is_some() {
            assert!(!world.board().fog);
            return;
        }
        if own(&world, 0).is_empty() || own(&world, 1).is_empty() {
            return;
        }
    }
}

#[test]
fn a_copy_never_gives_the_hidden_away() {
    for seed in 0..6 {
        let ai = [Skill::Normal; ARMIES];
        let mut world = World::with_bases(&[], &[[0, 0], [-100 * ONE, 0], [100 * ONE, 0]], HOME, seed, Start { ai, team: [0, 1, 0, 2], ..Start::default() });
        let mut memory = Memory::default();
        for _ in 0..12000 {
            world.step(&[]);
            if world.board().over.is_some() {
                break;
            }
            let (units, board, events) = copy(&world, 0, &mut memory);
            for (i, _) in units.iter().enumerate().filter(|(_, u)| board.foes(u.army, 0) && u.figure == FALLEN) {
                assert!(board.hoses.iter().all(|h| h.unit as usize != i));
            }
            for s in board.sites.iter().filter(|s| board.foes(s.army, 0) && s.alive()) {
                assert!(s.known & 1 != 0 || board.sees(0, s.at), "{s:?}");
            }
            for e in &events {
                if let Event::Blast { at, .. } = e {
                    assert!(board.sees(0, *at));
                }
            }
        }
    }
}

#[test]
fn nobody_sees_through_a_wall() {
    let ai = std::array::from_fn(|n| if n < 2 { Skill::Person } else { Skill::Empty });
    let wall = Obstacle::Rect { x: -78 * ONE, z: 34 * ONE, half_x: 3 * ONE, half_z: 10 * ONE, cos: ONE, sin: 0 };
    let mut world = World::with_bases(&[wall], &[[0, 0]], HOME, 7, Start { ai, trucks: 1, soldiers: 2, plastic: 5000, ..Start::default() });
    run(&mut world, 10);
    let (before, wall, behind) = ([-86 * ONE, 34 * ONE], [-78 * ONE, 34 * ONE], [-70 * ONE, 34 * ONE]);
    let sees = |w: &World| [before, wall, behind].map(|p| w.board().sees(0, p));
    assert_eq!(sees(&world), [true, true, false]);
    let scout = own(&world, 0)[0];
    world.step(&[give(0, &[scout], Act::March { x: -62 * ONE, z: 20 * ONE })]);
    run(&mut world, 700);
    assert_eq!(sees(&world), [true; 3]);
}

#[test]
fn a_radio_man_hears_what_nobody_sees() {
    let mut world = begin([0, 1, 2, 3], 2);
    world.parade();
    run(&mut world, 70);
    assert!(world.board().blips.is_empty());
    let men = own(&world, 1);
    let first = world.board().radios[0].unit;
    world.step(&[give(1, &men, Act::March { x: -25 * ONE, z: -30 * ONE })]);
    for _ in 0..3000 {
        world.step(&[]);
        if !world.board().blips.is_empty() {
            break;
        }
    }
    let (units, board, _) = copy(&world, 0, &mut Memory::default());
    assert!(!board.blips.is_empty() && world.alive(first as usize));
    assert!(board.blips.len() > shown(&units, 1));
    assert!(copy(&world, 1, &mut Memory::default()).1.blips.is_empty());
    assert!(board.blips.iter().all(|b| !board.sees(0, b.at)));
}
