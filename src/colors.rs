use kit::math::{Vec3, vec3};
use sim::ARMIES;

pub const NAMES: [&str; ARMIES] = ["green", "tan", "grey", "blue"];
pub const TITLES: [&str; ARMIES] = ["Green", "Tan", "Grey", "Blue"];
const TINTS: [Vec3; ARMIES] = [vec3(0.075, 0.17, 0.04), vec3(0.56, 0.36, 0.165), vec3(0.29, 0.31, 0.335), vec3(0.035, 0.105, 0.36)];

pub type Colors = [u8; ARMIES];
pub const USUAL: Colors = [0, 1, 2, 3];

pub fn tints(colors: Colors) -> [Vec3; ARMIES] {
    colors.map(|c| TINTS[c as usize % ARMIES])
}

pub fn blend(mix: [i32; ARMIES], tints: [Vec3; ARMIES]) -> Vec3 {
    let all = mix.iter().sum::<i32>().max(1) as f32;
    mix.iter().zip(tints).fold(Vec3::ZERO, |sum, (part, tint)| sum + tint * (*part as f32 / all))
}
