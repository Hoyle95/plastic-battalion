#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod battle;
mod bricks;
mod benchmark;
mod camera;
mod command;
mod effects;
mod extras;
mod gpu;
mod hoses;
mod keys;
mod menu;
mod mods;
mod net;
mod pace;
mod panel;
mod png;
mod renderer;
mod scene;
mod settings;
mod sound;
mod window;

use battle::Battle;
use benchmark::{ARMIES, Benchmark, Step};
use camera::{Camera, Pose, START};
use command::Command;
use keys::{Deed, Keys};
use kit::math::vec3;
use sound::{Noise, Sound};
use menu::{Choice, Menu, Page};
use std::time::Instant;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: [(&str, Deed, bool, bool); 9] = [
    ("stats", Deed::Stats, true, true), ("benchmark", Deed::Benchmark, false, true), ("big battle", Deed::Army(0), true, false), ("army size", Deed::Army(0), false, true),
    ("host", Deed::Host, true, true), ("join", Deed::Join, true, true), ("screenshot", Deed::Screenshot, true, true), ("hide screen", Deed::Hide, true, true), ("bases", Deed::Again, false, true),
];

const GAME: sim::Rules = sim::Rules { roam: [false, true], fight: true };
const DUEL: sim::Rules = sim::Rules { roam: [false, false], fight: true };
const BACKDROP: sim::Rules = sim::Rules { roam: [true, true], fight: true };
const CROWD: usize = 500;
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
    both: bool,
    host: Option<bool>,
    join: Option<String>,
    keys: Option<String>,
    folder: Option<String>,
    menu: Option<bool>,
    mods: bool,
    sound: Option<bool>,
    record: Option<String>,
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
        both: false,
        host: None,
        join: None,
        keys: None,
        folder: None,
        menu: None,
        mods: true,
        sound: None,
        record: None,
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
            "--rich" => {}
            "--both" => o.both = true,
            "--skip" => o.skip = next().parse().unwrap_or(0),
            "--host" => o.host = Some(false),
            "--host-private" => o.host = Some(true),
            "--join" => o.join = Some(next()),
            "--folder" => o.folder = Some(next()),
            "--menu" => o.menu = Some(true),
            "--skirmish" => o.menu = Some(false),
            "--no-sound" => o.sound = Some(false),
            "--sound" => o.sound = Some(true),
            "--record" => o.record = Some(next()),
            "--no-mods" => o.mods = false,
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

fn drift(seconds: f32) -> Pose {
    Pose { focus: vec3(-14.0, 1.0, 4.0), distance: 92.0, yaw: 0.35 * (seconds * 0.05).sin(), pitch: 0.5 }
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
    let direct = o.crowd > 0 || o.skip > 0 || o.benchmark || o.bench.is_some() || o.capture.is_some() || o.pose.is_some() || o.host.is_some() || o.join.is_some() || !o.play.is_empty();
    let mut menu = Menu::new(o.menu.unwrap_or(!direct));
    if menu.open() {
        scene = &scenes[1];
    }
    let mut battle = if menu.open() { Battle::new(CROWD, &scene.obstacles, 0, BACKDROP, battle::SEED, None) } else { Battle::new(o.crowd, &scene.obstacles, 0, if o.both { BACKDROP } else { GAME }, battle::SEED, None) };
    battle.skip(o.skip);
    let mut armies = o.crowd;
    let mut benchmark: Option<(Benchmark, Pose, bool, usize)> = None;
    let place = o.folder.as_ref().map(std::path::PathBuf::from).or_else(keys::place);
    let (mut keys, mut problems) = Keys::load(o.keys.as_ref().map(std::path::PathBuf::from).or_else(|| place.as_ref().map(|p| p.join("keys.txt"))));
    let kept = place.clone().filter(|_| o.capture.is_none() || o.folder.is_some());
    let mut mods = mods::Mods::load(place.filter(|_| o.mods && (o.capture.is_none() || o.folder.is_some())), &mut screen);
    problems.extend(mods.news().filter(|n| !n.is_empty()));
    let loud = o.sound.unwrap_or(o.capture.is_none() && o.bench.is_none() && !o.benchmark && o.record.is_none());
    let mut sound = Sound::new(loud, o.record.clone(), kept);
    let mut begun = 1u64;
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
    let mut hidden = false;
    let mut paces = [0.0f32; extras::TIMES];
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
        screen.touch(&mut input, window.pixels(), pointer);
        window.write(screen.ui.typing());
        down = (down || input.press.is_some()) && input.release.is_none();
        if let Some((at, _)) = input.press
            && let ui::Hit::Action(_) = screen.ui.hit([at[0] * window.pixels().0 as f32, at[1] * window.pixels().1 as f32])
        {
            sound.play(Noise::Click);
        }
        settings.update(&mut input, &mut screen, window.pixels(), &mut keys, benchmark.is_none() && !busy);
        if std::mem::take(&mut input.plain) && mods.worn() {
            mods.pick(0, &mut screen);
        }
        let mut wanted = None;
        for (name, value) in std::mem::take(&mut screen.asked) {
            let Ok(value) = value.parse::<f32>() else { continue };
            match name.as_str() {
                "sound:volume" => {
                    sound.volume = value.clamp(0.0, 100.0) as i32;
                    sound.change(0);
                }
                _ if menu.playing && !menu.open() && !settings.open => wanted = Some(value.clamp(100.0, 5000.0) as usize),
                _ => {}
            }
        }
        if input.mute || input.volume != 0 {
            if input.mute { sound.silence() } else { sound.change(input.volume) }
            notice = (sound.says(), 2.0);
        }
        let choice = if busy || settings.open || benchmark.is_some() { None } else { menu.update(&mut input, &mut screen, window.pixels(), &mut mods) };
        if input.quit || choice == Some(Choice::Quit) {
            break;
        }
        match choice {
            Some(Choice::Volume(steps)) => sound.change(steps),
            Some(Choice::Mute) => sound.silence(),
            _ => {}
        }
        let stop = benchmark.is_some() && input.cancel;
        if input.cancel && !busy && !stop && !command.escape() {
            menu.page = Page::Main;
        }
        stats ^= input.stats;
        hidden = (hidden != input.hide) && !settings.open && !menu.open() && matches!(lobby, Lobby::Idle) && benchmark.is_none();
        screen.ui.hidden = hidden;
        if input.vsync {
            renderer.set_vsync(!renderer.vsync());
        }
        if input.fullscreen {
            window.toggle_fullscreen();
        }
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        smooth += (dt - smooth) * 0.05;
        paces[frames as usize % extras::TIMES] = dt * 1000.0;
        let size = window.pixels();
        if size.0 == 0 || size.1 == 0 {
            window.rest();
            battle.update(dt);
            battle.events.clear();
            continue;
        }
        mods.watch(&mut screen, menu.page == Page::Settings, dt);
        if let Some(news) = mods.news() {
            notice = (news, if menu.page == Page::Settings { 0.0 } else { 20.0 });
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
        let mut change: Option<(usize, sim::Rules, u64, Option<net::Link>)> = None;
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
            change = Some((game.count as usize, DUEL, game.seed, Some(link)));
        }
        let over = battle.trouble().is_some() || battle.winner().is_some();
        if battle.based && !over {
            input.again = false;
        }
        if battle.link.is_some() {
            input.benchmark = false;
            input.army = None;
            wanted = None;
            input.again &= over;
        }
        let seed = battle::SEED ^ started.elapsed().as_nanos() as u64;
        if change.is_none() && benchmark.is_none() {
            if choice == Some(Choice::Skirmish) {
                armies = 0;
                change = Some((0, GAME, seed, None));
            } else if input.army.is_some() || input.again || wanted.is_some() {
                armies = input.army.map(|n| ARMIES[n]).or(wanted).unwrap_or(if battle.winner().is_none() { 0 } else { armies });
                change = Some((armies, GAME, seed, None));
            } else if choice == Some(Choice::Leave) || (!menu.playing && battle.winner().is_some()) {
                menu.playing = false;
                armies = 0;
                change = Some((CROWD, BACKDROP, seed, None));
            }
        }
        if let Some((count, rules, seed, link)) = change {
            if rules.roam != BACKDROP.roam {
                (menu.playing, menu.page) = (true, Page::Shut);
            }
            scene = &scenes[(count > 0) as usize];
            begun += 1;
            command.forget();
            effects.clear(&scene.obstacles);
            battle = Battle::new(count, &scene.obstacles, battle.version + 1, rules, seed, link);
            camera.home = if battle.based { home(battle.side) } else { START };
            camera.jump(camera.home);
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
            if menu.playing {
                camera.update(&input, dt.min(0.1));
                command.update(&mut input, &mut screen, &mut camera, size, &mut battle, &scene.obstacles, dt);
            } else {
                camera.jump(drift(started.elapsed().as_secs_f32()));
            }
        }
        if (finished || stop) && let Some((run, pose, vsync, count)) = benchmark.take() {
            notice = if stop { Default::default() } else { match std::fs::write(benchmark::FILE, &run.report) {
                Ok(()) => (format!("{}\nSaved as {}", run.report, benchmark::FILE), 30.0),
                Err(e) => (format!("{}\nCould not be saved: {e}", run.report), 30.0),
            } };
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
        let covered = settings.open || menu.open();
        let flow = if (settings.open || menu.open() && menu.playing) && battle.link.is_none() { 0.0 } else { dt };
        battle.update(flow);
        for event in std::mem::take(&mut battle.events) {
            effects.take(event, &battle);
        }
        effects.update(flow);
        let ghost = command.ghost(&camera, size.0 as f32 / size.1 as f32, &battle, &scene.obstacles);
        effects.stand(&battle, command.picked_site(), ghost);
        sound.watch(&battle, begun, menu.playing && benchmark.is_none());
        sound.hear(&mut effects.noises, &battle, &camera, if menu.playing { 1.0 } else { 0.4 }, flow > 0.0 && battle.winner().is_none());
        sound.record(dt);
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
        menu.show(values, &mods, &keys, settings.open || benchmark.is_some() || !matches!(lobby, Lobby::Idle));
        banner.clear();
        if benchmark.is_none() {
            let won = battle.winner();
            let press = |to: &str| match keys.first(Deed::Again) {
                "" => format!("Choose a key for a new battle to {to}"),
                key => format!("Press {key} to {to}"),
            };
            let army = ["green", "tan"][battle.side as usize];
            match (&lobby, battle.trouble()) {
                (Lobby::Host(_, own), _) => banner.extend([("", "Waiting for a friend. They choose \"Join a friend\" and type:".into()), ("big", own.clone()), ("", "Esc to cancel".into())]),
                (Lobby::Typing(to), _) => banner.extend([("", "Type your friend's address, then press Enter:".into()), ("big", format!("{to}_")), ("", "Esc to cancel".into())]),
                (Lobby::Joining(_), _) => banner.push(("", "Joining...".into())),
                _ if !menu.playing => {}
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
        values.set("sound.volume", format_args!("{}", sound.volume));
        values.set("sound.state", format_args!("{}", if sound.mute { "off" } else { "" }));
        values.set("sound.button", format_args!("{}", if sound.mute { "Sound on" } else { "Mute" }));
        values.set("battle.size", format_args!("{}", if battle.based { extras::SIZE } else { armies }));
        screen.lists(&battle, &command);
        let (w, h) = (size.0 as f32, size.1 as f32);
        let scale = (h / 1080.0).min(w / 1700.0).max(0.8);
        screen.ui.update([w, h], scale, pointer.map(|p: [f32; 2]| [p[0] * w, p[1] * h]), down);
        let choosing = menu.page == Page::Settings;
        if stats && !choosing {
            screen.graph(&paces, (frames as usize + 1) % extras::TIMES);
        }
        if benchmark.is_none() {
            screen.table(size, &camera);
            if battle.based {
                screen.bars(size, &battle, &command, &camera);
                if !covered {
                    screen.map(&battle, &camera);
                }
            }
            if let Some((low, high)) = command.area(w / h) {
                screen.drag([low[0] * w, low[1] * h], [high[0] * w, high[1] * h]);
            }
        }
        if choosing {
            screen.under.truncate(panel::MAX_QUADS / 4);
        }
        screen.over.extend(screen.ui.caret(started.elapsed().as_secs_f32()));
        screen.cost += (clock.elapsed().as_secs_f32() * 1000.0 - screen.cost) * 0.05;
        frames += 1;
        let mut capture = None;
        if o.capture.is_some() && frames == o.frames {
            capture = o.capture.clone();
        } else if input.screenshot {
            match window::picture() {
                Ok(path) => {
                    notice = (format!("Saved in screenshots: {}", path.file_name().unwrap_or_default().to_string_lossy()), 4.0);
                    capture = Some(path.to_string_lossy().into_owned());
                }
                Err(e) => notice = (format!("The screenshot could not be saved: {e}"), 6.0),
            }
        }
        if let Some(atlas) = screen.ui.atlas()
            && let Err(e) = renderer.dress(&atlas)
        {
            screen.ui.undress();
            notice = (format!("The pictures could not be used: {e}"), 10.0);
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
