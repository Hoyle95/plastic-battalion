use crate::battle::Battle;
use crate::camera::Camera;
use crate::mods::{remember, setting};
use crate::scene::{COPTER, WINDUP};
use kit::math::Vec3;
use kit::tape::Reel;
use sdl3_sys::everything::*;
use sim::Flow;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

const RATE: i32 = 48000;
const USUAL: i32 = 80;
const VOICES: usize = 44;
const LOOPS: usize = 5;
const BLOCK: usize = 512;
const NEAR: f32 = 62.0;
const MARCH: &[u8] = include_bytes!("../assets/sounds/march.tape");
const BATTLES: &[&[u8]] = &[
    include_bytes!("../assets/sounds/battle.tape"),
    include_bytes!("../assets/sounds/battle_2.tape"),
    include_bytes!("../assets/sounds/battle_3.tape"),
    include_bytes!("../assets/sounds/battle_4.tape"),
    include_bytes!("../assets/sounds/battle_5.tape"),
];
const REST: [f32; 2] = [10.0, 22.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Noise {
    Shot,
    Chip,
    Clatter,
    Break,
    Boom,
    Splat,
    Throw,
    Rocket,
    Crash,
    Click,
    Done,
    Ready,
    Won,
    Lost,
    Crack,
    Cannon,
    Thump,
    CarGun,
    Flak,
    Radio,
    Plane,
    Heal,
    Weld,
    Clank,
    Servo,
}

const KINDS: usize = 25;
const SETS: [(usize, usize, usize, f32); KINDS] = [
    (0, 3, 8, 0.15), (3, 2, 3, 0.07), (5, 4, 6, 0.11), (9, 3, 5, 0.24), (12, 3, 5, 0.62), (15, 3, 3, 0.16), (18, 1, 3, 0.26),
    (19, 1, 3, 0.34), (20, 1, 2, 0.9), (21, 1, 2, 0.5), (22, 1, 1, 0.5), (23, 1, 2, 0.4), (24, 1, 1, 0.6), (25, 1, 1, 0.6),
    (26, 1, 3, 0.4), (27, 1, 4, 0.55), (28, 1, 3, 0.4), (29, 1, 4, 0.2), (30, 1, 3, 0.45), (31, 1, 1, 0.45), (32, 1, 2, 0.6), (33, 1, 2, 0.35),
    (34, 3, 3, 0.3), (37, 2, 3, 0.3), (39, 1, 2, 0.25),
];

const CLIPS: [&[u8]; 45] = [
    include_bytes!("../assets/sounds/shot_1.wav"),
    include_bytes!("../assets/sounds/shot_2.wav"),
    include_bytes!("../assets/sounds/shot_3.wav"),
    include_bytes!("../assets/sounds/chip_1.wav"),
    include_bytes!("../assets/sounds/chip_2.wav"),
    include_bytes!("../assets/sounds/clatter_1.wav"),
    include_bytes!("../assets/sounds/clatter_2.wav"),
    include_bytes!("../assets/sounds/clatter_3.wav"),
    include_bytes!("../assets/sounds/clatter_4.wav"),
    include_bytes!("../assets/sounds/break_1.wav"),
    include_bytes!("../assets/sounds/break_2.wav"),
    include_bytes!("../assets/sounds/break_3.wav"),
    include_bytes!("../assets/sounds/boom_1.wav"),
    include_bytes!("../assets/sounds/boom_2.wav"),
    include_bytes!("../assets/sounds/boom_3.wav"),
    include_bytes!("../assets/sounds/splat_1.wav"),
    include_bytes!("../assets/sounds/splat_2.wav"),
    include_bytes!("../assets/sounds/splat_3.wav"),
    include_bytes!("../assets/sounds/throw.wav"),
    include_bytes!("../assets/sounds/rocket.wav"),
    include_bytes!("../assets/sounds/crash.wav"),
    include_bytes!("../assets/sounds/click.wav"),
    include_bytes!("../assets/sounds/done.wav"),
    include_bytes!("../assets/sounds/ready.wav"),
    include_bytes!("../assets/sounds/won.wav"),
    include_bytes!("../assets/sounds/lost.wav"),
    include_bytes!("../assets/sounds/crack.wav"),
    include_bytes!("../assets/sounds/cannon.wav"),
    include_bytes!("../assets/sounds/thump.wav"),
    include_bytes!("../assets/sounds/car_gun.wav"),
    include_bytes!("../assets/sounds/flak.wav"),
    include_bytes!("../assets/sounds/radio.wav"),
    include_bytes!("../assets/sounds/plane.wav"),
    include_bytes!("../assets/sounds/heal.wav"),
    include_bytes!("../assets/sounds/weld_a.wav"),
    include_bytes!("../assets/sounds/weld_b.wav"),
    include_bytes!("../assets/sounds/weld_c.wav"),
    include_bytes!("../assets/sounds/clank_a.wav"),
    include_bytes!("../assets/sounds/clank_b.wav"),
    include_bytes!("../assets/sounds/servo.wav"),
    include_bytes!("../assets/sounds/suck.wav"),
    include_bytes!("../assets/sounds/squirt.wav"),
    include_bytes!("../assets/sounds/burn.wav"),
    include_bytes!("../assets/sounds/copter.wav"),
    include_bytes!("../assets/sounds/windup.wav"),
];

struct Voice {
    kind: usize,
    clip: usize,
    at: f32,
    rate: f32,
    sides: [f32; 2],
    dull: f32,
    low: f32,
}

#[derive(Clone, Copy, Default)]
struct Turning {
    at: usize,
    now: [f32; 2],
    goal: [f32; 2],
}

struct Tune {
    tapes: &'static [&'static [u8]],
    tape: &'static [u8],
    rest: Option<[f32; 2]>,
    wait: usize,
    random: u32,
    at: usize,
    reels: [Reel; 2],
    now: f32,
    goal: f32,
}

struct Mixer {
    clips: Vec<Vec<f32>>,
    voices: Vec<Voice>,
    loops: [Turning; LOOPS],
    tunes: [Tune; 2],
    scene: [f32; 2],
    volume: f32,
    level: f32,
    press: f32,
}

fn clip(data: &[u8]) -> Vec<f32> {
    data[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()
}

impl Tune {
    fn new(tapes: &'static [&'static [u8]], rest: Option<[f32; 2]>, random: u32) -> Tune {
        let mut tune = Tune { tapes, tape: tapes[0], rest, wait: 0, random: random | 1, at: 0, reels: Default::default(), now: 0.0, goal: 0.0 };
        tune.next();
        tune
    }

    fn chance(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / u32::MAX as f32
    }

    fn next(&mut self) {
        let pick = self.chance();
        let others: Vec<&'static [u8]> = self.tapes.iter().copied().filter(|t| self.tapes.len() == 1 || !std::ptr::eq(*t, self.tape)).collect();
        self.tape = others[(pick * others.len() as f32) as usize % others.len()];
        (self.at, self.reels) = (0, Default::default());
    }

    fn fill(&mut self, out: &mut [f32]) {
        if self.goal == 0.0 && self.now < 0.001 {
            if self.at > 0 || self.wait > 0 {
                (self.now, self.wait) = (0.0, 0);
                self.next();
            }
            return;
        }
        for frame in out.chunks_exact_mut(2) {
            self.now += (self.goal - self.now) * 0.00005;
            if self.wait > 0 {
                self.wait -= 1;
                continue;
            }
            for (side, x) in frame.iter_mut().enumerate() {
                *x += self.reels[side].read(self.tape[self.at] >> (side * 4) & 15) * self.now;
            }
            self.at += 1;
            if self.at == self.tape.len() {
                self.next();
                if let Some([least, most]) = self.rest {
                    self.wait = ((least + (most - least) * self.chance()) * RATE as f32) as usize;
                }
            }
        }
    }
}

impl Mixer {
    fn new() -> Mixer {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.subsec_nanos());
        Mixer { clips: CLIPS.iter().map(|c| clip(c)).collect(), voices: Vec::with_capacity(VOICES), loops: Default::default(), tunes: [Tune::new(&[MARCH], None, 1), Tune::new(BATTLES, Some(REST), seed)], scene: [1.0; 2], volume: 0.0, level: 0.0, press: 0.0 }
    }

    fn add(&mut self, voice: Voice) {
        let loud = |v: &Voice| v.sides[0] + v.sides[1];
        let quiet = |a: &(usize, f32), b: &(usize, f32)| a.1.total_cmp(&b.1);
        let same = self.voices.iter().filter(|v| v.kind == voice.kind).count();
        let full = same >= SETS[voice.kind].2;
        if full || self.voices.len() >= VOICES {
            let rivals = self.voices.iter().enumerate().filter(|(_, v)| !full || v.kind == voice.kind);
            let left = |v: &Voice| loud(v) * (1.0 - v.at.max(0.0) / self.clips[v.clip].len() as f32);
            let Some((n, least)) = rivals.map(|(n, v)| (n, left(v))).min_by(quiet) else { return };
            if least >= loud(&voice) {
                return;
            }
            self.voices.swap_remove(n);
        }
        self.voices.push(voice);
    }

    fn fill(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        let [start, goal] = self.scene;
        let fade = |part: &mut f32| *part += (goal - *part) * 0.002;
        for v in &mut self.voices {
            let data = &self.clips[v.clip];
            let mut part = start;
            for frame in out.chunks_exact_mut(2) {
                fade(&mut part);
                let part = if v.kind == Noise::Click as usize { 1.0 } else { part };
                if v.at >= 0.0 {
                    let i = v.at as usize;
                    if i + 1 >= data.len() {
                        break;
                    }
                    let x = data[i] + (data[i + 1] - data[i]) * (v.at - i as f32);
                    v.low += (x - v.low) * v.dull;
                    frame[0] += v.low * v.sides[0] * part;
                    frame[1] += v.low * v.sides[1] * part;
                }
                v.at += v.rate;
            }
        }
        let clips = &self.clips;
        self.voices.retain(|v| v.at < clips[v.clip].len() as f32 - 1.0);
        for (n, l) in self.loops.iter_mut().enumerate() {
            let data = &self.clips[CLIPS.len() - LOOPS + n];
            let mut part = start;
            for frame in out.chunks_exact_mut(2) {
                fade(&mut part);
                for side in 0..2 {
                    l.now[side] += (l.goal[side] - l.now[side]) * 0.0003;
                    frame[side] += data[l.at] * l.now[side] * part;
                }
                l.at = (l.at + 1) % data.len();
            }
        }
        out.chunks_exact(2).for_each(|_| fade(&mut self.scene[0]));
        self.tunes.iter_mut().for_each(|t| t.fill(out));
        for frame in out.chunks_exact_mut(2) {
            self.level += (self.volume - self.level) * 0.0006;
            let peak = frame[0].abs().max(frame[1].abs());
            self.press = peak.max(self.press * 0.99993);
            let hold = if self.press > 0.75 { 0.75 / self.press } else { 1.0 };
            for x in frame {
                *x = (*x * hold * self.level).clamp(-1.0, 1.0);
            }
        }
    }
}

type Shared = Arc<Mutex<Mixer>>;

fn hold(mixer: &Mutex<Mixer>) -> MutexGuard<'_, Mixer> {
    mixer.lock().unwrap_or_else(|e| e.into_inner())
}

unsafe extern "C" fn feed(mixer: *mut std::ffi::c_void, stream: *mut SDL_AudioStream, more: std::ffi::c_int, _: std::ffi::c_int) {
    let mixer = unsafe { &*(mixer as *const Mutex<Mixer>) };
    let mut left = more.max(0) as usize / 8;
    let mut block = [0.0f32; BLOCK * 2];
    while left > 0 {
        let count = left.min(BLOCK);
        hold(mixer).fill(&mut block[..count * 2]);
        unsafe { SDL_PutAudioStreamData(stream, block.as_ptr().cast(), (count * 8) as i32) };
        left -= count;
    }
}

pub struct Sound {
    mixer: Option<Shared>,
    stream: *mut SDL_AudioStream,
    tape: Option<(PathBuf, Vec<f32>)>,
    place: Option<PathBuf>,
    pub volume: i32,
    pub mute: bool,
    pub music: bool,
    pub backdrop: bool,
    pub effects: bool,
    random: u32,
    seen: (u64, usize, i32, bool),
    built: Vec<u8>,
}

impl Sound {
    pub fn new(on: bool, tape: Option<String>, place: Option<PathBuf>) -> Sound {
        let saved = place.as_ref().and_then(|p| crate::mods::small(&p.join("settings.txt")).ok().flatten()).unwrap_or_default();
        let volume = setting(&saved, "volume").and_then(|v| v.parse().ok()).unwrap_or(USUAL).clamp(0, 100);
        let mute = setting(&saved, "sound") == Some("off");
        let [music, backdrop, effects] = ["music", "background", "effects"].map(|n| setting(&saved, n) != Some("off"));
        let mut sound = Sound { mixer: None, stream: std::ptr::null_mut(), tape: tape.map(|t| (t.into(), Vec::new())), place, volume, mute, music, backdrop, effects, random: 0x1234_5677, seen: (0, 0, 0, false), built: Vec::new() };
        if !on && sound.tape.is_none() {
            return sound;
        }
        let mixer = Arc::new(Mutex::new(Mixer::new()));
        if on {
            unsafe {
                let spec = SDL_AudioSpec { format: SDL_AUDIO_F32, channels: 2, freq: RATE };
                if SDL_InitSubSystem(SDL_INIT_AUDIO) {
                    sound.stream = SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, Some(feed), Arc::as_ptr(&mixer) as *mut _);
                }
                if sound.stream.is_null() {
                    crate::log::note(&format!("No sound device could be opened: {}", std::ffi::CStr::from_ptr(SDL_GetError()).to_string_lossy()));
                    return sound;
                }
                SDL_ResumeAudioStreamDevice(sound.stream);
                let driver = SDL_GetCurrentAudioDriver();
                if !driver.is_null() {
                    crate::log::note(&format!("Sound through {}", std::ffi::CStr::from_ptr(driver).to_string_lossy()));
                }
            }
            sound.tell();
        }
        sound.mixer = Some(mixer);
        sound.tune();
        sound
    }

    fn tune(&self) {
        if let Some(mixer) = &self.mixer {
            hold(mixer).volume = if self.mute { 0.0 } else { (self.volume as f32 / 100.0).powi(2) * 1.25 };
        }
    }

    fn tell(&self) {
        let says = |on| if on { "on" } else { "off" };
        crate::log::note(&format!("Volume {}%, muted {}, music {}, battle behind the menu {}, effects {}", self.volume, says(self.mute), says(self.music), says(self.backdrop), says(self.effects)));
    }

    fn keep(&self) {
        self.tune();
        self.tell();
        if let Some(place) = &self.place {
            let path = place.join("settings.txt");
            let _ = remember(&path, "volume", &self.volume.to_string());
            let _ = remember(&path, "sound", if self.mute { "off" } else { "on" });
            for (name, on) in [("music", self.music), ("background", self.backdrop), ("effects", self.effects)] {
                let _ = remember(&path, name, if on { "on" } else { "off" });
            }
        }
    }

    pub fn off(&self) -> bool {
        self.mute || self.volume == 0
    }

    pub fn silence(&mut self) {
        self.mute = !self.off();
        if !self.mute && self.volume == 0 {
            self.volume = USUAL;
        }
        self.keep();
    }

    pub fn quieten(&mut self) {
        self.music = !self.music;
        self.keep();
    }

    pub fn quieten_backdrop(&mut self) {
        self.backdrop = !self.backdrop;
        self.keep();
    }

    pub fn quieten_effects(&mut self) {
        self.effects = !self.effects;
        self.keep();
    }

    pub fn stage(&self, playing: bool) {
        if let Some(mixer) = &self.mixer {
            hold(mixer).scene[1] = if playing && self.effects || !playing && self.backdrop { 1.0 } else { 0.0 };
        }
    }

    pub fn accompany(&self, menu: bool, battle: bool) {
        if let Some(mixer) = &self.mixer {
            let mut mixer = hold(mixer);
            mixer.tunes[0].goal = if menu && self.music { 0.32 } else { 0.0 };
            mixer.tunes[1].goal = if battle && !menu && self.music { 0.2 } else { 0.0 };
        }
    }

    pub fn change(&mut self, steps: i32) {
        self.volume = (self.volume + steps * 10).clamp(0, 100);
        self.mute = false;
        self.keep();
    }

    pub fn says(&self) -> String {
        if self.off() { "Sound: off".into() } else { format!("Sound: {}%", self.volume) }
    }

    fn chance(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / u32::MAX as f32
    }

    fn voice(&mut self, noise: Noise, sides: [f32; 2], dull: f32, wild: f32) -> Voice {
        let (first, count, _, loud) = SETS[noise as usize];
        let clip = first + (self.chance() * count as f32) as usize % count;
        let late = if wild > 0.0 && noise != Noise::Clatter { self.chance() * 0.05 * RATE as f32 } else { 0.0 };
        Voice { kind: noise as usize, clip, at: -late, rate: 1.0 + (self.chance() - 0.5) * wild, sides: sides.map(|s| s * loud), dull, low: 0.0 }
    }

    pub fn play(&mut self, noise: Noise) {
        let voice = self.voice(noise, [0.8; 2], 1.0, 0.0);
        if let Some(mixer) = &self.mixer {
            hold(mixer).add(voice);
        }
    }

    pub fn hear(&mut self, noises: &mut Vec<(Noise, Vec3, f32)>, battle: &Battle, camera: &Camera, near: f32, moving: bool) {
        let Some(mixer) = self.mixer.clone() else { return noises.clear() };
        let mut most = [[0.0f32; 4]; KINDS];
        let mut voices: Vec<Voice> = Vec::new();
        for (noise, at, gain) in noises.drain(..) {
            let (sides, far) = place(camera, at);
            let sides = sides.map(|s| s * gain * near);
            let loud = sides[0] + sides[1];
            let row = &mut most[noise as usize];
            if loud < 0.015 || loud <= row[3] {
                continue;
            }
            row[3] = loud;
            row.sort_by(|a, b| b.total_cmp(a));
            let cut = 17000.0 / (1.0 + (far / 70.0).powi(2));
            let dull = 1.0 - (-std::f32::consts::TAU * cut / RATE as f32).exp();
            voices.push(self.voice(noise, sides, dull, 0.22));
        }
        let mut goal = [[0.0f32; 2]; LOOPS];
        for h in battle.board.hoses.iter().filter(|_| moving) {
            let (n, gain) = match h.flow {
                Some(Flow::Pile(_)) => (0, 0.2),
                Some(Flow::Fill(_)) => (0, 0.15),
                Some(Flow::Build(_) | Flow::Empty(_)) => (1, 0.21),
                Some(Flow::Burn(_)) => (2, 0.2),
                None => continue,
            };
            let [x, z] = battle.place(h.unit as usize);
            let (sides, _) = place(camera, kit::math::vec3(x, 2.0, z));
            for side in 0..2 {
                goal[n][side] = goal[n][side].hypot(sides[side] * gain * near);
                if matches!(h.flow, Some(Flow::Pile(n)) if !battle.board.piles[n as usize].scrap) {
                    goal[2][side] = goal[2][side].hypot(sides[side] * 0.14 * near);
                }
            }
        }
        for (i, u) in battle.units.iter().enumerate().filter(|_| moving) {
            let (n, gain) = match u.figure {
                sim::FALLEN => continue,
                f if f & 15 == COPTER => (3, 0.4),
                f if f & 15 == WINDUP && (u.to[0] - u.from[0]).hypot(u.to[1] - u.from[1]) > 0.02 => (4, 0.35),
                _ => continue,
            };
            let [x, z] = battle.place(i);
            let (sides, _) = place(camera, kit::math::vec3(x, battle.lift(i), z));
            for side in 0..2 {
                goal[n][side] = goal[n][side].hypot(sides[side] * gain * near);
            }
        }
        let mut mixer = hold(&mixer);
        for (l, goal) in mixer.loops.iter_mut().zip(goal) {
            l.goal = goal;
        }
        for v in voices {
            mixer.add(v);
        }
    }

    pub fn watch(&mut self, battle: &Battle, started: u64, playing: bool) {
        let board = &battle.board;
        let side = battle.side as usize;
        let built = |s: &sim::Site| if s.alive() && s.built >= s.make.plan().ticks { s.level } else { 0 };
        let (won, count) = (battle.won(), if battle.based { board.count[side] as i32 } else { 0 });
        if self.seen.0 != started || !playing {
            self.seen = (started, board.sites.len(), count, won.is_some());
            self.built = board.sites.iter().map(built).collect();
            return;
        }
        self.built.resize(board.sites.len(), 0);
        let (mut done, ready) = (false, count > self.seen.2 && !battle.watching);
        for (old, s) in self.built.iter_mut().zip(&board.sites) {
            done |= built(s) > *old && s.army == battle.side && !battle.watching;
            *old = built(s);
        }
        if done {
            self.play(Noise::Done);
        }
        if ready {
            self.play(Noise::Ready);
        }
        if let Some(won) = won.filter(|_| !self.seen.3 && !battle.beaten) {
            self.play(if won { Noise::Won } else { Noise::Lost });
        }
        self.seen = (started, board.sites.len(), count, won.is_some());
    }

    pub fn record(&mut self, dt: f32) {
        if let (Some((_, tape)), Some(mixer)) = (&mut self.tape, &self.mixer) {
            let start = tape.len();
            tape.resize(start + (dt * RATE as f32) as usize * 2, 0.0);
            hold(mixer).fill(&mut tape[start..]);
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        if !self.stream.is_null() {
            unsafe { SDL_DestroyAudioStream(self.stream) };
        }
        if let Some((path, tape)) = &self.tape {
            let bytes: Vec<u8> = tape.iter().flat_map(|x| x.to_le_bytes()).collect();
            let _ = std::fs::write(path, bytes);
        }
    }
}

fn place(camera: &Camera, at: Vec3) -> ([f32; 2], f32) {
    let to = at - camera.eye();
    let far = to.length();
    let right = camera.forward().cross(Vec3::UP).normalize();
    let pan = (to.dot(right) / far.max(1.0) * 1.7).clamp(-0.85, 0.85);
    let turn = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
    let gain = 1.0 / (1.0 + (far / NEAR).powi(2));
    ([turn.cos() * gain, turn.sin() * gain], far)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudest(mixer: &mut Mixer, blocks: usize) -> f32 {
        let mut out = [0.0; BLOCK * 2];
        (0..blocks).fold(0.0, |most, _| {
            mixer.fill(&mut out);
            out.iter().fold(most, |m, x| m.max(x.abs()))
        })
    }

    fn voice(noise: Noise, loud: f32) -> Voice {
        Voice { kind: noise as usize, clip: SETS[noise as usize].0, at: 0.0, rate: 1.0, sides: [loud; 2], dull: 1.0, low: 0.0 }
    }

    #[test]
    fn every_sound_has_its_own_files() {
        let mut next = 0;
        for (first, count, most, _) in SETS {
            assert_eq!(first, next);
            assert!(most > 0);
            next += count;
        }
        assert_eq!(next + LOOPS, CLIPS.len());
        for (n, c) in CLIPS.iter().enumerate() {
            assert_eq!(&c[..4], b"RIFF");
            assert_eq!(&c[36..40], b"data");
            let data = clip(c);
            assert!(data.iter().any(|x| x.abs() > 0.25), "{n} is silent");
            let end = data.last().unwrap().abs();
            assert!(n >= CLIPS.len() - LOOPS || end < 0.01, "{n} ends with a click");
        }
    }

    #[test]
    fn a_hundred_blasts_never_clip_and_then_go_quiet() {
        let mut mixer = Mixer::new();
        (mixer.volume, mixer.level) = (1.25, 1.25);
        for i in 0..100 {
            mixer.add(voice([Noise::Boom, Noise::Crash, Noise::Shot, Noise::Break][i % 4], 1.0));
        }
        assert!(mixer.voices.len() <= VOICES);
        assert!(mixer.voices.iter().filter(|v| v.kind == Noise::Boom as usize).count() <= SETS[Noise::Boom as usize].2);
        let loud = loudest(&mut mixer, 40);
        assert!((0.5..0.95).contains(&loud), "{loud}");
        loudest(&mut mixer, 300);
        assert!(mixer.voices.is_empty());
        assert_eq!(loudest(&mut mixer, 5), 0.0);
    }

    #[test]
    fn a_loud_sound_takes_the_place_of_a_quiet_one() {
        let mut mixer = Mixer::new();
        for _ in 0..30 {
            mixer.add(voice(Noise::Boom, 0.1));
        }
        mixer.add(voice(Noise::Boom, 0.9));
        assert!(mixer.voices.iter().any(|v| v.sides[0] == 0.9));
        mixer.add(voice(Noise::Boom, 0.01));
        assert!(mixer.voices.iter().all(|v| v.sides[0] != 0.01));
    }

    #[test]
    fn the_march_goes_round_and_fades_away() {
        let mut mixer = Mixer::new();
        (mixer.volume, mixer.level, mixer.tunes[0].goal) = (1.0, 1.0, 0.32);
        let blocks = MARCH.len() / BLOCK + 20;
        assert!((0.15..0.5).contains(&loudest(&mut mixer, blocks)));
        assert!(mixer.tunes[0].at < 48000 && mixer.tunes[0].at > 0);
        mixer.tunes[0].goal = 0.0;
        loudest(&mut mixer, 300);
        assert_eq!((loudest(&mut mixer, 5), mixer.tunes[0].at), (0.0, 0));
    }

    #[test]
    fn battle_music_rests_and_never_repeats_itself() {
        let mut tune = Tune::new(BATTLES, Some(REST), 99);
        let mut heard = std::collections::HashSet::new();
        for _ in 0..40 {
            let last = tune.tape;
            tune.goal = 0.2;
            tune.at = tune.tape.len() - 1;
            tune.fill(&mut [0.0; 2]);
            assert!(!std::ptr::eq(last, tune.tape) && tune.at == 0);
            assert!((REST[0]..=REST[1]).contains(&(tune.wait as f32 / RATE as f32)));
            tune.wait = 0;
            heard.insert(tune.tape.as_ptr());
        }
        assert_eq!(heard.len(), BATTLES.len());
    }

    #[test]
    fn a_hushed_battle_leaves_the_clicks_and_the_music() {
        let mut mixer = Mixer::new();
        (mixer.volume, mixer.level, mixer.scene) = (1.0, 1.0, [1.0, 0.0]);
        loudest(&mut mixer, 20);
        mixer.loops[0].goal = [1.0; 2];
        mixer.add(voice(Noise::Boom, 1.0));
        assert!(loudest(&mut mixer, 10) < 0.001);
        mixer.add(voice(Noise::Click, 1.0));
        assert!(loudest(&mut mixer, 10) > 0.05);
        mixer.tunes[0].goal = 0.32;
        assert!(loudest(&mut mixer, 200) > 0.05);
        (mixer.tunes[0].goal, mixer.scene[1]) = (0.0, 1.0);
        loudest(&mut mixer, 300);
        assert!(loudest(&mut mixer, 10) > 0.05);
    }

    #[test]
    fn each_kind_of_sound_is_remembered_by_itself() {
        let place = std::env::temp_dir().join(format!("plastic-battalion-sound-{}", std::process::id()));
        std::fs::create_dir_all(&place).unwrap();
        let load = || Sound::new(false, None, Some(place.clone()));
        let kinds = |s: &Sound| (s.off(), s.backdrop, s.effects, s.music);
        assert_eq!(kinds(&load()), (false, true, true, true));
        load().quieten_backdrop();
        assert_eq!(kinds(&load()), (false, false, true, true));
        load().quieten_effects();
        load().quieten_backdrop();
        assert_eq!(kinds(&load()), (false, true, false, true));
        load().silence();
        assert_eq!(kinds(&load()), (true, true, false, true));
        load().silence();
        assert_eq!(kinds(&load()), (false, true, false, true));
        let _ = std::fs::remove_dir_all(&place);
    }

    #[test]
    fn mute_is_silent() {
        let mut mixer = Mixer::new();
        mixer.add(voice(Noise::Crash, 1.0));
        assert_eq!(loudest(&mut mixer, 20), 0.0);
    }
}
