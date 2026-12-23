mod base;
mod font;
mod mesher;
mod props;
mod room;
mod sdf;
mod soldier;

use kit::math::{Vec3, vec3};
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
    save(&format!("meshes/{name}.mesh"), &kit::mesh::write(center, extent, &lods));
    println!("{name}: {} triangles to {sizes:?} in {:.1?}", raw.triangles.len(), start.elapsed());
}

fn save(path: &str, data: &[u8]) {
    std::fs::write(Path::new("assets").join(path), data).unwrap();
}

fn slab(name: &str, half: Vec3, bevel: f32, color: [u8; 3], rough: f32) {
    let mesh = mesher::bevel_box(half, bevel, color, rough);
    save(&format!("meshes/{name}.mesh"), &kit::mesh::write(Vec3::ZERO, half.max_element(), &[mesh]));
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
        ("wood", "compute", "main"),
        ("ao", "compute", "main"),
        ("ao_blur", "compute", "main"),
        ("lens_prepare", "compute", "main"),
        ("lens_blur", "compute", "main"),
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
                    .expect("slangc not found: install Slang or set SLANGC");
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

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let want = |n: &str| wanted.is_empty() || wanted.iter().any(|w| w == n);
    if want("shaders") {
        shaders();
    }
    if want("font") {
        save("ui/font.bin", &font::bake());
        println!("font");
    }
    if want("room") {
        save("room.bin", &room::bake());
        println!("room");
    }
    if want("soldier") {
        let targets = [24000, 6000, 1800];
        std::thread::scope(|s| {
            s.spawn(|| sculpt("rifleman", &soldier::Soldier::rifleman(), 0.025, &targets, Some(700), 0.9));
            s.spawn(|| sculpt("charger", &soldier::Soldier::charging(), 0.025, &targets, Some(700), 0.9));
        });
    }
    if want("pieces") {
        use soldier::{Broken, Part, Soldier};
        std::thread::scope(|s| {
            for (name, pose) in [("rifleman", Soldier::rifleman as fn() -> Soldier), ("charger", Soldier::charging)] {
                for (piece, part) in [("legs", Part::Legs), ("chest", Part::Chest), ("head", Part::Head)] {
                    s.spawn(move || sculpt(&format!("{name}_{piece}"), &Broken { whole: pose(), part }, 0.032, &[5000, 1500, 600], Some(260), 0.9));
                }
            }
        });
    }
    if want("base") {
        use base::*;
        std::thread::scope(|s| {
            let big = [14000, 5000, 1800];
            s.spawn(move || sculpt("quarters", &Quarters, 0.085, &big, Some(700), 0.9));
            s.spawn(move || sculpt("barracks", &Barracks, 0.07, &big, Some(700), 0.9));
            s.spawn(move || sculpt("depot", &Depot(Caps::new(34, 2.7, 2.4, 1.0)), 0.07, &big, Some(700), 0.9));
            s.spawn(move || sculpt("tower", &Tower(soldier::Soldier::rifleman()), 0.055, &big, Some(800), 0.9));
            s.spawn(|| sculpt("heap", &Heap(Caps::new(75, 4.7, 4.4, 1.45)), 0.11, &[9000, 4000, 1800], Some(700), 0.9));
            for (name, load) in [("truck", None), ("truck_full", Some(Caps::new(16, 1.1, 1.3, 0.62)))] {
                s.spawn(move || sculpt(name, &Truck(load), 0.035, &[9000, 3500, 1300], Some(500), 0.9));
            }
            s.spawn(|| sculpt("flag", &Flag, 0.045, &[3000, 1200, 500], Some(250), 0.5));
            s.spawn(|| sculpt("shard", &Shard, 0.045, &[900, 400, 160], Some(80), 0.5));
        });
    }
    if want("props") {
        sculpt("pencil", &props::Pencil, 0.045, &[3000], None, 0.8);
        let block = props::Block { letters: ['B', 'P', 'A'], colors: [[196, 40, 32], [30, 94, 178], [40, 140, 62]] };
        sculpt("block", &block, 0.035, &[7000], None, 0.8);
        sculpt("mug", &props::Mug, 0.1, &[16000], None, 4.0);
        slab("table", vec3(150.0, 2.0, 90.0), 0.35, [255, 255, 255], 0.4);
        slab("book", vec3(11.0, 1.4, 8.0), 0.18, [255, 255, 255], 0.5);
    }
}
