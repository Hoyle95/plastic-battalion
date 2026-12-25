use crate::window::Input;
use kit::math::{Vec3, vec3};
use sim::{HALF_X, HALF_Z};

#[derive(Clone, Copy)]
pub struct Pose {
    pub focus: Vec3,
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
}

pub const START: Pose = Pose { focus: vec3(-4.0, 1.0, 4.0), distance: 62.0, yaw: 0.0, pitch: 0.52 };
pub const FOV: f32 = 0.56;
const WIDE: f32 = HALF_X as f32;
const DEEP: f32 = HALF_Z as f32;

pub struct Camera {
    goal: Pose,
    pub home: Pose,
    pub now: Pose,
    nearest: f32,
}

impl Camera {
    pub fn new(pose: Pose) -> Camera {
        Camera { goal: pose, home: START, now: pose, nearest: pose.distance.clamp(1.5, 7.0) }
    }

    pub fn jump(&mut self, pose: Pose) {
        self.goal = pose;
        self.now = pose;
    }

    pub fn look(&mut self, at: [f32; 2]) {
        self.goal.focus = vec3(at[0], 1.0, at[1]);
    }

    pub fn ground(&self, at: [f32; 2], aspect: f32) -> Option<[f32; 2]> {
        self.level(at, aspect, 0.0)
    }

    pub fn level(&self, at: [f32; 2], aspect: f32, height: f32) -> Option<[f32; 2]> {
        let (eye, forward) = (self.eye(), self.forward());
        let right = forward.cross(Vec3::UP).normalize();
        let up = right.cross(forward);
        let tan = (FOV * 0.5).tan();
        let ray = forward + right * ((at[0] * 2.0 - 1.0) * tan * aspect) - up * ((at[1] * 2.0 - 1.0) * tan);
        if ray.y > -1e-3 || eye.y <= height {
            return None;
        }
        let hit = eye + ray * ((eye.y - height) / -ray.y);
        (hit.x.abs() < WIDE + 20.0 && hit.z.abs() < DEEP + 20.0).then_some([hit.x.clamp(2.0 - WIDE, WIDE - 2.0), hit.z.clamp(2.0 - DEEP, DEEP - 2.0)])
    }

    pub fn project(&self, p: Vec3, aspect: f32) -> Option<[f32; 3]> {
        let (eye, forward) = (self.eye(), self.forward());
        let right = forward.cross(Vec3::UP).normalize();
        let up = right.cross(forward);
        let to = p - eye;
        let depth = to.dot(forward);
        if depth < 0.5 {
            return None;
        }
        let half = depth * (FOV * 0.5).tan();
        Some([to.dot(right) / (half * aspect) * 0.5 + 0.5, 0.5 - to.dot(up) / half * 0.5, half * 2.0])
    }

    pub fn update(&mut self, input: &Input, dt: f32) {
        let g = &mut self.goal;
        if input.reset {
            *g = self.home;
        }
        let zoom = (-input.wheel * 0.14).exp();
        let old = g.distance;
        g.distance = (g.distance * zoom).clamp(self.nearest, 270.0);
        if g.distance != old && input.wheel != 0.0 {
            let far = ((g.distance / old).ln() * 0.16).clamp(-0.2, 0.2);
            g.pitch += far;
        }
        g.yaw -= input.drag[0] * 0.005 + input.turn * dt * 1.6;
        g.pitch = (g.pitch + input.drag[1] * 0.004 + input.tilt * dt).clamp(0.06, 1.45);
        let speed = g.distance * dt * if input.fast { 1.8 } else { 0.8 };
        let (s, c) = g.yaw.sin_cos();
        g.focus += vec3(c, 0.0, -s) * (input.pan[0] * speed) + vec3(-s, 0.0, -c) * (input.pan[1] * speed);
        g.focus.x = g.focus.x.clamp(-WIDE, WIDE);
        g.focus.z = g.focus.z.clamp(-DEEP, DEEP);
        let t = 1.0 - (-dt * 11.0).exp();
        self.now.focus = self.now.focus.lerp(g.focus, t);
        self.now.distance += (g.distance - self.now.distance) * t;
        self.now.yaw += (g.yaw - self.now.yaw) * t;
        self.now.pitch += (g.pitch - self.now.pitch) * t;
    }

    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.now.yaw.sin_cos();
        let (sp, cp) = self.now.pitch.sin_cos();
        vec3(-sy * cp, -sp, -cy * cp)
    }

    pub fn eye(&self) -> Vec3 {
        let mut eye = self.now.focus - self.forward() * self.now.distance;
        eye.y = eye.y.max(0.6);
        eye
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_behind_the_camera_is_picked() {
        for pitch in [0.1, 0.3, 0.8] {
            let camera = Camera::new(Pose { focus: vec3(0.0, 1.0, 0.0), distance: 8.0, yaw: 0.4, pitch });
            for height in [0.0, 2.0, 4.0, 8.0, 12.0] {
                for at in [[0.5, 0.5], [0.5, 0.9], [0.1, 0.7]] {
                    let Some([x, z]) = camera.level(at, 1.7, height) else { continue };
                    assert!(camera.project(vec3(x, height, z), 1.7).is_some(), "{pitch} {height} {at:?}");
                }
            }
        }
    }
}
