mod old;
pub mod seal;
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

pub fn newer(version: &str, own: &str) -> bool {
    let number = |v: &str| -> Option<Vec<u32>> { v.split(['-', '+']).next()?.split('.').map(|n| n.parse().ok()).collect() };
    matches!((number(version), number(own)), (Some(a), Some(b)) if a > b)
}

pub fn random() -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64));
    hasher.finish().max(1)
}

#[cfg(test)]
mod tests {
    use super::newer;

    #[test]
    fn versions_are_compared_by_number() {
        assert!(newer("0.10.0-pre-alpha", "0.9.3-pre-alpha") && newer("1.0.0", "0.8.0-pre-alpha+4c2b32"));
        assert!(!newer("0.8.0", "0.8.0-pre-alpha") && !newer("0.7.9", "0.8.0") && !newer("", "0.8.0") && !newer("junk", "0.8.0"));
    }
}
