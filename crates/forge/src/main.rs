mod base;
mod battle;
mod brick;
mod font;
mod house;
mod mesher;
mod order;
mod pixels;
mod props;
mod rig;
mod room;
mod sdf;
mod soldier;
mod solid;
mod music;
mod sound;

use kit::math::{Vec3, vec3};
use std::f32::consts::TAU;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

fn sculpt(name: &str, model: &dyn mesher::Model, cell: f32, targets: &[usize], far: Option<usize>, reach: f32) {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    if wanted.iter().any(|w| w == "only") && !wanted.iter().any(|w| w == name) {
        return;
    }
    let start = Instant::now();
    let raw = mesher::surface_nets(model, cell);
    let mut lods: Vec<_> = mesher::simplify(model, &raw, targets)
        .iter()
        .map(|lod| mesher::finish(model, lod, cell * 0.35, reach))
        .collect();
    if let Some(target) = far {
        let bold = mesher::Bold { model, grow: cell * 1.2 };
        let raw = mesher::surface_nets(&bold, cell * 3.4);
        let lod = &mesher::simplify(&bold, &raw, &[target])[0];
        lods.push(mesher::finish(&bold, lod, cell * 3.0, reach));
    }
    let (center, extent) = mesher::frame_of(model);
    let sizes: Vec<_> = lods.iter().map(|l| l.1.len() / 3).collect();
    save(&format!("meshes/{name}.mesh"), &order::write(center, extent, &lods));
    println!("{name}: {} triangles to {sizes:?} in {:.1?}", raw.triangles.len(), start.elapsed());
}

fn write(path: &Path, data: &[u8]) {
    let mut half = path.as_os_str().to_owned();
    half.push(".part");
    let done = std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).and_then(|_| std::fs::write(&half, data)).and_then(|_| std::fs::rename(&half, path));
    if let Err(e) = done {
        stop(&format!("Can't write {}: {e}", path.display()));
    }
}

fn stop(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(1)
}

fn save(path: &str, data: &[u8]) {
    write(&Path::new("assets").join(path), data);
}

const ARMY: [&str; 9] = ["rifleman", "charger", "grenadier", "bazooka", "gunner", "sniper", "mortar", "radio", "medic"];

const POSTS: [(&str, f32, [usize; 3]); 56] = [
    ("tower", 0.036, [16000, 6000, 2000]),
    ("tower_roof", 0.036, [26000, 9000, 3000]),
    ("tower_gun", 0.036, [30000, 10000, 3200]),
    ("mount", 0.018, [9000, 3000, 900]),
    ("mount_twin", 0.018, [11000, 3600, 1100]),
    ("mount_lobber", 0.018, [9000, 3000, 900]),
    ("mount_rockets", 0.018, [11000, 3600, 1100]),
    ("mount_rifle", 0.018, [9000, 3000, 900]),
    ("mount_mortar", 0.018, [9000, 3000, 900]),
    ("mount_mast", 0.018, [9000, 3000, 900]),
    ("mount_aid", 0.018, [9000, 3000, 900]),
    ("tank", 0.024, [50000, 9000, 2600]),
    ("turret", 0.022, [16000, 4500, 1300]),
    ("track", 0.024, [9000, 2400, 700]),
    ("truck", 0.022, [34000, 9000, 2600]),
    ("arm", 0.012, [3000, 900, 280]),
    ("torch", 0.012, [3600, 1100, 320]),
    ("hatch", 0.014, [2200, 700, 220]),
    ("nozzle", 0.016, [3000, 900, 280]),
    ("quarters", 0.045, [44000, 13000, 3600]),
    ("barracks", 0.04, [40000, 12000, 3200]),
    ("depot", 0.036, [40000, 12000, 3200]),
    ("garage", 0.045, [44000, 13000, 3600]),
    ("annex", 0.036, [26000, 8000, 2400]),
    ("barracks_top", 0.032, [22000, 6500, 2000]),
    ("annex_top", 0.032, [20000, 6000, 1900]),
    ("flag", 0.03, [5000, 1600, 500]),
    ("shard", 0.022, [1600, 600, 200]),
    ("bomb", 0.018, [2400, 800, 240]),
    ("grenade", 0.016, [2400, 800, 240]),
    ("rocket", 0.018, [2400, 800, 240]),
    ("car", 0.022, [30000, 8000, 2400]),
    ("car_gun", 0.016, [12000, 3600, 1100]),
    ("fixer", 0.022, [36000, 9500, 2700]),
    ("fixer_arm", 0.02, [9000, 2800, 900]),
    ("fixer_reach", 0.018, [4000, 1300, 420]),
    ("fixer_tool", 0.014, [9000, 2800, 900]),
    ("bunker", 0.04, [36000, 11000, 3000]),
    ("copter", 0.022, [34000, 9000, 2600]),
    ("rotor", 0.02, [5000, 1600, 500]),
    ("tail_rotor", 0.012, [2400, 800, 260]),
    ("windup", 0.026, [22000, 6500, 2000]),
    ("windup_foot", 0.02, [5000, 1600, 500]),
    ("windup_key", 0.02, [5000, 1600, 500]),
    ("flak", 0.034, [40000, 12000, 3200]),
    ("flak_gun", 0.022, [18000, 5200, 1600]),
    ("plane", 0.064, [30000, 9000, 2600]),
    ("prop", 0.024, [3000, 1000, 320]),
    ("chute", 0.036, [24000, 8000, 2600]),
    ("cap", 0.011, [5600, 1500, 320]),
    ("peg", 0.014, [4400, 1300, 320]),
    ("button", 0.0095, [4400, 1200, 240]),
    ("die", 0.011, [4400, 1200, 260]),
    ("straw", 0.01, [3600, 1000, 200]),
    ("dino", 0.075, [24000, 7000, 2200]),
    ("bucket", 0.07, [28000, 8500, 2600]),
];

const FLAT: [&str; 7] = ["quarters", "annex_top", "barracks_top", "barracks", "depot", "garage", "bunker"];

const HARD: [(&str, usize, f32); 20] = [
    ("tank", 3, 4.2),
    ("turret", 1, 4.2),
    ("car", 3, 4.2),
    ("truck", 3, 4.2),
    ("fixer", 3, 4.2),
    ("copter", 1, 4.2),
    ("car_gun", 1, 4.2),
    ("barracks", 1, 4.2),
    ("depot", 2, 4.2),
    ("garage", 2, 4.2),
    ("annex", 2, 4.2),
    ("quarters", 3, 4.2),
    ("tower", 3, 4.2),
    ("tower_roof", 3, 4.2),
    ("tower_gun", 3, 2.4),
    ("bunker", 4, 4.2),
    ("flak", 4, 4.2),
    ("flak_gun", 4, 4.2),
    ("barracks_top", 4, 4.2),
    ("annex_top", 4, 4.2),
];

fn harden(name: &str, folder: &str) {
    let (_, cell, targets) = POSTS.into_iter().find(|p| p.0 == name).unwrap_or_else(|| stop(&format!("forge doesn't know {name}")));
    let figure = solid::Figure::load(&format!("{folder}/{name}.obj"));
    let model = figure.solid(None, None);
    let path = format!("assets/meshes/{name}.mesh");
    let (center, extent) = mesher::frame_of(&model);
    let old = std::fs::read(&path).unwrap_or_else(|e| stop(&format!("Can't read {path}: {e}")));
    let old = kit::mesh::read(&old);
    if (center - old.center).length() > 0.001 || (extent - old.extent).abs() > 0.001 {
        stop(&format!("{name} has changed size, so all of it must be made again: use post"));
    }
    let Some(hard) = HARD.iter().find(|h| h.0 == name) else { stop(&format!("{name} isn't in the list of models that need this")) };
    order::redo(&path, |lods| {
        distant(&model, cell, targets, hard, lods);
        if figure.groups().len() > 1 {
            rolling(&figure, cell, targets, lods);
        }
        println!("{name}: {:?}", lods.iter().map(|l| l.1.len() / 3).collect::<Vec<_>>());
    });
}

fn distant(model: &solid::Solid, cell: f32, targets: [usize; 3], &(_, first, last): &(&str, usize, f32), lods: &mut [Shape]) {
    let frame = mesher::frame_of(model);
    std::thread::scope(|s| {
        let plans = [(targets[1], 1.4, 0.015), (targets[2], 2.4, 0.045), (targets[2] / 3, last, 0.1)];
        for (level, (lod, (target, coarse, limit))) in lods.iter_mut().skip(1).zip(plans).enumerate() {
            s.spawn(move || {
                if level + 1 < first {
                    *lod = mesher::relight(model, std::mem::take(lod), frame, 0.9);
                    return;
                }
                let bold = mesher::Bold { model, grow: cell * coarse * 0.45 };
                let raw = mesher::outside(mesher::surface_nets(&bold, cell * coarse));
                assert!(mesher::loose(&raw).is_empty(), "a distant model has loose edges");
                let new = &mesher::simplify_within(&bold, &raw, &[target], limit)[0];
                *lod = mesher::relight(model, mesher::finish_in(&bold, new, cell * coarse, 0.9, frame, &|_| None), frame, 0.9);
            });
        }
    });
}

const TURNS: u8 = 128;

fn rolling(figure: &solid::Figure, cell: f32, targets: [usize; 3], lods: &mut [Shape]) {
    let whole = figure.solid(None, None);
    let frame = mesher::frame_of(&whole);
    let solids: Vec<_> = figure.groups().into_iter().map(|g| (g == "body", figure.solid(Some(&g), None))).collect();
    let raws: Vec<_> = solids.iter().map(|(_, s)| mesher::surface_nets(s, cell)).collect();
    let weights: Vec<usize> = solids.iter().zip(&raws).map(|((body, _), r)| r.triangles.len() * if *body { 2 } else { 3 }).collect();
    let total: usize = weights.iter().sum();
    let parts: Vec<Vec<Shape>> = std::thread::scope(|s| {
        let jobs: Vec<_> = solids.iter().zip(&raws).zip(&weights).map(|(((body, solid), raw), weight)| {
            let whole = &whole;
            s.spawn(move || {
                let share = targets.map(|t| t * weight / total);
                let light: &dyn mesher::Model = if *body { whole } else { solid };
                let mut near = mesher::finish_in(solid, &mesher::simplify(solid, raw, &share[..1])[0], cell * 0.35, 0.9, frame, &|_| None);
                if *body {
                    mesher::shade(light, &mut near.0, frame, 0.9);
                }
                let mut out = vec![near];
                for (target, coarse, limit) in [(share[1], 1.4, 0.015), (share[2], 2.4, 0.045)] {
                    let bold = mesher::Bold { model: solid, grow: cell * coarse * 0.45 };
                    let raw = mesher::outside(mesher::surface_nets(&bold, cell * coarse));
                    let new = &mesher::simplify_within(&bold, &raw, &[target], limit)[0];
                    out.push(mesher::relight(light, mesher::finish_in(&bold, new, cell * coarse, 0.9, frame, &|_| None), frame, 0.9));
                }
                if !*body {
                    for v in out.iter_mut().flat_map(|l| &mut l.0) {
                        let [x, y, z] = v.position.map(|c| c as f32);
                        v.surface[3] = TURNS + solid.tag(frame.0 + vec3(x, y, z) * (frame.1 / 32767.0));
                    }
                }
                out
            })
        }).collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    for (level, lod) in lods.iter_mut().take(3).enumerate() {
        *lod = Shape::default();
        parts.iter().for_each(|p| join(lod, p[level].clone()));
    }
}

fn cast(name: &str, folder: &str, cell: f32, targets: [usize; 3]) {
    let start = Instant::now();
    let figure = solid::Figure::load(&format!("{folder}/{name}.obj"));
    let model = figure.solid(None, None);
    let raw = mesher::surface_nets(&model, cell);
    let mut open = vec![mesher::loose(&raw)];
    let mut lods: Vec<_> = mesher::simplify(&model, &raw, &targets[..2]).iter().map(|l| mesher::finish(&model, l, cell * 0.35, 0.9)).collect();
    let mut rough = vec![(targets[2], 2.4), (targets[2] / 3, 4.2)];
    if lods[1].1.len() / 3 > targets[1] * 11 / 10 {
        lods.truncate(1);
        rough.insert(0, (targets[1], 1.4));
    }
    for (target, coarse) in rough {
        let bold = mesher::Bold { model: &model, grow: cell * coarse * 0.45 };
        let raw = mesher::surface_nets(&bold, cell * coarse);
        open.push(mesher::loose(&raw));
        lods.push(mesher::finish(&bold, &mesher::simplify(&bold, &raw, &[target])[0], cell * coarse, 0.9));
    }
    if FLAT.contains(&name) {
        lods = lods.into_iter().map(mesher::crisp).collect();
    }
    let (center, extent) = mesher::frame_of(&model);
    if let Some(hard) = HARD.iter().find(|h| h.0 == name) {
        distant(&model, cell, targets, hard, &mut lods);
        if figure.groups().len() > 1 {
            rolling(&figure, cell, targets, &mut lods);
        }
    }
    save(&format!("meshes/{name}.mesh"), &order::write(center, extent, &lods));
    if let Some(p) = open.iter().flatten().next() {
        println!("{name} has an open edge at {:.2} {:.2} {:.2}", p.x, p.y, p.z);
    }
    println!("{name}: loose edges {:?}, {:?} in {:.1?}", open.iter().map(Vec::len).collect::<Vec<_>>(), lods.iter().map(|l| l.1.len() / 3).collect::<Vec<_>>(), start.elapsed());
}

const SHARES: [(&str, f32, f32); 5] = [("body", 0.011, 0.52), ("head", 0.008, 0.2), ("right", 0.0075, 0.06), ("left", 0.0075, 0.06), ("weapon", 0.0085, 0.16)];

type Shape = (Vec<kit::mesh::Vertex>, Vec<u16>);

fn join(whole: &mut Shape, (vertices, indices): Shape) {
    assert!(whole.0.len() + vertices.len() <= 65536, "too many points for one mesh");
    let first = whole.0.len() as u16;
    whole.0.extend(vertices);
    whole.1.extend(indices.iter().map(|i| i + first));
}

fn recast(solid: &solid::Solid, frame: (Vec3, f32), [grow, cell, detail, target]: [f32; 4]) -> Shape {
    let bold = mesher::Bold { model: solid, grow };
    let raw = mesher::surface_nets(&bold, cell);
    mesher::finish_in(&bold, &mesher::simplify(&bold, &raw, &[target as usize])[0], detail, 0.9, frame, &|p| Some(solid.pull(p)))
}

fn middling(solid: &solid::Solid, helmet: bool, share: f32, frame: (Vec3, f32)) -> Shape {
    let [grow, cell, detail] = if helmet { [0.0, 0.012, 0.003] } else { [0.004, 0.022, 0.018] };
    recast(solid, frame, [grow, cell, detail, 2600.0 * share])
}

fn relieve(name: &str, folder: &str) {
    let figure = solid::Figure::load(&format!("{folder}/{name}.obj"));
    let frame = mesher::frame_of(&figure.solid(None, None));
    let mut whole = Shape::default();
    for (group, _, share) in SHARES {
        join(&mut whole, middling(&figure.solid(Some(group), None), group == "head" && name != "sniper", share, frame));
    }
    println!("{name}: {}", whole.1.len() / 3);
    order::swap(&format!("assets/meshes/{name}.mesh"), 2, whole);
}

fn enlist(name: &str, folder: &str) {
    let start = Instant::now();
    let figure = solid::Figure::load(&format!("{folder}/{name}.obj"));
    let frame = mesher::frame_of(&figure.solid(None, None));
    let mut lods: Vec<Shape> = vec![Default::default(); 4];
    for (group, cell, share) in SHARES {
        let solid = figure.solid(Some(group), None);
        let raw = mesher::surface_nets(&solid, cell);
        let targets = [64000.0, 6000.0].map(|n| (n * share) as usize);
        let pull = |p: Vec3| Some(solid.pull(p));
        let mut done: Vec<_> = mesher::simplify(&solid, &raw, &targets).iter().map(|l| mesher::finish_in(&solid, l, cell * 0.35, 0.9, frame, &pull)).collect();
        done.push(middling(&solid, group == "head" && name != "sniper", share, frame));
        done.push(recast(&solid, frame, [0.014, 0.04, 0.03, 760.0 * share]));
        lods.iter_mut().zip(done).for_each(|(lod, new)| join(lod, new));
    }
    save(&format!("meshes/{name}.mesh"), &order::write(frame.0, frame.1, &lods));
    println!("{name}: {:?} in {:.1?}", lods.iter().map(|l| l.1.len() / 3).collect::<Vec<_>>(), start.elapsed());
}

fn shatter(name: &str, folder: &str) {
    let figure = solid::Figure::load(&format!("{folder}/{name}.obj"));
    let rig = rig::Rig::new(name, &figure);
    let bones = rig.ready();
    for (piece, part) in [("legs", soldier::Part::Legs), ("chest", soldier::Part::Chest), ("head", soldier::Part::Head)] {
        let wreck = soldier::Wreck { whole: figure.solid(None, Some(&bones)), part, skull: rig.skull(), down: rig.down() };
        sculpt(&format!("{name}_{piece}"), &wreck, 0.024, &[7000, 1800, 600], Some(260), 0.9);
    }
}

const TABLE: usize = 12;

fn kept(name: &str) -> Vec<f32> {
    let old: Vec<f32> = std::fs::read("assets/poses.bin").unwrap_or_default().as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    let table = old.first().map_or(0, |v| *v as usize * 4);
    let starts: Vec<usize> = old.iter().take(table).map(|v| *v as usize * 4).filter(|v| *v > 0).collect();
    let which = ARMY.iter().position(|n| *n == name).unwrap();
    if which >= starts.len() {
        stop(&format!("no model or old poses for {name}"));
    }
    println!("{name}: poses kept");
    old[starts[which]..starts.get(which + 1).copied().unwrap_or(old.len())].to_vec()
}

fn drill(folder: &str) {
    let rigs: Vec<Vec<f32>> = std::thread::scope(|s| {
        let jobs: Vec<_> = ARMY.map(|name| s.spawn(move || {
            let model = format!("{folder}/{name}.obj");
            if Path::new(&model).is_file() { rig::Rig::new(name, &solid::Figure::load(&model)).pack() } else { kept(name) }
        })).into_iter().collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let mut out = Vec::new();
    let mut at = TABLE / 4;
    for r in &rigs {
        out.push(at as f32);
        at += r.len() / 4;
    }
    out.resize(TABLE, 0.0);
    out.extend(rigs.iter().flatten());
    save("poses.bin", &out.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>());
    println!("poses: {} KB", out.len() * 4 / 1024);
}

fn pipe() {
    let lods = [(24, 22, 0.014), (12, 14, 0.014), (5, 10, 0.0), (3, 6, 0.0)].map(|(rows, sides, rib): (usize, usize, f32)| {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for row in 0..=rows {
            let y = row as f32 / rows as f32;
            let (wave, slope) = ((y * 3.0 * TAU).cos(), -(y * 3.0 * TAU).sin() * 3.0 * TAU / 0.34);
            for side in 0..=sides {
                let (s, c) = (side as f32 / sides as f32 * TAU).sin_cos();
                let r = 0.2 + rib * wave;
                let q = vec3(c * r, y - 0.5, s * r) * (32767.0 / 0.5);
                vertices.push(kit::mesh::Vertex {
                    position: [q.x, q.y, q.z].map(|v| v.round().clamp(-32767.0, 32767.0) as i16),
                    thickness: 8000,
                    normal: kit::mesh::encode_normal(vec3(c, -rib * slope, s).normalize()),
                    color: [255, 255, 255, if rib > 0.0 { (225.0 + 30.0 * wave) as u8 } else { 235 }],
                    surface: [91, 0, 255, 255],
                });
                if row < rows && side < sides {
                    let (a, b) = ((row * (sides + 1) + side) as u16, ((row + 1) * (sides + 1) + side) as u16);
                    indices.extend([a, b, a + 1, a + 1, b, b + 1]);
                }
            }
        }
        (vertices, indices)
    });
    save("meshes/hose.mesh", &order::write(vec3(0.0, 0.5, 0.0), 0.5, &lods));
    println!("hose: {:?}", lods.iter().map(|l| l.1.len() / 3).collect::<Vec<_>>());
}

fn slab(name: &str, half: Vec3, bevel: f32, color: [u8; 3], rough: f32) {
    let mesh = mesher::bevel_box(half, bevel, color, rough);
    save(&format!("meshes/{name}.mesh"), &order::write(Vec3::ZERO, half.max_element(), &[mesh]));
}

fn shaders() {
    let stages = [
        ("cull", "compute", "main"),
        ("shadow", "vertex", "vertex_main"),
        ("depth", "vertex", "vertex_main"),
        ("scene_vs", "vertex", "vertex_main"),
        ("scene_fs", "fragment", "fragment_main"),
        ("screen_vs", "vertex", "vertex_main"),
        ("sky_fs", "fragment", "fragment_main"),
        ("room_vs", "vertex", "vertex_main"),
        ("room_fs", "fragment", "fragment_main"),
        ("room_blur", "compute", "main"),
        ("smoke", "compute", "main"),
        ("smoke_blur", "compute", "main"),
        ("smoke_fs", "fragment", "fragment_main"),
        ("wood", "compute", "main"),
        ("ao", "compute", "main"),
        ("ao_blur", "compute", "main"),
        ("halve", "compute", "main"),
        ("bloom_down", "compute", "main"),
        ("bloom_up", "compute", "main"),
        ("final_fs", "fragment", "fragment_main"),
        ("ring_vs", "vertex", "vertex_main"),
        ("ring_fs", "fragment", "fragment_main"),
        ("spark_vs", "vertex", "vertex_main"),
        ("spark_fs", "fragment", "fragment_main"),
        ("ui_vs", "vertex", "vertex_main"),
        ("ui_fs", "fragment", "fragment_main"),
    ];
    let slangc = std::env::var("SLANGC").unwrap_or("slangc".into());
    std::thread::scope(|s| {
        for (name, stage, entry) in stages {
            let slangc = &slangc;
            s.spawn(move || {
                let out = Command::new(slangc)
                    .args([&format!("shaders/{name}.slang"), "-target", "spirv", "-profile", "spirv_1_6"])
                    .args(["-entry", entry, "-stage", stage, "-O3", "-warnings-disable", "41012", "-matrix-layout-column-major"])
                    .args(["-fvk-use-scalar-layout", "-o", &format!("assets/shaders/{name}.spv")])
                    .output()
                    .unwrap_or_else(|_| stop("slangc not found: install Slang or set SLANGC"));
                let log = String::from_utf8_lossy(&out.stderr);
                if !log.trim().is_empty() {
                    eprintln!("{name}: {log}");
                }
                if !out.status.success() {
                    std::process::exit(1);
                }
            });
        }
    });
    println!("{} shaders", stages.len());
}

const JOBS: [&str; 12] = ["shaders", "font", "pixels", "sounds", "battle", "hose", "room", "house", "soldier", "pieces", "base", "bricks"];

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let known = |w: &String| JOBS.contains(&w.as_str()) || w == "props";
    let special = wanted.first().is_some_and(|w| w == "army" || w == "post" || w == "distant") || wanted == ["order"];
    if special && wanted[0] != "order" && !wanted.get(1).is_some_and(|f| Path::new(f).is_dir()) {
        stop(&format!("forge {} needs the folder with the models", wanted[0]));
    }
    if let Some(w) = wanted.iter().take_while(|w| *w != "only").find(|w| !special && !known(w)) {
        stop(&format!("forge doesn't know {w}. It knows: army <folder>, post <folder>, order, props, {}", JOBS.join(", ")));
    }
    let want = |n: &str| wanted.is_empty() || wanted.iter().any(|w| w == n);
    if let Some(i) = wanted.iter().position(|w| w == "army") {
        let folder = &wanted[i + 1];
        let names = &wanted[i + 2..];
        if names.is_empty() || names.iter().any(|n| n == "poses") {
            drill(folder);
        }
        if names == ["far"] {
            return std::thread::scope(|s| ARMY.iter().for_each(|name| _ = s.spawn(move || relieve(name, folder))));
        }
        for name in ARMY.iter().filter(|n| names.is_empty() || names.iter().any(|w| w == *n) || names == ["broken"]) {
            if names.iter().any(|n| n == "broken") {
                shatter(name, folder);
            } else {
                enlist(name, folder);
            }
        }
        return;
    }
    if let Some(i) = wanted.iter().position(|w| w == "post") {
        let folder = &wanted[i + 1];
        let names = &wanted[i + 2..];
        std::thread::scope(|s| {
            for (name, cell, targets) in POSTS {
                if names.is_empty() || names.iter().any(|n| n == name) {
                    s.spawn(move || cast(name, folder, cell, targets));
                }
            }
        });
        return;
    }
    if wanted.first().is_some_and(|w| w == "distant") {
        wanted[2..].iter().for_each(|name| harden(name, &wanted[1]));
        return;
    }
    if wanted == ["order"] {
        return order::again("assets/meshes");
    }
    if want("shaders") {
        shaders();
    }
    if want("font") {
        save("ui/font.bin", &font::bake());
        println!("font");
    }
    if want("pixels") {
        save("ui/icons.png", &pixels::icons());
        save("ui/pixel.png", &pixels::letters());
        println!("pixels");
    }
    if want("sounds") {
        for (name, data) in sound::bake() {
            save(&format!("sounds/{name}.wav"), &data);
        }
        save("sounds/march.tape", &music::bake());
        println!("sounds");
    }
    if want("battle") {
        save("sounds/battle.tape", &battle::bake());
        for (name, make) in music::more() {
            save(&format!("sounds/{name}.tape"), &make());
        }
        println!("battle");
    }
    if want("hose") {
        pipe();
    }
    if want("room") {
        save("room.bin", &room::bake());
        println!("room");
    }
    if want("house") {
        save("meshes/table.mesh", &order::write(Vec3::ZERO, 168.0, &[house::table()]));
        let (middle, extent, mesh) = house::room();
        println!("house: {} points, {} triangles", mesh.0.len(), mesh.1.len() / 3);
        save("meshes/room.mesh", &order::write(middle, extent, &[mesh]));
    }
    if want("soldier") {
        let targets = [24000, 6000, 1800];
        std::thread::scope(|s| {
            s.spawn(|| sculpt("../old/rifleman", &soldier::Soldier::rifleman(), 0.025, &targets, Some(700), 0.9));
            s.spawn(|| sculpt("../old/charger", &soldier::Soldier::charging(), 0.025, &targets, Some(700), 0.9));
            s.spawn(|| sculpt("../old/grenadier", &soldier::Soldier::throwing(), 0.025, &targets, Some(700), 0.9));
            s.spawn(|| sculpt("../old/bazooka", &soldier::Soldier::bazooka(), 0.025, &targets, Some(700), 0.9));
            s.spawn(|| sculpt("../old/gunner", &soldier::Soldier::gunner(), 0.025, &targets, Some(700), 0.9));
            s.spawn(|| sculpt("../old/sniper", &soldier::Soldier::sniper(), 0.025, &targets, Some(700), 0.9));
            s.spawn(|| sculpt("../old/mortar", &soldier::Soldier::mortar(), 0.025, &targets, Some(700), 0.9));
            s.spawn(|| sculpt("../old/bomb", &soldier::Shell, 0.035, &[1600, 600, 240], Some(90), 0.5));
            s.spawn(|| sculpt("../old/grenade", &soldier::Grenade, 0.035, &[1600, 600, 240], Some(90), 0.5));
            s.spawn(|| sculpt("puff", &soldier::Puff, 0.045, &[2400, 900, 320], Some(120), 0.6));
            s.spawn(|| sculpt("../old/rocket", &soldier::Rocket, 0.035, &[1600, 600, 240], Some(90), 0.5));
        });
    }
    if want("pieces") {
        use soldier::{Broken, Part, Soldier};
        std::thread::scope(|s| {
            for (name, pose) in [("rifleman", Soldier::rifleman as fn() -> Soldier), ("charger", Soldier::charging), ("grenadier", Soldier::throwing), ("bazooka", Soldier::bazooka), ("gunner", Soldier::gunner), ("sniper", Soldier::sniper), ("mortar", Soldier::mortar)] {
                for (piece, part) in [("legs", Part::Legs), ("chest", Part::Chest), ("head", Part::Head)] {
                    s.spawn(move || sculpt(&format!("../old/{name}_{piece}"), &Broken { whole: pose(), part }, 0.032, &[5000, 1500, 600], Some(260), 0.9));
                }
            }
        });
    }
    if want("base") || want("bricks") {
        use base::{Brick, Cut};
        std::thread::scope(|s| {
            for (name, long, wide, half, cut) in [
                ("brick", 2, 1, 0.54, Cut::Plain),
                ("brick_single", 1, 1, 0.54, Cut::Plain),
                ("brick_square", 2, 2, 0.54, Cut::Plain),
                ("brick_long", 4, 2, 0.54, Cut::Plain),
                ("brick_flat", 4, 2, 0.18, Cut::Plain),
                ("brick_roof", 2, 2, 0.54, Cut::Roof),
                ("brick_round", 2, 2, 0.54, Cut::Round),
            ] {
                s.spawn(move || {
                    let model = Brick { long, wide, half, cut };
                    let lods = brick::build(&model);
                    let (center, extent) = mesher::frame_of(&model);
                    save(&format!("meshes/{name}.mesh"), &order::write(center, extent, &lods));
                    println!("{name}: {:?}", lods.iter().map(|l| l.1.len() / 3).collect::<Vec<_>>());
                });
            }
        });
    }
    if want("base") {
        use base::*;
        std::thread::scope(|s| {
            let big = [14000, 5000, 1800];
            s.spawn(move || sculpt("../old/quarters", &Quarters, 0.085, &big, Some(700), 0.9));
            s.spawn(move || sculpt("../old/barracks", &Barracks, 0.07, &big, Some(700), 0.9));
            s.spawn(move || sculpt("../old/depot", &Depot(Caps::new(34, 2.7, 2.4, 1.0)), 0.07, &big, Some(700), 0.9));
            s.spawn(move || sculpt("../old/tower", &Tower(soldier::Soldier::rifleman()), 0.055, &big, Some(800), 0.9));
            s.spawn(move || sculpt("../old/garage", &Garage, 0.085, &big, Some(700), 0.9));
            s.spawn(move || sculpt("../old/annex", &Annex, 0.075, &[9000, 3500, 1300], Some(500), 0.9));
            s.spawn(|| sculpt("../old/tank", &Tank, 0.035, &[12000, 4500, 1600], Some(600), 0.9));
            s.spawn(|| sculpt("../old/turret", &Turret, 0.03, &[6000, 2200, 800], Some(300), 0.9));
            s.spawn(|| sculpt("../old/track", &Track, 0.035, &[3000, 1000, 400], Some(160), 0.9));
            s.spawn(|| sculpt("../old/truck", &Truck, 0.035, &[9000, 3500, 1300], Some(500), 0.9));
            s.spawn(|| sculpt("goo", &Goo { mixed: false }, 0.035, &[2400, 900, 350], Some(120), 0.5));
            s.spawn(|| sculpt("goo_mixed", &Goo { mixed: true }, 0.03, &[5000, 2000, 800], Some(200), 0.5));
            s.spawn(|| sculpt("../old/flag", &Flag, 0.045, &[3000, 1200, 500], Some(250), 0.5));
            s.spawn(|| sculpt("../old/hose", &Hose, 0.03, &[700, 300, 120], Some(60), 0.5));
            s.spawn(|| sculpt("../old/arm", &Strut, 0.022, &[1400, 600, 240], Some(100), 0.5));
            s.spawn(|| sculpt("../old/torch", &Torch, 0.022, &[1600, 700, 260], Some(110), 0.5));
            s.spawn(|| sculpt("../old/hatch", &Hatch, 0.025, &[900, 400, 160], Some(70), 0.5));
            s.spawn(|| sculpt("../old/nozzle", &Nozzle, 0.035, &[900, 400, 160], Some(80), 0.5));
            s.spawn(|| sculpt("vat", &Vat, 0.05, &[6000, 2000, 700], Some(160), 0.5));
            s.spawn(|| sculpt("pool", &Pool, 0.025, &[1200, 500, 200], Some(90), 0.5));
            s.spawn(|| sculpt("blob", &Blob, 0.09, &[500, 200, 90], Some(50), 0.5));
            s.spawn(|| sculpt("../old/shard", &Shard, 0.045, &[900, 400, 160], Some(80), 0.5));
        });
    }
    if want("props") {
        sculpt("pencil", &props::Pencil, 0.045, &[3000], None, 0.8);
        let block = props::Block { letters: ['A', 'B', 'C'], colors: [[196, 40, 32], [30, 94, 178], [40, 140, 62]] };
        sculpt("block", &block, 0.035, &[7000], None, 0.8);
        sculpt("mug", &props::Mug, 0.1, &[16000], None, 4.0);
        slab("book", vec3(11.0, 1.4, 8.0), 0.18, [255, 255, 255], 0.5);
    }
}
