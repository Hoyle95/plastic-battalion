pub mod server;
pub mod talk;
pub mod tally;
pub mod words;

pub use words::{decent, proper, tidy};

use std::hash::{BuildHasher, Hasher, RandomState};

pub const PORT: u16 = 24681;
pub const LONGEST_LOBBY: usize = 24;
pub const LONGEST_PASSWORD: usize = 24;
pub const LONGEST_VERSION: usize = 24;

pub fn release(version: &str) -> &str {
    version.split('+').next().unwrap_or("")
}

pub fn random() -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64));
    hasher.finish().max(1)
}
