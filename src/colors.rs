use kit::math::{Vec3, vec3};
use sim::ARMIES;

pub const COLORS: usize = 12;
pub const NAMES: [&str; COLORS] = ["green", "tan", "grey", "blue", "red", "orange", "yellow", "purple", "pink", "teal", "brown", "black"];
pub const TITLES: [&str; COLORS] = ["Green", "Tan", "Grey", "Blue", "Red", "Orange", "Yellow", "Purple", "Pink", "Teal", "Brown", "Black"];
const TINTS: [Vec3; COLORS] = [
    vec3(0.075, 0.17, 0.04),
    vec3(0.56, 0.36, 0.165),
    vec3(0.29, 0.31, 0.335),
    vec3(0.035, 0.105, 0.36),
    vec3(0.42, 0.03, 0.025),
    vec3(0.62, 0.19, 0.02),
    vec3(0.62, 0.45, 0.04),
    vec3(0.17, 0.045, 0.34),
    vec3(0.62, 0.16, 0.3),
    vec3(0.02, 0.24, 0.22),
    vec3(0.16, 0.07, 0.028),
    vec3(0.03, 0.032, 0.036),
];

pub type Colors = [u8; ARMIES];
pub const USUAL: Colors = [0, 1, 2, 3];

pub fn tints(colors: Colors) -> [Vec3; ARMIES] {
    colors.map(|c| TINTS[c as usize % COLORS])
}

pub fn blend(mix: [i32; ARMIES], tints: [Vec3; ARMIES]) -> Vec3 {
    let all = mix.iter().sum::<i32>().max(1) as f32;
    mix.iter().zip(tints).fold(Vec3::ZERO, |sum, (part, tint)| sum + tint * (*part as f32 / all))
}
