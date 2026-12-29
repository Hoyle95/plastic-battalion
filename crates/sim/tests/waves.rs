use sim::{ARMIES, Event, FALLEN, HALF_X, HALF_Z, Kind, Make, ONE, UnitView, World};

fn table() -> World {
    let corners = [[1, 1], [-1, -1], [1, -1], [-1, 1]];
    let piles: Vec<[i32; 2]> = corners.iter().flat_map(|c| [[-152, 42], [-94, 100], [-92, 56], [-36, 48]].map(|p| [p[0] * c[0] * ONE, p[1] * c[1] * ONE])).collect();
    World::with_waves(&[], &piles, &[[0, -24 * ONE], [0, 24 * ONE]], [-132 * ONE, 76 * ONE], 5)
}

#[test]
fn the_menu_battle_never_ends() {
    let (mut world, mut twin) = (table(), table());
    let (mut falls, mut tanks, mut crashes, mut views) = ([0; 6], 0, 0, Vec::<UnitView>::new());
    let mut weakest = [[usize::MAX; 2]; ARMIES];
    for army in 0..ARMIES as u8 {
        assert!(world.board().sites.iter().filter(|s| s.army == army && s.ready()).count() == 9, "army {army} starts without its whole base");
    }
    for tick in 0..24000 {
        world.step(&[]);
        if tick < 3000 {
            twin.step(&[]);
        }
        if tick == 2999 {
            assert_eq!(world.checksum(), twin.checksum());
        }
        for e in world.events() {
            match e {
                Event::Fall { kind, .. } => {
                    falls[tick / 4000] += 1;
                    tanks += (*kind == Kind::Tank) as usize;
                }
                Event::Crash { .. } => crashes += 1,
                _ => {}
            }
        }
        if tick % 20 == 0 {
            world.view(&mut views);
            assert!(world.board().over.is_none() && world.board().out == [false; ARMIES]);
            for army in 0..ARMIES as u8 {
                let living = (0..world.len()).filter(|&i| world.alive(i) && world.army(i) == army).count();
                let sites = world.board().sites.iter().filter(|s| s.army == army && s.alive()).count();
                assert!(living <= 260, "army {army} has {living} at {tick}");
                assert!(world.board().sites.iter().any(|s| s.army == army && s.ready() && s.make == Make::Quarters));
                let low = &mut weakest[army as usize];
                *low = [low[0].min(living), low[1].min(sites)];
            }
            assert!(views.iter().all(|v| v.figure == FALLEN || v.to[0].abs() <= HALF_X as f32 + 3.0 && v.to[1].abs() <= HALF_Z as f32 + 3.0));
            if tick % 2000 == 0 {
                let count = |a: u8| (0..world.len()).filter(|&i| world.alive(i) && world.army(i) == a).count();
                let middle = views.iter().filter(|v| v.figure != FALLEN && v.to[0].hypot(v.to[1]) < 60.0).count();
                let sites = [0, 1, 2, 3].map(|a| world.board().sites.iter().filter(|s| s.army == a && s.alive()).count());
                println!("{tick}: {:?} living, {middle} in the middle, {sites:?} buildings", [0, 1, 2, 3].map(count));
            }
        }
    }
    println!("{falls:?} falls, {tanks} tanks, {crashes} buildings, {} numbers, {} sites, {} piles, least {weakest:?}", world.len(), world.board().sites.len(), world.board().piles.len());
    assert!(falls.iter().all(|f| *f > 500) && tanks > 5);
    assert!(weakest.iter().all(|w| w[0] >= 25 && w[1] >= 2), "{weakest:?}");
    assert!(world.len() < 4000 && world.board().sites.len() < 200);
}
