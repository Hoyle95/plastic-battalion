#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod battle;
mod bricks;
mod benchmark;
mod colors;
mod camera;
mod command;
mod crane;
mod effects;
mod extras;
mod gpu;
mod hoses;
mod keys;
mod link;
mod log;
mod menu;
mod mods;
mod net;
mod only;
mod pace;
mod panel;
mod png;
mod renderer;
mod results;
mod scene;
mod settings;
mod sound;
mod stream;
mod table;
mod window;
mod wire;

use battle::Battle;
use benchmark::{ARMIES, Benchmark, Step};
use camera::{Camera, Pose, START};
use command::Command;
use keys::{Deed, Keys};
use kit::math::vec3;
use sound::{Noise, Sound};
use battle::Setup;
use menu::{Choice, Menu, Page};
use sim::{Skill};
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const FILM: f32 = 1.0 / 30.0;
const RELEASES: &str = "https://github.com/Hoyle95/plastic-battalion/releases";
const BUILD: &str = concat!(env!("CARGO_PKG_VERSION"), "+", env!("RULES"));
const _: () = assert!(BUILD.len() <= meet::LONGEST_VERSION);
const HELP: [(&str, Deed); 3] = [("stats", Deed::Stats), ("screenshot", Deed::Screenshot), ("hide screen", Deed::Hide)];

const GAME: sim::Rules = sim::Rules { roam: [false, true], fight: true };
const BACKDROP: sim::Rules = sim::Rules { roam: [true, true], fight: true };
const LOOKS: [&str; 3] = ["Low", "Medium", "High"];
const RESCUES: u32 = 3;
const SHOW: sim::Rules = sim::Rules { roam: [true, true], fight: false };

const FADE: Duration = Duration::from_secs(12);
const RECENT: usize = 6;

#[derive(Default)]
struct Talk {
    open: bool,
    begin: bool,
    channel: u8,
    draft: String,
    heard: usize,
}

enum Lobby {
    Idle,
    Joining(std::sync::mpsc::Receiver<net::Joined>),
    Open(link::Link),
}

struct Options {
    size: (i32, i32),
    crowd: usize,
    vsync: bool,
    max_fps: u32,
    stats: bool,
    capture: Option<String>,
    film: Option<String>,
    bench: Option<String>,
    pose: Option<Pose>,
    validate: bool,
    frames: u32,
    benchmark: bool,
    play: Vec<(u32, String, f32, f32)>,
    skip: u32,
    both: bool,
    teams: Option<[u8; sim::ARMIES]>,
    host: Option<bool>,
    join: Option<String>,
    server: Option<String>,
    password: Option<String>,
    lobby: Option<String>,
    keys: Option<String>,
    folder: Option<String>,
    graphics: Option<String>,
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
        film: None,
        bench: None,
        pose: None,
        validate: std::env::var_os("PB_VALIDATE").is_some(),
        frames: 40,
        benchmark: false,
        play: Vec::new(),
        skip: 0,
        both: false,
        teams: None,
        host: None,
        join: None,
        server: None,
        password: None,
        lobby: None,
        keys: None,
        folder: None,
        graphics: None,
        menu: None,
        mods: true,
        sound: None,
        record: None,
    };
    let mut args = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned());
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
            "--rich" | "--parade" | "--towers" | "--dugout" | "--workshop" | "--scuffle" | "--dug" => {}
            "--film" => o.film = Some(next()),
            "--both" => o.both = true,
            "--teams" => {
                let mut list = next().bytes().map(|b| b.wrapping_sub(b'1') % 4).collect::<Vec<_>>();
                list.resize(4, 0);
                o.teams = list.try_into().ok();
            }
            "--skip" => o.skip = next().parse().unwrap_or(0),
            "--host" => o.host = Some(false),
            "--host-private" => o.host = Some(true),
            "--join" => o.join = Some(next()),
            "--server" => o.server = Some(next()),
            "--password" => o.password = Some(next()),
            "--lobby" => o.lobby = Some(next()),
            "--folder" => o.folder = Some(next()),
            "--graphics" => o.graphics = Some(next()),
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

fn home(scene: &scene::Scene, spot: u8) -> Pose {
    let ways = sim::ways(spot);
    let at = [0, 1].map(|i| (scene.home[i] * ways[i]) as f32 / sim::ONE as f32);
    Pose { focus: vec3(at[0] + ways[0] as f32 * 10.0, 1.0, at[1]), distance: 105.0, yaw: 0.0, pitch: 0.85 }
}

const LAP: f32 = 150.0;

fn drift(seconds: f32) -> Pose {
    let (yaw, pitch) = (seconds % LAP * std::f32::consts::TAU / LAP, 0.2f32);
    let (s, c) = yaw.sin_cos();
    let distance = 1.0 / (s / 300.0).hypot(c / 265.0) / pitch.cos();
    Pose { focus: vec3(c * -28.0, 82.0 - distance * pitch.sin(), s * 28.0), distance, yaw, pitch }
}

fn ears(seconds: f32) -> Camera {
    Camera::new(Pose { focus: vec3(0.0, 1.0, 0.0), distance: 110.0, pitch: 0.5, ..drift(seconds) })
}

fn rescue(window: &window::Window, font: &ui::font::Font, vsync: bool, quality: u32) -> Result<renderer::Renderer, String> {
    let mut trouble = String::new();
    for _ in 0..10 {
        match gpu::Gpu::new(window, false).and_then(|gpu| renderer::Renderer::new(gpu, font, vsync, quality, None)) {
            Ok(renderer) => return Ok(renderer),
            Err(e) => trouble = e,
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err(trouble)
}

struct Watch {
    began: Instant,
    frames: u32,
    worst: f32,
    slow: u32,
    told: Option<Instant>,
    place: String,
}

impl Watch {
    fn new() -> Watch {
        Watch { began: Instant::now(), frames: 0, worst: 0.0, slow: 0, told: None, place: String::new() }
    }

    fn look(&mut self, menu: &Menu, settings: bool, small: bool, benchmark: bool) {
        let place = format!("{}{:?}{}{}", if menu.playing { "Battle, menu " } else { "Menu " }, menu.page, if settings { ", keys" } else { "" }, if small { ", minimised" } else if benchmark { ", benchmark" } else { "" });
        if place != self.place {
            log::note(&format!("At: {place}"));
            self.place = place;
        }
    }

    fn frame(&mut self, dt: f32, renderer: &renderer::Renderer, battle: &Battle, playing: bool) {
        let ms = dt * 1000.0;
        self.frames += 1;
        self.worst = self.worst.max(ms);
        self.slow += (ms > 50.0) as u32;
        let s = &renderer.stats;
        if ms > 400.0 && self.told.is_none_or(|t| t.elapsed().as_secs() > 10) {
            self.told = Some(Instant::now());
            log::note(&format!("A picture took {ms:.0} ms, graphics card {:.1} ms, battle part {:.1} ms, {} units", s.gpu, battle.cost, s.units));
        }
        let seconds = self.began.elapsed().as_secs_f32();
        if seconds < 60.0 {
            return;
        }
        log::note(&format!("{:.0} pictures a second, slowest {:.0} ms, {} over 50 ms, graphics card {:.1} ms, {} MB used, {} units drawn", self.frames as f32 / seconds, self.worst, self.slow, s.gpu, s.video_memory >> 20, s.units));
        if playing {
            log::note(&battle.report());
            if let Some(link) = battle.link.as_ref().filter(|l| l.shared()) {
                log::note(&format!("Pings {:?}, paused {}", link.pings, link.paused()));
            }
        }
        *self = Watch { told: self.told, place: std::mem::take(&mut self.place), ..Watch::new() };
    }
}

fn run(only: only::Only) -> Result<(), String> {
    let o = options();
    let started = Instant::now();
    let folder = o.folder.as_ref().map(std::path::PathBuf::from);
    let hushed = o.capture.is_some();
    log::hush(hushed);
    let broke = if !hushed || folder.is_some() { log::start(folder, keys::place, BUILD) } else { None };
    let mut window = window::Window::new(o.size.0, o.size.1, o.capture.is_some())?;
    let scenes = [scene::Scene::tabletop(), scene::Scene::corners()];
    let direct = o.crowd > 0 || o.skip > 0 || o.benchmark || o.bench.is_some() || o.capture.is_some() || o.pose.is_some() || !o.play.is_empty();
    let mut menu = Menu::new(o.menu.unwrap_or(!direct || o.host.is_some() || o.join.is_some()));
    let mut game = Setup::new(o.crowd, if o.both { BACKDROP } else { GAME });
    game.start.team = o.teams.unwrap_or(game.start.team);
    if o.teams.is_some() {
        game.start.ai = [Skill::Normal; sim::ARMIES];
    }
    game.start.ai[0] = if o.both { Skill::Normal } else { Skill::Person };
    let first = if menu.open() { Setup::backdrop(battle::SEED) } else { game };
    let mut scene = first.stage(&scenes);
    let (gpu, screen, battle) = std::thread::scope(|s| {
        let screen = s.spawn(panel::Screen::new);
        let battle = s.spawn(|| Battle::new(first, scene, 0, None));
        (gpu::Gpu::new(&window, o.validate), screen.join(), battle.join())
    });
    let gpu = gpu?;
    let mut screen = screen.unwrap_or(Err("The menus could not be made".into()))?;
    let mut battle = battle.map_err(|_| "The battle could not be made")?;
    let place = o.folder.as_ref().map(std::path::PathBuf::from).or_else(keys::place);
    let kept = place.clone().filter(|_| o.capture.is_none() || o.folder.is_some());
    let known = kept.as_ref().and_then(|p| mods::small(&p.join("settings.txt")).ok().flatten()).unwrap_or_default();
    let wanted = o.graphics.as_deref().or_else(|| mods::setting(&known, "graphics"));
    let quality = wanted.and_then(|w| LOOKS.iter().position(|l| l.eq_ignore_ascii_case(w))).map_or(if gpu.weak { 1 } else { 2 }, |n| n as u32);
    let mut renderer = renderer::Renderer::new(gpu, screen.ui.font(), o.vsync, quality, Some(window.pixels()))?;
    let loaded = started.elapsed().as_secs_f32() * 1000.0;
    log::note("Graphics ready");
    battle.skip(o.skip);
    let mut benchmark: Option<(Benchmark, bool)> = None;
    let (mut keys, mut problems) = Keys::load(o.keys.as_ref().map(std::path::PathBuf::from).or_else(|| place.as_ref().map(|p| p.join("keys.txt"))));
    let mut mods = mods::Mods::load(place.filter(|_| o.mods && (o.capture.is_none() || o.folder.is_some())), &mut screen);
    problems.extend(mods.news().filter(|n| !n.is_empty()));
    let loud = o.sound.unwrap_or(o.capture.is_none() && o.bench.is_none() && !o.benchmark && o.record.is_none());
    let mut sound = Sound::new(loud, o.record.clone(), kept.clone());
    log::note(&format!("Shadows {}, sound {}, {} mods, {} problems in the keys or mods", LOOKS[renderer.quality as usize], if loud { "on" } else { "off" }, mods.count(), problems.len()));
    let mut begun = 1u64;
    let mut settings = settings::Settings::default();
    let mut notice = (problems.iter().take(8).cloned().collect::<Vec<_>>().join("\n"), if problems.is_empty() { 0.0f32 } else { 20.0 });
    if let Some(broke) = broke {
        notice = (format!("The game didn't close properly last time.\nIf it crashed, please send us this file:\n{broke}\nTo find it: Settings, Open game folder, {}", log::FOLDER), 20.0);
    }
    for problem in &problems {
        log::note(&format!("Problem: {}", log::unquote(problem)));
    }
    let mut lobby = Lobby::Idle;
    let mut search: Option<net::Search> = None;
    let mut newest = String::new();
    menu.rename(mods::setting(&known, "name").unwrap_or_default());
    menu.recall(mods::setting(&known, "plastic"), mods::setting(&known, "army"));
    let (mut saved, mut chosen) = (menu.rules, (menu.rules, Instant::now()));
    menu.server = o.server.clone().or_else(|| mods::setting(&known, "server").map(str::to_string)).unwrap_or(net::SERVER.into());
    let mut news = menu.open().then(|| net::newest(&menu.server));
    if let Some(private) = o.host {
        menu.invite();
        menu.reach = usize::from(o.lobby.is_none());
        lobby = Lobby::Open(link::Link::host(net::Door::new(battle::SEED ^ std::process::id() as u64, private)?, &menu.table, BUILD));
    }
    if let (Some(name), Lobby::Open(link)) = (&o.lobby, &lobby) {
        (menu.lobby, menu.password) = (name.clone(), o.password.clone().unwrap_or_default());
        link.show(&menu.server, name, &menu.password);
    }
    if let Some(to) = &o.join {
        (menu.page, menu.waiting) = (Page::Join, true);
        menu.message = "Joining...".into();
        lobby = Lobby::Joining(net::join(net::Call { to: to.clone(), far: false, password: o.password.clone().unwrap_or_default(), server: menu.server.clone() }, BUILD, &menu.nick));
    }
    let mut effects = effects::Effects::new(&scene.obstacles);
    let mut command = Command::default();
    let mut camera = Camera::new(o.pose.unwrap_or(if battle.based { home(scene, 0) } else { START }));
    if battle.based {
        camera.home = home(scene, 0);
    }
    let (mut pointer, mut down) = (None, false);
    let mut told = f32::MAX;
    let (mut chat_again, mut read) = (false, 0);
    let mut banner: Vec<(&str, String)> = Vec::new();
    let mut stats = o.stats;
    let mut hidden = false;
    let mut paces = [0.0f32; extras::TIMES];
    let mut pace = pace::Pace::new(o.max_fps);
    let mut free = pace::Pace::new(0);
    let mut last = Instant::now();
    let mut smooth = 1.0 / 60.0;
    let mut frames = 0u32;
    let mut told_over = false;
    let (mut roster, mut again) = (results::Roster::default(), results::Roster::default());
    let mut talk = Talk::default();
    let mut early = None;
    let mut missed: Option<String> = None;
    let mut times: Vec<f32> = Vec::new();
    let (mut rescues, mut rescued) = (0, Instant::now());
    let mut watch = Watch::new();
    log::note(&format!("Ready after {:.1} s, vsync {}, at most {} pictures a second", started.elapsed().as_secs_f32(), renderer.vsync(), o.max_fps));
    loop {
        log::beat();
        log::doing("waiting for the next picture");
        if benchmark.is_some() { free.wait() } else { pace.wait() }
        log::doing("reading the keys and mouse");
        for (_, act, x, y) in o.play.iter().filter(|p| p.0 == frames) {
            if act == "lose-graphics" {
                renderer.fail("Pretend trouble".into());
                continue;
            }
            if act == "stall" {
                std::thread::sleep(std::time::Duration::from_secs_f32(*x));
                continue;
            }
            window.pretend(act, *x, *y);
        }
        let still = settings.open || menu.open() && menu.playing;
        let mut input = window.input(&mut keys, &mut |size| {
            log::beat();
            if benchmark.is_some() {
                return;
            }
            let dt = std::mem::replace(&mut last, Instant::now()).elapsed().as_secs_f32();
            if let Lobby::Open(link) = &mut lobby {
                early = link.lobby(&mut menu.table).or(early);
            }
            let flow = if still && !battle.shared() || battle.paused() { 0.0 } else { dt };
            battle.update(flow);
            for event in std::mem::take(&mut battle.events) {
                effects.take(event, &battle);
            }
            effects.update(flow);
            effects.stand(&battle, command.picked_sites(), None, command.flash());
            let near = if menu.playing { &camera } else { &ears(started.elapsed().as_secs_f32()) };
            sound.hear(&mut effects.noises, &battle, near, if menu.playing { 1.0 } else { 0.2 }, flow > 0.0 && battle.winner().is_none());
            if !menu.playing {
                camera.jump(o.pose.unwrap_or_else(|| drift(started.elapsed().as_secs_f32())));
            }
            if frames > 0 && size.0 > 0 && size.1 > 0 {
                let _ = renderer.draw(size, scene, &battle, &effects, &camera, command.marker(), &screen, started.elapsed().as_secs_f32(), None);
            }
        });
        if only.called() {
            log::note("Opened again: brought to the front");
            window.show();
        }
        if let Some(at) = input.press.map(|p| p.0).or(input.release).or(input.mouse) {
            pointer = Some(at);
        }
        let chatting = screen.ui.typing_in("words");
        let speaking_up = screen.ui.typing_in("speech");
        if speaking_up && input.strokes.iter().any(|s| s.0 == ui::edit::Stroke::Tab) {
            input.strokes.retain(|s| s.0 != ui::edit::Stroke::Tab);
            let channels = battle.link.as_ref().map_or(&[table::EVERYONE][..], |l| l.channels());
            let at = channels.iter().position(|c| *c == talk.channel).map_or(0, |n| n + 1);
            talk.channel = channels[at % channels.len()];
        }
        screen.touch(&mut input, window.pixels(), pointer);
        let speaking = chatting && input.enter;
        window.write(screen.ui.typing());
        down = (down || input.press.is_some()) && input.release.is_none();
        let mut leaving = false;
        if let Some((at, _)) = input.press
            && let ui::Hit::Action(name) = screen.ui.hit([at[0] * window.pixels().0 as f32, at[1] * window.pixels().1 as f32])
        {
            match name {
                "battle:spectate" if battle.won() == Some(false) => {
                    battle.spectate();
                    command.forget();
                }
                "battle:quit" => leaving = menu.playing,
                _ => {}
            }
            sound.play(Noise::Click);
        }
        settings.update(&mut input, &mut screen, window.pixels(), &mut keys, benchmark.is_none());
        if std::mem::take(&mut input.plain) && mods.worn() {
            mods.pick(0, &mut screen);
        }
        let mut wanted = None;
        for (name, value) in std::mem::take(&mut screen.asked) {
            if name == "lobby:chat" {
                menu.write(&value);
                continue;
            }
            if name == "battle:speech" {
                talk.draft = value;
                continue;
            }
            if name == "lobby:title" {
                menu.lobby = meet::tidy(&value, meet::LONGEST_LOBBY);
                menu.message = if meet::decent(&menu.lobby) { "" } else { menu::UNFIT }.into();
                continue;
            }
            if name == "lobby:password" {
                menu.password = meet::tidy(&value, meet::LONGEST_PASSWORD);
                continue;
            }
            if name == "lobby:name" {
                menu.message = if meet::decent(&value) { "" } else { menu::UNFIT }.into();
                if !menu.message.is_empty() {
                    continue;
                }
                let new = table::tidy(&value);
                if let Some(path) = &kept {
                    let _ = mods::remember(&path.join("settings.txt"), "name", &new);
                }
                menu.rename(&new);
                if let Lobby::Open(link) = &mut lobby
                    && !link.hosting()
                {
                    link.ask(table::Ask::Name(new));
                }
                continue;
            }
            let Ok(value) = value.parse::<f32>() else { continue };
            match name.as_str() {
                "sound:volume" => {
                    sound.volume = value.clamp(0.0, 100.0) as i32;
                    sound.change(0);
                }
                "lobby:plastic" | "lobby:most" => menu.limit(&name, value),
                _ if menu.playing && !menu.open() && !settings.open => wanted = Some(value.clamp(100.0, 5000.0) as usize),
                _ => {}
            }
        }
        if input.mute || input.volume != 0 {
            if input.mute { sound.silence() } else { sound.change(input.volume) }
            notice = (sound.says(), 2.0);
        }
        let choice = if settings.open || benchmark.is_some() { None } else { menu.update(&mut input, &mut screen, window.pixels(), &mut mods) };
        let choice = choice.or(leaving.then_some(Choice::Leave));
        if speaking_up && !screen.ui.typing_in("speech") {
            talk.open = false;
            if input.enter
                && let Some(link) = &mut battle.link
            {
                link.say(talk.channel, &std::mem::take(&mut talk.draft));
            }
        } else if input.chat && menu.playing && battle.shared() && battle.trouble().is_none() {
            (talk.open, talk.begin) = (true, true);
        }
        if input.quit || choice == Some(Choice::Quit) {
            break;
        }
        if (speaking || choice == Some(Choice::Say))
            && let Lobby::Open(link) = &mut lobby
        {
            link.say(table::EVERYONE, &std::mem::take(&mut menu.draft));
            chat_again = true;
        }
        match &choice {
            Some(Choice::Host) => {
                match net::Door::new(battle::SEED ^ started.elapsed().as_nanos() as u64 ^ std::process::id() as u64, false) {
                    Ok(door) => {
                        let link = link::Link::host(door, &menu.table, BUILD);
                        if menu.reach == 0 {
                            log::note("Lobby goes online");
                            link.show(&menu.server, &menu.lobby, &menu.password);
                        }
                        lobby = Lobby::Open(link);
                    }
                    Err(e) => {
                        menu.return_home();
                        (menu.page, menu.message) = (Page::Create, e);
                    }
                }
            }
            Some(Choice::Join(to)) => lobby = Lobby::Joining(net::join(to.clone(), BUILD, &menu.nick)),
            Some(Choice::Ask(ask)) => {
                if let Lobby::Open(link) = &mut lobby {
                    link.ask(ask.clone());
                }
            }
            Some(Choice::Remove(place)) => {
                if let Some(link) = &mut battle.link {
                    link.remove(*place);
                }
            }
            Some(Choice::Volume(steps)) => sound.change(*steps),
            Some(Choice::Mute) => sound.silence(),
            Some(Choice::Music) => sound.quieten(),
            Some(Choice::Backdrop) => sound.quieten_backdrop(),
            Some(Choice::Update) => {
                if !mods::visit(RELEASES) {
                    notice = (format!("The newest version is at {RELEASES}"), 12.0);
                }
            }
            Some(Choice::Effects) => sound.quieten_effects(),
            Some(Choice::Quality(n)) => {
                renderer.quality = *n;
                log::note(&format!("Graphics set to {}", LOOKS[*n as usize]));
                if let Some(path) = &kept {
                    let _ = mods::remember(&path.join("settings.txt"), "graphics", LOOKS[*n as usize]);
                }
            }
            _ => {}
        }
        log::doing("running the menus and the battle");
        let stop = benchmark.is_some() && input.cancel;
        if input.cancel && !stop && !command.escape() {
            menu.page = Page::Main;
        }
        stats ^= input.stats;
        hidden = (hidden != input.hide) && !settings.open && !menu.open() && benchmark.is_none();
        screen.ui.hidden = hidden;
        if input.vsync {
            renderer.set_vsync(!renderer.vsync());
            log::note(&format!("Vsync {}", renderer.vsync()));
        }
        if input.fullscreen {
            window.toggle_fullscreen();
        }
        let dt = if o.film.is_some() { FILM } else { last.elapsed().as_secs_f32() };
        last = Instant::now();
        smooth += (dt - smooth) * 0.05;
        paces[frames as usize % extras::TIMES] = dt * 1000.0;
        let shown = window.pixels();
        let small = shown.0 == 0 || shown.1 == 0;
        watch.look(&menu, settings.open, small, benchmark.is_some());
        if !small {
            watch.frame(dt, &renderer, &battle, menu.playing);
        }
        let size = if small { (1280, 720) } else { shown };
        if small && early.is_none() && battle.link.as_ref().is_none_or(|l| l.playing()) {
            window.rest();
            if let Lobby::Open(link) = &mut lobby {
                early = link.lobby(&mut menu.table).or(early);
            }
            battle.update(if (settings.open || menu.open() && menu.playing) && !battle.shared() { 0.0 } else { dt });
            battle.events.clear();
            sound.hear(&mut Vec::new(), &battle, &camera, 0.0, false);
            continue;
        }
        mods.watch(&mut screen, menu.page == Page::Settings, dt);
        if let Some(news) = mods.news() {
            notice = (news, if menu.page == Page::Settings { 0.0 } else { 20.0 });
        }
        let mut change: Option<(Setup, Option<link::Link>)> = None;
        if !match &lobby {
            Lobby::Idle => true,
            Lobby::Open(link) => if link.hosting() { menu.hosting() } else { menu.visiting() },
            Lobby::Joining(_) => menu.page == Page::Join,
        } {
            lobby = Lobby::Idle;
        }
        let seed = battle::SEED ^ started.elapsed().as_nanos() as u64;
        let mut fight = early.take();
        match &mut lobby {
            Lobby::Idle => {}
            Lobby::Open(link) => {
                fight = link.lobby(&mut menu.table).or(fight);
                menu.side = link.side as usize;
                menu.pings.clone_from(&link.pings);
                if let Some(trouble) = link.trouble.take() {
                    log::note(&format!("Lobby closed: {trouble}"));
                    menu.return_home();
                    (menu.page, menu.message) = (Page::Join, trouble);
                    lobby = Lobby::Idle;
                } else if choice == Some(Choice::Start) && link.hosting() && menu.table.agreed() && menu.table.opposed() {
                    if link.shared() {
                        link.begin(seed, &menu.table);
                        fight = Some(seed);
                    } else {
                        lobby = Lobby::Idle;
                    }
                }
            }
            Lobby::Joining(answer) => match answer.try_recv() {
                Ok(Ok((line, table, seat))) => {
                    log::note(if line.relayed() { "Joined a lobby through the online service" } else { "Joined a lobby directly" });
                    menu.visit(table.clone(), seat, true);
                    lobby = Lobby::Open(link::Link::guest(line, table, seat, BUILD));
                }
                Ok(Err(e)) => {
                    log::note(&format!("Joining failed: {e}"));
                    menu.message = e;
                    lobby = Lobby::Idle;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(_) => lobby = Lobby::Idle,
            },
        }
        menu.waiting = matches!(lobby, Lobby::Joining(_));
        menu.online = if let Lobby::Open(link) = &lobby { link.door().and_then(net::Door::online) } else { None };
        if let Some(told) = news.as_ref().and_then(|n| n.try_recv().ok()) {
            news = None;
            menu.outdated |= told.is_none();
            newest = told.filter(|t| meet::newer(t, VERSION)).unwrap_or_default();
            if !newest.is_empty() {
                log::note("A newer version is out");
            }
        }
        if menu.page == Page::Join && benchmark.is_none() {
            let search = search.get_or_insert_with(|| net::Search::new(&menu.server));
            search.look(BUILD);
            if menu.silent != search.silent {
                log::note(if search.silent { "The online service doesn't answer" } else { "The online service answers" });
            }
            (menu.silent, menu.outdated) = (search.silent, search.outdated);
            if menu.found != search.found {
                menu.found.clone_from(&search.found);
            }
        } else {
            search = None;
            menu.found.clear();
        }
        if let Some(seed) = fight
            && let Lobby::Open(link) = std::mem::replace(&mut lobby, Lobby::Idle)
        {
            change = Some((Setup { start: menu.start(), watch: menu.watching(), colors: menu.colors(), seed, ..Setup::new(0, GAME) }, Some(link)));
        }
        if battle.link.as_ref().is_some_and(|l| !l.playing())
            && let Some(link) = battle.link.take()
        {
            menu.playing = false;
            menu.visit(link.table.clone(), link.side, !link.hosting());
            menu.shared = link.hosting();
            lobby = Lobby::Open(link);
            change = Some((Setup::backdrop(seed), None));
        }
        let over = battle.trouble().is_some() || battle.won().is_some();
        if over && !told_over && menu.playing {
            log::note(&match battle.trouble() {
                Some(trouble) => format!("Battle stopped: {trouble}"),
                None if battle.winner().is_some() => "Battle over".into(),
                None => "Out of the battle".into(),
            });
            log::note(&battle.report());
        }
        told_over = over;
        input.again &= over && menu.playing;
        menu.pause = "";
        menu.crew.clear();
        menu.linked = battle.shared();
        if let Some(link) = battle.link.as_ref().filter(|l| l.shared()) {
            menu.leading = link.hosting();
            menu.crew.extend((0..table::PLACES).filter_map(|place| {
                let id = link.table.id(place)?;
                let ping = link.pings.iter().find(|p| p.0 == id).map(|p| p.1);
                let color = link.table.seats.get(place).filter(|_| !link.spectates(place)).map(|s| s.color);
                Some(menu::Mate { place, color, name: link.table.title(place), ping, host: id == table::HOST })
            }));
            menu.crew.sort_by_key(|c| (!c.host, c.place != link.side as usize));
        }
        if let Some(link) = battle.link.as_mut().filter(|l| !over && l.shared()) {
            let votes = link.hosting() || !link.spectates(link.side as usize);
            input.pause &= votes;
            if input.pause || choice == Some(Choice::Pause) {
                link.vote();
            }
            menu.pause = match (link.paused(), link.wants(), link.asking()) {
                (true, ..) => "End the pause",
                (_, true, _) => "Stop asking",
                (.., Some(_)) => "Agree to pause",
                _ => "Ask to pause",
            };
            if !votes {
                menu.pause = "";
            }
        }
        if let Some(link) = &mut battle.link {
            if !link.news.is_empty() {
                notice = (link.news.join("\n"), 8.0);
                link.news.clear();
            }
            if input.again && link.shared() && link.trouble.is_none() {
                if link.hosting() && battle.board.over.is_some() {
                    link.regroup();
                }
                input.again = false;
            }
        }
        if battle.link.is_some() {
            wanted = None;
        }
        if input.benchmark && (menu.playing || !matches!(lobby, Lobby::Idle)) {
            input.benchmark = false;
            notice = (format!("The benchmark is in the main menu. Leave the {} first", if menu.playing { "battle" } else { "lobby" }), 6.0);
        }
        if change.is_none() && benchmark.is_none() {
            let next = match choice {
                Some(Choice::Start) => Some(Setup { start: menu.start(), watch: menu.watching(), colors: menu.colors(), ..Setup::new(0, GAME) }),
                Some(Choice::Crowd(n)) => Some(Setup::new(n, GAME)),
                Some(Choice::Restart) => Some(game),
                _ if wanted.is_some() => wanted.map(|n| Setup::new(n, GAME)),
                _ if input.again => Some(game),
                _ => None,
            };
            if let Some(mut setup) = next {
                setup.start.ai[!setup.watch as usize..].iter_mut().filter(|a| **a == Skill::Person).for_each(|a| *a = Skill::Normal);
                change = Some((Setup { seed, ..setup }, None));
            } else if choice == Some(Choice::Leave) {
                (menu.playing, menu.page) = (false, Page::Main);
                log::note("Left the battle");
                change = Some((Setup::backdrop(seed), None));
            }
        }
        if let Some((setup, link)) = change {
            if !setup.waves {
                (menu.playing, menu.page) = (true, Page::Shut);
                log::note(&format!("Battle begins: {:?}, teams {:?}, {} soldiers, seed {:x}, {}", setup.start.ai, setup.start.team, setup.count, setup.seed, link.as_ref().map_or("alone".into(), |l| format!("{} people, place {}, {}", l.table.people(), l.side, if l.hosting() { "host" } else { "guest" }))));
                let s = &setup.start;
                log::note(&format!("Corners {:?}, {} plastic, army limit {}, fog {}, watching {}, waves {}", s.spot, s.plastic, s.most, s.fog, setup.watch, setup.waves));
                game = setup;
                roster = match (&link, &choice) {
                    (Some(link), _) => results::Roster::shared(&link.table, &setup),
                    (_, Some(Choice::Start)) => results::Roster::alone(&menu.nick, menu.table.seats.each_ref().map(|s| s.team), &setup),
                    _ => results::Roster::alone(&menu.nick, again.teams, &setup),
                };
                again.clone_from(&roster);
                talk = Talk { channel: table::TEAM, ..Talk::default() };
                if let Some(link) = &link {
                    let own = if link.watching() { 0 } else { link.side as usize };
                    game.start.ai.swap(0, own);
                    game.start.team.swap(0, own);
                    game.colors.swap(0, own);
                    game.start.spot.swap(0, own);
                    again.teams.swap(0, own);
                }
            }
            scene = setup.stage(&scenes);
            begun += 1;
            command.forget();
            effects.clear(&scene.obstacles);
            battle = Battle::new(setup, scene, battle.version + 1, link);
            camera.home = if battle.based { home(scene, battle.board.spot[battle.side as usize]) } else { START };
            camera.jump(camera.home);
        }
        if (input.benchmark || choice == Some(Choice::Measure) || (o.benchmark && frames == 0)) && benchmark.is_none() {
            lobby = Lobby::Idle;
            let title = format!(
                "Plastic Battalion {VERSION}\n{}\n{}x{}, {} processor threads\n\n",
                renderer.name(), size.0, size.1, std::thread::available_parallelism().map_or(0, |n| n.get())
            );
            benchmark = Some((Benchmark::new(title), renderer.vsync()));
            renderer.set_vsync(false);
            camera.jump(benchmark::VIEW);
            scene = &scenes[0];
            command.forget();
            effects.clear(&scene.obstacles);
            battle = Battle::new(Setup::new(ARMIES[0], SHOW), scene, battle.version + 1, None);
        }
        if chosen.0 != menu.rules {
            chosen = (menu.rules, Instant::now());
        }
        if saved != menu.rules && (chosen.1.elapsed().as_secs_f32() > 0.5 || menu.page != Page::Lobby) {
            saved = menu.rules;
            if let Some(path) = &kept {
                let path = path.join("settings.txt");
                let _ = mods::remember(&path, "plastic", &saved.0.to_string()).and_then(|_| mods::remember(&path, "army", &saved.1.to_string()));
            }
        }
        if let Some(why) = mods::unsaved() {
            log::note(&format!("Settings can't be saved: {}", log::unquote(&why.to_string())));
            notice = (format!("Your settings can't be saved, so changes are lost when you quit: {why}"), 12.0);
        }
        let mut finished = false;
        if let Some((run, ..)) = &mut benchmark {
            match run.frame(dt, renderer.stats.units, renderer.stats.gpu) {
                Step::Run => {}
                Step::Next(n) => battle = Battle::new(Setup::new(n, SHOW), scene, battle.version + 1, None),
                Step::Finished => finished = true,
            }
        } else {
            if menu.playing {
                if command.placing().is_some() && keys.tilts_and_rotates() {
                    input.tilt = input.tilt.min(0.0);
                }
                camera.update(&input, dt.min(0.1));
                if battle.watching {
                    command.watch(&mut input, &mut screen, &mut camera, size);
                } else {
                    command.update(&mut input, &mut screen, &mut camera, size, &mut battle, &scene.obstacles, dt);
                }
            } else {
                camera.jump(o.pose.unwrap_or_else(|| drift(started.elapsed().as_secs_f32())));
            }
        }
        if (finished || stop) && let Some((run, vsync)) = benchmark.take() {
            (menu.playing, menu.page) = (false, Page::Benchmark);
            menu.message.clear();
            if finished {
                menu.message = match std::fs::write(log::beside(benchmark::FILE).unwrap_or(benchmark::FILE.into()), &run.report) {
                    Ok(()) => format!("Saved as {}. To find it: Settings, Open game folder", benchmark::FILE),
                    Err(e) => format!("Could not be saved: {e}"),
                };
                menu.report = run.report;
            }
            renderer.set_vsync(vsync);
            if o.benchmark {
                break;
            }
            scene = Setup::backdrop(seed).stage(&scenes);
            effects.clear(&scene.obstacles);
            battle = Battle::new(Setup::backdrop(seed), scene, battle.version + 1, None);
        }
        let covered = settings.open || menu.open();
        let flow = if (settings.open || menu.open() && menu.playing) && !battle.shared() || battle.paused() { 0.0 } else { dt };
        battle.update(flow);
        for event in std::mem::take(&mut battle.events) {
            effects.take(event, &battle);
        }
        effects.update(flow);
        let ghost = command.ghost(&camera, size.0 as f32 / size.1 as f32, &battle, &scene.obstacles);
        effects.stand(&battle, command.picked_sites(), ghost, command.flash());
        sound.watch(&battle, begun, menu.playing && benchmark.is_none());
        let near = if menu.playing { &camera } else { &ears(started.elapsed().as_secs_f32()) };
        sound.hear(&mut effects.noises, &battle, near, if menu.playing { 1.0 } else { 0.2 }, flow > 0.0 && battle.winner().is_none());
        sound.stage(menu.playing);
        sound.accompany(covered && benchmark.is_none(), menu.playing && benchmark.is_none() && battle.winner().is_none());
        sound.record(dt);
        let alive = [battle.living(0), battle.living(1)];
        notice.1 -= dt;
        let clock = Instant::now();
        screen.clear();
        let values = &mut screen.ui.values;
        values.set("version", format_args!("{VERSION} {}", env!("RULES")));
        values.flag("stats", stats);
        told += dt;
        if stats && told > 0.25 {
            told = 0.0;
            let s = &renderer.stats;
            values.rows("stats", 9 + renderer::PASSES.len());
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
            line("shadows", format_args!("{}", LOOKS[renderer.quality as usize]));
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
        let chats = battle.shared() && battle.trouble().is_none();
        values.rows("help", HELP.len() + chats as usize);
        for (i, (name, key)) in HELP.iter().chain(&[("chat", Deed::Chat)]).enumerate().take(HELP.len() + chats as usize) {
            values.put("help", i, "name", format_args!("{name}"));
            values.put("help", i, "key", format_args!("{}", keys.first(*key)));
        }
        values.set("help.keys", format_args!("{}", keys.first(Deed::Keys)));
        values.set("pause", format_args!("{}", menu.pause));
        values.set("pause.state", format_args!("{}", if matches!(menu.pause, "Agree to pause" | "End the pause") { "on" } else { "" }));
        settings.show(values, &keys);
        menu.show(values, &mods, &keys, settings.open || benchmark.is_some());
        banner.clear();
        if benchmark.is_none() {
            let won = battle.won();
            let press = |to: &str| match keys.first(Deed::Again) {
                "" => format!("Choose a key for Play again to {to}"),
                key => format!("Press {key} to {to}"),
            };
            let army = colors::NAMES[battle.colors[battle.side as usize] as usize];
            let friend = |ask: fn(&link::Link) -> Option<String>| battle.link.as_ref().and_then(ask).unwrap_or_default();
            match battle.trouble() {
                _ if !menu.playing => {}
                _ if won.is_some() => {}
                Some(trouble) => banner.extend([("", trouble.to_string()), ("", press("start again with computers"))]),
                _ if battle.paused() => banner.extend([("big", "Paused".into()), ("", "Any of you can end the pause".into())]),
                _ if menu.pause == "Agree to pause" => banner.push(("", format!("{} wants to pause", friend(|l| l.asking())))),
                _ if menu.pause == "Stop asking" => banner.push(("", "You asked to pause. Waiting for the others to agree".into())),
                _ if !friend(|l| l.late()).is_empty() => banner.push(("", format!("Waiting for {}", friend(|l| l.late())))),
                _ if battle.based && !battle.watching && !battle.board.stands(battle.side) => banner.push(("", "Your base is gone, but your team fights on".into())),
                _ if battle.watching => banner.push(("", "You are spectating".into())),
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
        let clear = menu.playing && !settings.open && !menu.open() && benchmark.is_none();
        values.flag("lost", clear && battle.winner().is_none() && battle.won() == Some(false));
        values.flag("lost.host", battle.shared() && battle.trouble().is_none() && battle.link.as_ref().is_some_and(|l| l.hosting()));
        values.flag("finale", clear && battle.winner().is_some());
        if clear && battle.winner().is_some() {
            roster.show(values, &battle);
        }
        let mut lines = 0;
        if let Some(link) = battle.link.as_ref().filter(|_| clear) {
            let channels = link.channels();
            if !channels.contains(&talk.channel) {
                talk.channel = channels[0];
            }
            let said: Vec<&link::Said> = link.chat.iter().filter(|s| talk.open || !s.name.is_empty() && s.at.elapsed() < FADE).collect();
            let said = if talk.open { &said[..] } else { &said[said.len().saturating_sub(RECENT)..] };
            lines = said.len();
            Menu::talk(values, "talk", said);
            let (name, kind) = menu::CHANNELS[talk.channel as usize];
            values.set("talk.channel", format_args!("{name}"));
            values.set("talk.kind", format_args!("{kind}"));
            values.flag("talk.tab", channels.len() > 1);
            values.set("talk.draft", format_args!("{}", talk.draft));
            if talk.open && (talk.begin || link.heard != talk.heard) {
                screen.ui.show_row("talk", lines.saturating_sub(1));
            }
            talk.heard = link.heard;
        }
        let values = &mut screen.ui.values;
        talk.open &= clear;
        values.flag("talk", lines > 0 || talk.open);
        values.flag("talking", talk.open);
        panel::show(values, &battle, &command, &keys, alive);
        values.set("sound.volume", format_args!("{}", sound.volume));
        values.set("sound.state", format_args!("{}", if sound.off() { "off" } else { "" }));
        let (says, key) = (if sound.off() { "Unmute all" } else { "Mute all" }, keys.first(Deed::Mute));
        values.set("sound.button", format_args!("{says}{}", if key.is_empty() { String::new() } else { format!(" ({key})") }));
        values.flag("silent", sound.off());
        for (state, button, on) in [("music.state", "music.button", sound.music), ("backdrop.state", "backdrop.button", sound.backdrop), ("effects.state", "effects.button", sound.effects)] {
            values.set(state, format_args!("{}", if on { "" } else { "off" }));
            values.set(button, format_args!("{}", if on { "Mute" } else { "Muted" }));
        }
        values.flag("update", !newest.is_empty() || menu.outdated);
        values.set("update.text", format_args!("{}{}", if newest.is_empty() { "Download the latest release to play online" } else { "New version available: " }, meet::release(&newest)));
        values.set("update.version", format_args!("{}", meet::release(&newest)));
        values.rows("graphics", LOOKS.len());
        for (n, name) in LOOKS.iter().enumerate() {
            values.put("graphics", n, "n", format_args!("{n}"));
            values.put("graphics", n, "name", format_args!("{name}"));
            values.put("graphics", n, "state", format_args!("{}", if n as u32 == renderer.quality { "on" } else { "" }));
        }
        values.set("battle.size", format_args!("{}", if battle.based { extras::SIZE } else { game.count }));
        if let Lobby::Open(link) = &lobby {
            Menu::talk(values, "chat", &link.chat.iter().collect::<Vec<_>>());
        }
        screen.lists(&battle, &command);
        let (w, h) = (size.0 as f32, size.1 as f32);
        screen.gather(&battle, pointer.map(|p: [f32; 2]| [p[0] * w, p[1] * h]));
        let scale = (h / 1080.0).min(w / 1700.0).max(0.8f32.min(h / 850.0).max(0.4));
        let lines = if let Lobby::Open(link) = &lobby { link.heard } else { 0 };
        if lines != std::mem::replace(&mut read, lines) && lines > 0 {
            screen.ui.show_row("chat", screen.ui.values.list("chat").map_or(0, |l| l.1.saturating_sub(1)));
        }
        screen.ui.update([w, h], scale, pointer.map(|p: [f32; 2]| [p[0] * w, p[1] * h]), down);
        if std::mem::take(&mut chat_again) {
            screen.ui.begin_in("words");
        }
        if std::mem::take(&mut talk.begin) {
            screen.ui.begin_in("speech");
        }
        let choosing = menu.page == Page::Settings;
        if stats && !choosing {
            screen.graph(&paces, (frames as usize + 1) % extras::TIMES);
        }
        if benchmark.is_none() {
            screen.table(size, &camera);
            if battle.based && !battle.waves {
                screen.health(size, &battle, &camera);
                screen.bars(size, &battle, &command, &camera);
                if !covered {
                    screen.map(&battle, &camera);
                    screen.squad();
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
        let mut capture = missed.take();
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
        if let Some(folder) = &o.film
            && frames < o.frames
        {
            capture = Some(format!("{folder}/{frames:05}.png"));
        }
        let time = if o.film.is_some() { frames as f32 * FILM } else { started.elapsed().as_secs_f32() };
        log::doing("drawing");
        let drawn = if small { Ok(false) } else { renderer.draw(size, &scene, &battle, &effects, &camera, command.marker(), &screen, time, capture.as_deref()) };
        match drawn {
            Ok(true) if frames < 9 => log::note("First picture drawn"),
            Ok(true) => {}
            Ok(false) => missed = capture,
            Err(trouble) => {
                missed = capture;
                if rescued.elapsed().as_secs() > 20 {
                    rescues = 0;
                }
                rescues += 1;
                log::note(&format!("Graphics trouble {rescues}: {trouble}"));
                if rescues > RESCUES {
                    return Err(trouble);
                }
                let quality = if rescues > 1 { 0 } else { renderer.quality };
                let vsync = renderer.vsync();
                drop(renderer);
                renderer = rescue(&window, screen.ui.font(), vsync, quality)?;
                rescued = Instant::now();
                mods.wear(&mut screen);
                mods.news();
                notice = ("The graphics driver had a problem, so the graphics were started again".into(), 10.0);
            }
        }
        if let Some(e) = renderer.unsaved.take() {
            if o.capture.is_some() && frames >= o.frames {
                return Err(e);
            }
            log::note(&format!("The screenshot could not be saved: {}", log::unquote(&e)));
            notice = (format!("The screenshot could not be saved: {e}"), 6.0);
        }
        if o.capture.is_some() && frames >= o.frames && missed.is_none() {
            break;
        }
        if let Some(path) = &o.bench {
            if frames > 60 {
                times.push(dt * 1000.0);
            }
            if times.iter().sum::<f32>() > 8000.0 {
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
    let only = match only::claim() {
        only::Claim::Mine(only) => only,
        only::Claim::Shown => return,
        only::Claim::Stuck => return window::alert("Plastic Battalion is already open, but it isn't answering.\n\nClose it first, then open it again."),
    };
    if let Err(message) = run(only) {
        eprintln!("{message}");
        log::note(&format!("STOPPED: {message}"));
        log::alert(&message);
        std::process::exit(1);
    }
    log::end();
}
