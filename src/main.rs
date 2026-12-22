#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod battle;
mod benchmark;
mod camera;
mod command;
mod gpu;
mod pace;
mod png;
mod renderer;
mod scene;
mod text;
mod window;

use battle::Battle;
use benchmark::{ARMIES, Benchmark, Step};
use camera::{Camera, Pose, START};
use command::Command;
use kit::math::vec3;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const HINT: &str = concat!("F1 stats  F3 benchmark  F4 blur  F12 screenshot  F5-F8 army size   ", env!("CARGO_PKG_VERSION"));

const GAME: [bool; 2] = [false, true];
const SHOW: [bool; 2] = [true, true];

struct Options {
    size: (i32, i32),
    crowd: usize,
    vsync: bool,
    max_fps: u32,
    stats: bool,
    capture: Option<String>,
    bench: Option<String>,
    pose: Pose,
    validate: bool,
    frames: u32,
    benchmark: bool,
    play: Vec<(u32, String, f32, f32)>,
}

fn options() -> Options {
    let mut o = Options {
        size: (1600, 900),
        crowd: 1000,
        vsync: true,
        max_fps: pace::MAX_FPS,
        stats: false,
        capture: None,
        bench: None,
        pose: START,
        validate: std::env::var_os("PB_VALIDATE").is_some(),
        frames: 40,
        benchmark: false,
        play: Vec::new(),
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut next = || args.next().unwrap_or_default();
        match a.as_str() {
            "--size" => {
                if let Some((w, h)) = next().split_once('x') {
                    o.size = (w.parse().unwrap_or(1600), h.parse().unwrap_or(900));
                }
            }
            "--crowd" => o.crowd = next().parse().unwrap_or(1000).clamp(1, 5000),
            "--vsync" => o.vsync = true,
            "--no-vsync" => o.vsync = false,
            "--max-fps" => o.max_fps = next().parse().unwrap_or(pace::MAX_FPS),
            "--stats" => o.stats = true,
            "--capture" => o.capture = Some(next()),
            "--benchmark" => o.benchmark = true,
            "--play" => {
                for step in next().split(';') {
                    let mut part = step.split_whitespace();
                    let frame = part.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    let act = part.next().unwrap_or_default().to_string();
                    let mut number = || part.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                    o.play.push((frame, act, number(), number()));
                }
            }
            "--frames" => o.frames = next().parse().unwrap_or(40),
            "--bench" => {
                o.bench = Some(next());
                o.vsync = false;
                o.max_fps = 0;
            }
            "--view" => {
                let v: Vec<f32> = next().split(',').filter_map(|v| v.parse().ok()).collect();
                if let [x, y, z, distance, yaw, pitch] = v[..] {
                    o.pose = Pose { focus: vec3(x, y, z), distance, yaw, pitch };
                }
            }
            _ => {}
        }
    }
    o
}

fn run() -> Result<(), String> {
    let o = options();
    let started = Instant::now();
    let mut window = window::Window::new(o.size.0, o.size.1, o.capture.is_some())?;
    let gpu = gpu::Gpu::new(&window, o.validate)?;
    let mut renderer = renderer::Renderer::new(gpu, o.vsync)?;
    let loaded = started.elapsed().as_secs_f32() * 1000.0;
    let scene = scene::Scene::tabletop();
    let mut battle = Battle::new(o.crowd, &scene.obstacles, 0, GAME);
    let mut armies = o.crowd;
    let mut benchmark: Option<(Benchmark, Pose, bool, usize)> = None;
    let mut notice = (String::new(), 0.0f32);
    let mut command = Command::default();
    let mut camera = Camera::new(o.pose);
    let mut text = text::Text::new();
    let mut stats = o.stats;
    let mut pace = pace::Pace::new(o.max_fps);
    let mut free = pace::Pace::new(0);
    let mut last = Instant::now();
    let mut smooth = 1.0 / 60.0;
    let mut frames = 0u32;
    let mut times: Vec<f32> = Vec::new();
    loop {
        if benchmark.is_some() { free.wait() } else { pace.wait() }
        for (_, act, x, y) in o.play.iter().filter(|p| p.0 == frames) {
            window.pretend(act, *x, *y);
        }
        let input = window.input();
        if input.quit {
            break;
        }
        stats ^= input.stats;
        if input.vsync {
            renderer.set_vsync(!renderer.vsync());
        }
        renderer.blur ^= input.blur;
        if input.fullscreen {
            window.toggle_fullscreen();
        }
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        smooth += (dt - smooth) * 0.05;
        let size = window.pixels();
        if size.0 == 0 || size.1 == 0 {
            window.rest();
            continue;
        }
        if (input.benchmark || (o.benchmark && frames == 0)) && benchmark.is_none() {
            let title = format!(
                "Plastic Battalion {VERSION}\n{}\n{}x{}, {} processor threads\n\n",
                renderer.name(), size.0, size.1, std::thread::available_parallelism().map_or(0, |n| n.get())
            );
            benchmark = Some((Benchmark::new(title), camera.goal(), renderer.vsync(), armies));
            renderer.set_vsync(false);
            camera.jump(benchmark::VIEW);
            command.forget();
            battle = Battle::new(ARMIES[0], &scene.obstacles, battle.version + 1, SHOW);
        }
        let mut finished = false;
        if let Some((run, ..)) = &mut benchmark {
            match run.frame(dt, renderer.stats.units, renderer.stats.gpu) {
                Step::Run => {}
                Step::Next(n) => battle = Battle::new(n, &scene.obstacles, battle.version + 1, SHOW),
                Step::Finished => finished = true,
            }
        } else {
            if let Some(n) = input.army {
                armies = ARMIES[n];
                command.forget();
                battle = Battle::new(armies, &scene.obstacles, battle.version + 1, GAME);
            }
            camera.update(&input, dt.min(0.1));
            command.update(&input, &camera, size.0 as f32 / size.1 as f32, &mut battle, dt);
        }
        if finished && let Some((run, pose, vsync, count)) = benchmark.take() {
            notice = match std::fs::write(benchmark::FILE, &run.report) {
                Ok(()) => (format!("{}\nSaved as {}", run.report, benchmark::FILE), 30.0),
                Err(e) => (format!("{}\nCould not be saved: {e}", run.report), 30.0),
            };
            renderer.set_vsync(vsync);
            camera.jump(pose);
            if o.benchmark {
                break;
            }
            armies = count;
            battle = Battle::new(armies, &scene.obstacles, battle.version + 1, GAME);
        }
        battle.update(dt);
        notice.1 -= dt;
        text.clear(if size.1 > 1300 { 3.0 } else { 2.0 });
        if stats {
            let s = &renderer.stats;
            text.line(format_args!("{:.0} fps  {:.2} ms", 1.0 / smooth, smooth * 1000.0));
            text.line(format_args!("gpu {:.2} ms", s.gpu));
            for (name, ms) in renderer::PASSES.iter().zip(s.passes) {
                text.line(format_args!("  {name:<8}{ms:.2}"));
            }
            text.line(format_args!("battle {:.2} ms a step", battle.cost));
            text.line(format_args!("{} soldiers  {} in view  {}k triangles", battle.units.len(), s.units, s.triangles / 1000));
            text.line(format_args!("vsync {}", if renderer.vsync() { "on" } else { "off" }));
            text.line(format_args!("{} mb video memory", s.video_memory >> 20));
            text.line(format_args!("{}x{}  {}", size.0, size.1, renderer.name()));
        }
        if let Some((run, ..)) = &benchmark {
            let (at, of) = run.progress();
            text.line(format_args!("Benchmark {at} of {of}: {} soldiers", battle.units.len()));
        } else if notice.1 > 0.0 {
            for line in notice.0.lines() {
                text.line(format_args!("{line}"));
            }
        }
        text.corner(size, HINT);
        if benchmark.is_none() {
            match battle.count() {
                0 => text.foot(size, format_args!("Click or drag to choose soldiers")),
                1 => text.foot(size, format_args!("1 soldier  Right click to send")),
                n => text.foot(size, format_args!("{n} soldiers  Right click to send")),
            }
            let (w, h) = (size.0 as f32, size.1 as f32);
            if let Some((low, high)) = command.area(w / h) {
                text.frame([low[0] * w, low[1] * h], [high[0] * w, high[1] * h]);
            }
        }
        frames += 1;
        let mut capture = None;
        if o.capture.is_some() && frames == o.frames {
            capture = o.capture.clone();
        } else if input.screenshot {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let name = format!("plastic-battalion-{now}.png");
            notice = (format!("Screenshot saved as {name}"), 4.0);
            capture = Some(name);
        }
        renderer.draw(size, &scene, &battle, &camera, command.marker(), &text, started.elapsed().as_secs_f32(), capture.as_deref())?;
        if o.capture.is_some() && frames >= o.frames {
            break;
        }
        if let Some(path) = &o.bench {
            if frames > 60 {
                times.push(dt * 1000.0);
            }
            if started.elapsed().as_secs_f32() > 8.0 {
                times.sort_by(f32::total_cmp);
                let s = &renderer.stats;
                let mean = times.iter().sum::<f32>() / times.len() as f32;
                let mut report = format!(
                    "{VERSION}\n{}\n{}x{} units {} triangles {}\nstart {loaded:.0} ms\nframe mean {mean:.2} ms ({:.0} fps), 99th {:.2} ms\ngpu {:.2} ms\n",
                    renderer.name(), size.0, size.1, s.units, s.triangles, 1000.0 / mean, times[times.len() * 99 / 100], s.gpu
                );
                for (name, ms) in renderer::PASSES.iter().zip(s.passes) {
                    report += &format!("  {name} {ms:.2}\n");
                }
                report += &format!("video memory {} MB\n", s.video_memory >> 20);
                std::fs::write(path, report).map_err(|e| e.to_string())?;
                break;
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(message) = run() {
        eprintln!("{message}");
        window::alert(&message);
        std::process::exit(1);
    }
}
