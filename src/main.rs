#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod battle;
mod benchmark;
mod camera;
mod command;
mod effects;
mod gpu;
mod keys;
mod net;
mod pace;
mod panel;
mod png;
mod renderer;
mod scene;
mod settings;
mod window;

use battle::Battle;
use benchmark::{ARMIES, Benchmark, Step};
use camera::{Camera, Pose, START};
use command::Command;
use keys::{Deed, Keys};
use kit::math::vec3;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: [(&str, Deed, bool, bool); 8] = [
    ("stats", Deed::Stats, true, true), ("benchmark", Deed::Benchmark, false, true), ("big battle", Deed::Army(0), true, false), ("army size", Deed::Army(0), false, true),
    ("host", Deed::Host, true, true), ("join", Deed::Join, true, true), ("screenshot", Deed::Screenshot, true, true), ("bases", Deed::Again, false, true),
];

const GAME: sim::Rules = sim::Rules { roam: [false, true], fight: true };
const DUEL: sim::Rules = sim::Rules { roam: [false, false], fight: true };
const SHOW: sim::Rules = sim::Rules { roam: [true, true], fight: false };

enum Lobby {
    Idle,
    Host(net::Host, String),
    Typing(String),
    Joining(std::sync::mpsc::Receiver<Result<(net::Link, net::Match), String>>),
}

struct Options {
    size: (i32, i32),
    crowd: usize,
    vsync: bool,
    max_fps: u32,
    stats: bool,
    capture: Option<String>,
    bench: Option<String>,
    pose: Option<Pose>,
    validate: bool,
    frames: u32,
    benchmark: bool,
    play: Vec<(u32, String, f32, f32)>,
    skip: u32,
    host: Option<bool>,
    join: Option<String>,
    keys: Option<String>,
}

fn options() -> Options {
    let mut o = Options {
        size: (1600, 900),
        crowd: 0,
        vsync: true,
        max_fps: pace::MAX_FPS,
        stats: false,
        capture: None,
        bench: None,
        pose: None,
        validate: std::env::var_os("PB_VALIDATE").is_some(),
        frames: 40,
        benchmark: false,
        play: Vec::new(),
        skip: 0,
        host: None,
        join: None,
        keys: None,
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
            "--crowd" => o.crowd = next().parse().unwrap_or(1000).clamp(0, 5000),
            "--vsync" => o.vsync = true,
            "--no-vsync" => o.vsync = false,
            "--max-fps" => o.max_fps = next().parse().unwrap_or(pace::MAX_FPS),
            "--stats" => o.stats = true,
            "--capture" => o.capture = Some(next()),
            "--benchmark" => o.benchmark = true,
            "--skip" => o.skip = next().parse().unwrap_or(0),
            "--host" => o.host = Some(false),
            "--host-private" => o.host = Some(true),
            "--join" => o.join = Some(next()),
            "--keys" => o.keys = Some(next()),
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
                    o.pose = Some(Pose { focus: vec3(x, y, z), distance, yaw, pitch });
                }
            }
            _ => {}
        }
    }
    o
}

fn home(side: u8) -> Pose {
    let k = if side == 0 { 1.0 } else { -1.0 };
    let at = scene::HOME.map(|v| v as f32 / sim::ONE as f32 * k);
    Pose { focus: vec3(at[0] + k * 10.0, 1.0, at[1]), distance: 105.0, yaw: 0.0, pitch: 0.85 }
}

fn run() -> Result<(), String> {
    let o = options();
    let started = Instant::now();
    let mut window = window::Window::new(o.size.0, o.size.1, o.capture.is_some())?;
    let gpu = gpu::Gpu::new(&window, o.validate)?;
    let mut screen = panel::Screen::new()?;
    let mut renderer = renderer::Renderer::new(gpu, screen.ui.font(), o.vsync)?;
    let loaded = started.elapsed().as_secs_f32() * 1000.0;
    let scenes = [scene::Scene::arena(), scene::Scene::tabletop()];
    let mut scene = &scenes[(o.crowd > 0) as usize];
    let mut battle = Battle::new(o.crowd, &scene.obstacles, 0, GAME, battle::SEED, None);
    battle.skip(o.skip);
    let mut armies = o.crowd;
    let mut benchmark: Option<(Benchmark, Pose, bool, usize)> = None;
    let (mut keys, problems) = Keys::load(o.keys.as_ref().map(std::path::PathBuf::from).or_else(keys::place));
    let mut settings = settings::Settings::default();
    let mut notice = (problems.iter().take(8).cloned().collect::<Vec<_>>().join("\n"), if problems.is_empty() { 0.0f32 } else { 20.0 });
    let mut lobby = Lobby::Idle;
    let mut address = String::new();
    if let Some(private) = o.host {
        lobby = Lobby::Host(net::Host::new(net::Match { count: o.crowd as u32, seed: battle::SEED }, private)?, net::own_address());
    }
    if let Some(to) = &o.join {
        lobby = Lobby::Joining(net::join(to, VERSION));
    }
    let mut effects = effects::Effects::new(&scene.obstacles);
    let mut command = Command::default();
    let mut camera = Camera::new(o.pose.unwrap_or(if o.crowd == 0 { home(0) } else { START }));
    if o.crowd == 0 {
        camera.home = home(0);
    }
    let (mut pointer, mut down) = (None, false);
    let mut told = f32::MAX;
    let mut banner: Vec<(&str, String)> = Vec::new();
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
        let mut input = window.input(&mut keys);
        let busy = !matches!(lobby, Lobby::Idle);
        if let Some(at) = input.press.map(|p| p.0).or(input.release).or(input.mouse) {
            pointer = Some(at);
        }
        down = (down || input.press.is_some()) && input.release.is_none();
        settings.update(&mut input, &mut screen, window.pixels(), &mut keys, benchmark.is_none() && !busy);
        if input.quit || (input.cancel && !busy && battle.link.is_none() && !command.escape()) {
            break;
        }
        stats ^= input.stats;
        if input.vsync {
            renderer.set_vsync(!renderer.vsync());
        }
        if input.fullscreen {
            window.toggle_fullscreen();
        }
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        smooth += (dt - smooth) * 0.05;
        let size = window.pixels();
        if size.0 == 0 || size.1 == 0 {
            window.rest();
            battle.update(dt);
            battle.events.clear();
            continue;
        }
        let mut found = None;
        if input.cancel && busy {
            lobby = Lobby::Idle;
        } else if benchmark.is_none() && battle.link.is_none() && !busy {
            if input.host {
                match net::Host::new(net::Match { count: if battle.based { 0 } else { armies } as u32, seed: battle::SEED ^ started.elapsed().as_nanos() as u64 }, false) {
                    Ok(host) => lobby = Lobby::Host(host, net::own_address()),
                    Err(e) => notice = (e, 6.0),
                }
            } else if input.join {
                lobby = Lobby::Typing(address.clone());
            }
        }
        match &mut lobby {
            Lobby::Idle => {}
            Lobby::Host(host, _) => found = host.poll(VERSION),
            Lobby::Typing(text) => {
                for _ in 0..input.erase {
                    text.pop();
                }
                text.push_str(&input.typed);
                text.truncate(60);
                address = text.clone();
                if input.enter && !address.is_empty() {
                    lobby = Lobby::Joining(net::join(&address, VERSION));
                }
                input = window::Input { screenshot: input.screenshot, ..Default::default() };
            }
            Lobby::Joining(answer) => match answer.try_recv() {
                Ok(Ok(met)) => found = Some(met),
                Ok(Err(e)) => {
                    notice = (e, 6.0);
                    lobby = Lobby::Idle;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(_) => lobby = Lobby::Idle,
            },
        }
        if let Some((link, game)) = found {
            lobby = Lobby::Idle;
            scene = &scenes[(game.count > 0) as usize];
            command.forget();
            effects.clear(&scene.obstacles);
            battle = Battle::new(game.count as usize, &scene.obstacles, battle.version + 1, DUEL, game.seed, Some(link));
            camera.home = if battle.based { home(battle.side) } else { START };
            camera.jump(camera.home);
        }
        let over = battle.trouble().is_some() || battle.winner().is_some();
        if battle.based && !over {
            input.again = false;
        }
        if battle.link.is_some() {
            input.benchmark = false;
            input.army = None;
            input.again &= over;
            input.again |= input.cancel && (over || !command.escape());
        }
        if (input.benchmark || (o.benchmark && frames == 0)) && benchmark.is_none() && matches!(lobby, Lobby::Idle) {
            let title = format!(
                "Plastic Battalion {VERSION}\n{}\n{}x{}, {} processor threads\n\n",
                renderer.name(), size.0, size.1, std::thread::available_parallelism().map_or(0, |n| n.get())
            );
            benchmark = Some((Benchmark::new(title), camera.goal(), renderer.vsync(), armies));
            renderer.set_vsync(false);
            camera.jump(benchmark::VIEW);
            scene = &scenes[1];
            command.forget();
            effects.clear(&scene.obstacles);
            battle = Battle::new(ARMIES[0], &scene.obstacles, battle.version + 1, SHOW, battle::SEED, None);
        }
        let mut finished = false;
        if let Some((run, ..)) = &mut benchmark {
            match run.frame(dt, renderer.stats.units, renderer.stats.gpu) {
                Step::Run => {}
                Step::Next(n) => battle = Battle::new(n, &scene.obstacles, battle.version + 1, SHOW, battle::SEED, None),
                Step::Finished => finished = true,
            }
        } else {
            if input.army.is_some() || input.again {
                armies = input.army.map_or(if battle.winner().is_none() { 0 } else { armies }, |n| ARMIES[n]);
                scene = &scenes[(armies > 0) as usize];
                command.forget();
                effects.clear(&scene.obstacles);
                battle = Battle::new(armies, &scene.obstacles, battle.version + 1, GAME, battle::SEED ^ frames as u64, None);
                camera.home = if battle.based { home(0) } else { START };
                camera.jump(camera.home);
            }
            camera.update(&input, dt.min(0.1));
            command.update(&mut input, &mut screen, &mut camera, size, &mut battle, &scene.obstacles, dt);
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
            scene = &scenes[(armies > 0) as usize];
            effects.clear(&scene.obstacles);
            battle = Battle::new(armies, &scene.obstacles, battle.version + 1, GAME, battle::SEED, None);
        }
        let flow = if settings.open && battle.link.is_none() { 0.0 } else { dt };
        battle.update(flow);
        for event in std::mem::take(&mut battle.events) {
            effects.take(event, &battle);
        }
        effects.update(flow);
        let ghost = command.ghost(&camera, size.0 as f32 / size.1 as f32, &battle, &scene.obstacles);
        effects.stand(&battle, command.picked_site(), ghost);
        let alive = [battle.living(0), battle.living(1)];
        notice.1 -= dt;
        let clock = Instant::now();
        screen.clear();
        let values = &mut screen.ui.values;
        values.set("version", format_args!("{VERSION}"));
        values.flag("stats", stats);
        told += dt;
        if stats && told > 0.25 {
            told = 0.0;
            let s = &renderer.stats;
            values.rows("stats", 8 + renderer::PASSES.len());
            let mut row = 0;
            let mut line = |name: &str, value: std::fmt::Arguments| {
                values.put("stats", row, "name", format_args!("{name}"));
                values.put("stats", row, "value", value);
                row += 1;
            };
            line("speed", format_args!("{:.0} fps, {:.2} ms", 1.0 / smooth, smooth * 1000.0));
            line("graphics", format_args!("{:.2} ms", s.gpu));
            for (name, ms) in renderer::PASSES.iter().zip(s.passes) {
                line(name, format_args!("{ms:.2} ms"));
            }
            line("screen", format_args!("{:.3} ms", screen.cost));
            line("battle", format_args!("{:.2} ms a step", battle.cost));
            line("soldiers", format_args!("{}, {} in view", battle.units.len(), s.units));
            line("triangles", format_args!("{}k", s.triangles / 1000));
            line("vsync", format_args!("{}, {}x{}", if renderer.vsync() { "on" } else { "off" }, size.0, size.1));
            line("memory", format_args!("{} MB, {}", s.video_memory >> 20, renderer.name()));
        }
        let mut lines = 0;
        if let Some((run, ..)) = &benchmark {
            let (at, of) = run.progress();
            values.rows("notice", 1);
            values.put("notice", 0, "text", format_args!("Benchmark {at} of {of}: {} soldiers", battle.units.len()));
            lines = 1;
        } else if notice.1 > 0.0 {
            lines = notice.0.lines().count();
            values.rows("notice", lines);
            for (i, line) in notice.0.lines().enumerate() {
                values.put("notice", i, "text", format_args!("{line}"));
            }
        } else {
            values.rows("notice", 0);
        }
        values.flag("notice", lines > 0);
        let help = HELP.iter().filter(|h| if battle.based { h.2 } else { h.3 });
        values.rows("help", help.clone().count());
        for (i, (name, key, ..)) in help.enumerate() {
            values.put("help", i, "name", format_args!("{name}"));
            values.put("help", i, "key", format_args!("{}", if *key == Deed::Army(0) { &keys.sizes } else { keys.first(*key) }));
        }
        values.set("help.keys", format_args!("{}", keys.first(Deed::Keys)));
        settings.show(values, &keys);
        banner.clear();
        if benchmark.is_none() {
            let won = battle.winner();
            let press = |to: &str| match keys.first(Deed::Again) {
                "" => format!("Choose a key for a new battle to {to}"),
                key => format!("Press {key} to {to}"),
            };
            let army = ["green", "tan"][battle.side as usize];
            match (&lobby, battle.trouble()) {
                (Lobby::Host(_, own), _) => banner.extend([("", "Waiting for a friend. They press F10 and type:".into()), ("big", own.clone()), ("", "Esc to cancel".into())]),
                (Lobby::Typing(to), _) => banner.extend([("", "Type your friend's address, then press Enter:".into()), ("big", format!("{to}_")), ("", "Esc to cancel".into())]),
                (Lobby::Joining(_), _) => banner.push(("", "Joining...".into())),
                _ if won == Some(battle.side) => banner.extend([("big", "You won!".into()), ("", press("start a new battle"))]),
                _ if won.is_some() => banner.extend([("big", "You lost".into()), ("", press("start a new battle"))]),
                (_, Some(trouble)) => banner.extend([("", trouble.to_string()), ("", press("carry on alone"))]),
                _ if battle.link.is_some() => banner.push(("", format!("You are the {army} army"))),
                _ => {}
            }
        }
        values.rows("banner", banner.len());
        for (i, (kind, text)) in banner.iter().enumerate() {
            values.put("banner", i, "kind", format_args!("{kind}"));
            values.put("banner", i, "text", format_args!("{text}"));
        }
        values.flag("banner", !banner.is_empty());
        panel::show(values, &battle, &command, &keys, alive);
        let (w, h) = (size.0 as f32, size.1 as f32);
        let scale = (h / 1080.0).min(w / 1700.0).max(0.8);
        screen.ui.update([w, h], scale, pointer.map(|p: [f32; 2]| [p[0] * w, p[1] * h]), down);
        if benchmark.is_none() {
            if battle.based {
                screen.bars(size, &battle, &command, &camera);
                if !settings.open {
                    screen.map(&battle, &camera);
                }
            }
            if let Some((low, high)) = command.area(w / h) {
                screen.drag([low[0] * w, low[1] * h], [high[0] * w, high[1] * h]);
            }
        }
        screen.cost += (clock.elapsed().as_secs_f32() * 1000.0 - screen.cost) * 0.05;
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
        renderer.draw(size, &scene, &battle, &effects, &camera, command.marker(), &screen, started.elapsed().as_secs_f32(), capture.as_deref())?;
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
                report += &format!("  screen {:.3} (processor), {} shapes, worked out {} times in {frames} frames\n", screen.cost, screen.quads().iter().map(|q| q.len()).sum::<usize>(), screen.ui.version);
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
