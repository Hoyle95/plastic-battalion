use std::path::{Path, PathBuf};

const FILES: [&str; 12] = ["src/battle.rs", "src/link.rs", "src/net.rs", "src/scene.rs", "src/stream.rs", "src/table.rs", "src/wire.rs", "crates/meet/src/lib.rs", "crates/meet/src/seal.rs", "crates/meet/src/talk.rs", "crates/meet/src/words.rs", "crates/meet/blocked-names.txt"];

fn gather(folder: &Path, all: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
        if entry.is_dir() { gather(&entry, all) } else { all.push(entry) }
    }
}

fn resource(kind: u16, name: u16, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for v in [0xffffu16, kind, 0xffff, name, 0, 0, 0x1030, 0x0409, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
    out
}

fn icon() {
    println!("cargo:rerun-if-changed=installer/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let ico = std::fs::read("installer/icon.ico").unwrap();
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut out = resource(0, 0, &[]);
    let mut group = ico[..6].to_vec();
    for i in 0..count {
        let entry = &ico[6 + i as usize * 16..][..16];
        let [size, at] = [8, 12].map(|o| u32::from_le_bytes(entry[o..o + 4].try_into().unwrap()) as usize);
        out.extend(resource(3, i + 1, &ico[at..at + size]));
        group.extend(&entry[..12]);
        group.extend((i + 1).to_le_bytes());
    }
    out.extend(resource(14, 1, &group));
    let path = Path::new(&std::env::var("OUT_DIR").unwrap()).join("icon.res");
    std::fs::write(&path, out).unwrap();
    println!("cargo:rustc-link-arg-bins={}", path.display());
}

fn main() {
    icon();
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
