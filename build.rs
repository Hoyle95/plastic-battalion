use std::path::{Path, PathBuf};

const FILES: [&str; 11] = ["src/battle.rs", "src/link.rs", "src/net.rs", "src/scene.rs", "src/stream.rs", "src/table.rs", "src/wire.rs", "crates/meet/src/lib.rs", "crates/meet/src/talk.rs", "crates/meet/src/words.rs", "crates/meet/blocked-names.txt"];

fn gather(folder: &Path, all: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
        if entry.is_dir() { gather(&entry, all) } else { all.push(entry) }
    }
}

fn main() {
    let mut all: Vec<PathBuf> = FILES.iter().map(PathBuf::from).collect();
    gather(Path::new("crates/sim/src"), &mut all);
    let mut named: Vec<(String, PathBuf)> = all.into_iter().map(|p| (p.to_string_lossy().replace('\\', "/"), p)).collect();
    named.sort();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for (name, path) in &named {
        println!("cargo:rerun-if-changed={name}");
        let data = std::fs::read(path).unwrap();
        for byte in name.bytes().chain([0]).chain(data.into_iter().filter(|b| *b != b'\r')).chain([0]) {
            hash = (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
    println!("cargo:rerun-if-changed=crates/sim/src");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-env=RULES={:06x}", (hash ^ hash >> 24 ^ hash >> 48) & 0xff_ffff);
}
