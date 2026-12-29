use sim::{Event, HALF_X, HALF_Z, Kind, MAX_UNITS, ONE, UnitView, World};

#[test]
fn the_waves_never_end() {
    let (mut world, mut twin) = (World::with_waves(&[], &[], &[], 5), World::with_waves(&[], &[], &[], 5));
    let (mut falls, mut tanks, mut views) = ([0; 6], 0, Vec::<UnitView>::new());
    for tick in 0..24000 {
        world.step(&[]);
        if tick < 3000 {
            twin.step(&[]);
        }
        if tick == 2999 {
            assert_eq!(world.checksum(), twin.checksum());
        }
        for e in world.events() {
            if let Event::Fall { kind, .. } = e {
                falls[tick / 4000] += 1;
                tanks += (*kind == Kind::Tank) as usize;
            }
        }
        if tick % 20 == 0 {
            world.view(&mut views);
            for army in 0..4 {
                let living = (0..world.len()).filter(|&i| world.alive(i) && world.army(i) == army).count();
                assert!((60..=300).contains(&living), "army {army} has {living} at {tick}");
            }
            let on = |v: &UnitView| v.to[0].abs() <= HALF_X as f32 + 3.0 && v.to[1].abs() <= HALF_Z as f32 + 3.0 && v.high().iter().all(|h| (-7.1..20.0).contains(h)) && (v.to[0] - v.from[0]).hypot(v.to[1] - v.from[1]) < 4.0 || v.figure == sim::FALLEN;
            assert!(views.iter().all(on));
            let middle = views.iter().filter(|v| v.figure != sim::FALLEN && v.to[0].hypot(v.to[1]) < 60.0).count();
            assert!(tick < 1000 || middle > 40, "only {middle} in the middle at {tick}");
            let guns = world.board().guns.iter().filter(|g| world.alive(g.unit as usize)).count();
            assert!(guns == world.board().guns.len() && guns <= 12);
        }
    }
    println!("{falls:?} falls, {tanks} tanks, {} numbers used", world.len());
    assert!(falls.iter().all(|f| *f > 500) && tanks > 5 && world.len() < MAX_UNITS / 4 && ONE > 0);
}
