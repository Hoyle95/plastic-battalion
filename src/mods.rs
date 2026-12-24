use crate::keys::{Deed, Keys, keep};
use crate::panel::{ACTIONS, ICONS, LAYOUT, LETTERS, STYLE, Screen};
use sdl3_sys::everything::SDL_OpenURL;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;
use ui::Values;
use ui::picture::{HEAVIEST, MOST as MOST_PICTURES};

const DEEPEST: usize = 3;
const TRIES: usize = 10;
const MOST: usize = 200;
const BIGGEST: u64 = 512 * 1024;
const PARTS: [&str; 2] = ["screen.html", "screen.css"];

const EXTRAS: &str = include_str!("../assets/ui/extras.html");
const EXTRAS_STYLE: &str = include_str!("../assets/ui/extras.css");

const GUIDE: &str = "<!-- Ready-made parts for your own layout: copy the ones you want into your screen.html, and extras.css into your screen.css.
     Drawings on the table: places are in centimetres from its middle, across and down.
     Portraits: frame counts from 0, left to right, then down.
     Boxes to type in: one with a name keeps what is typed, and {field.its-name} shows it anywhere. -->

";

type Stamp = Option<(SystemTime, u64)>;

struct Mod {
    folder: String,
    name: String,
    detail: String,
}

#[derive(Default)]
pub struct Mods {
    place: Option<PathBuf>,
    list: Vec<Mod>,
    chosen: String,
    stamps: Option<[Stamp; 2]>,
    lines: usize,
    clock: f32,
    pictures: u64,
    tries: usize,
    message: String,
    problems: Vec<String>,
    fresh: bool,
}

fn stamp(path: &Path) -> Stamp {
    let about = std::fs::metadata(path).ok()?;
    Some((about.modified().ok()?, about.len()))
}

fn plain_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}

fn pictures(folder: &Path, under: &str, deep: usize, left: &mut usize, out: &mut Vec<(String, PathBuf, Stamp)>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if *left == 0 {
            return;
        }
        *left -= 1;
        let (Some(name), Ok(kind)) = (entry.file_name().to_str().map(str::to_string), entry.file_type()) else { continue };
        if name.starts_with('.') {
            continue;
        }
        if kind.is_dir() && deep < DEEPEST && !(deep == 0 && name.eq_ignore_ascii_case("examples")) {
            pictures(&entry.path(), &format!("{under}{name}/"), deep + 1, left, out);
        } else if kind.is_file() && Path::new(&name).extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
            let stamp = entry.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len())));
            out.push((format!("{under}{name}"), entry.path(), stamp));
        }
    }
}

fn gallery(folder: &Path) -> (Vec<(String, PathBuf, Stamp)>, u64) {
    let mut out = Vec::new();
    pictures(folder, "", 0, &mut 2000, &mut out);
    out.sort();
    let mut mark = std::hash::DefaultHasher::new();
    out.iter().for_each(|p| (&p.0, &p.2).hash(&mut mark));
    (out, mark.finish())
}

fn short(text: &str, most: usize) -> String {
    if text.chars().count() <= most { text.to_string() } else { text.chars().take(most - 3).collect::<String>().trim_end().to_string() + "..." }
}

pub fn setting<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let lines = text.trim_start_matches('\u{feff}').lines();
    lines.filter_map(|l| l.split_once('=')).find(|(n, _)| n.trim() == name).map(|(_, v)| v.trim()).filter(|v| !v.is_empty())
}

static UNSAVED: Mutex<Option<String>> = Mutex::new(None);

pub fn unsaved() -> Option<String> {
    UNSAVED.lock().unwrap().take()
}

pub fn remember(path: &Path, name: &str, value: &str) -> std::io::Result<()> {
    write(path, name, value).inspect_err(|e| *UNSAVED.lock().unwrap() = Some(e.to_string()))
}

fn write(path: &Path, name: &str, value: &str) -> std::io::Result<()> {
    let old = small(path)?.unwrap_or_default();
    let mut lines: Vec<&str> = old.lines().filter(|l| l.split_once('=').is_none_or(|(n, _)| n.trim() != name)).collect();
    let new = format!("{name} = {value}");
    lines.push(&new);
    keep(path, &(lines.join("\n") + "\n"))
}

pub fn small(path: &Path) -> std::io::Result<Option<String>> {
    match std::fs::metadata(path) {
        Ok(about) if about.len() > BIGGEST => Err(std::io::Error::other("it is over 512 KB")),
        Ok(_) => std::fs::read(path).map(|b| Some(String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn visit(address: &str) -> bool {
    let link = std::ffi::CString::new(address).unwrap_or_default();
    unsafe { SDL_OpenURL(link.as_ptr()) }
}

impl Mods {
    pub fn load(place: Option<PathBuf>, screen: &mut Screen) -> Mods {
        let mut mods = Mods { place, ..Default::default() };
        mods.scan();
        let saved = mods.place.as_ref().and_then(|p| small(&p.join("settings.txt")).ok().flatten());
        if let Some(name) = saved.as_deref().and_then(|t| setting(t, "mod")) {
            if mods.list.iter().any(|m| m.folder == name) {
                mods.chosen = name.to_string();
                mods.wear(screen);
            } else {
                mods.problems = vec![format!("The mod \"{}\" is not in the mods folder any more", short(name, 40))];
                mods.fresh = true;
            }
        }
        mods
    }

    fn folder(&self) -> Option<PathBuf> {
        self.place.as_ref().map(|p| p.join("mods"))
    }

    fn scan(&mut self) {
        self.list.clear();
        let Some(folder) = self.folder() else { return };
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten().take(MOST) {
            let path = entry.path();
            let Some(folder) = entry.file_name().to_str().map(str::to_string) else { continue };
            if !path.is_dir() || folder.starts_with('.') || folder.trim() != folder {
                continue;
            }
            let text = small(&path.join("mod.txt")).ok().flatten().unwrap_or_default();
            let mut detail = setting(&text, "about").unwrap_or("").to_string();
            if let Some(by) = setting(&text, "by") {
                detail = format!("By {}{}{detail}", short(by, 24), if detail.is_empty() { "" } else { ". " });
            }
            self.list.push(Mod { name: short(setting(&text, "name").unwrap_or(&folder), 34), detail: short(&detail, 76), folder });
        }
        self.list.sort_by_key(|m| m.name.to_lowercase());
    }

    pub fn wear(&mut self, screen: &mut Screen) {
        self.problems.clear();
        self.fresh = true;
        let folder = self.folder().filter(|_| !self.chosen.is_empty()).map(|f| f.join(&self.chosen));
        let Some(folder) = folder else {
            (self.stamps, self.lines) = (None, 0);
            screen.wear(None, None, &[]);
            return;
        };
        let mut stamps = PARTS.map(|p| stamp(&folder.join(p)));
        let mut texts = [None, None];
        for (i, part) in PARTS.iter().enumerate() {
            let path = folder.join(part);
            if stamps[i].is_some() && !plain_file(&path) {
                self.problems.push(format!("{part} is a link to somewhere else, so it was left out"));
                continue;
            }
            match small(&path) {
                Ok(text) => texts[i] = text,
                Err(e) => {
                    self.problems.push(format!("{part} could not be read: {e}"));
                    if stamps[i].is_some_and(|s| s.1 <= BIGGEST) {
                        stamps[i] = Some((SystemTime::UNIX_EPOCH, 0));
                    }
                }
            }
        }
        let (found, mark) = gallery(&folder);
        self.pictures = mark;
        let mut art = Vec::new();
        let mut locked = false;
        for (n, (name, path, stamp)) in found.iter().enumerate() {
            if n >= MOST_PICTURES {
                self.problems.push(format!("This mod has {} pictures. Only the first {MOST_PICTURES} are used", found.len()));
                break;
            }
            if stamp.is_some_and(|s| s.1 > HEAVIEST) {
                self.problems.push(format!("{name} is over {} MB", HEAVIEST >> 20));
                continue;
            }
            match std::fs::read(path) {
                Ok(data) => art.push((name.clone(), data)),
                Err(e) => {
                    self.problems.push(format!("{name} could not be read: {e}"));
                    locked = true;
                }
            }
        }
        self.tries = if locked { self.tries + 1 } else { 0 };
        if locked && self.tries < TRIES {
            self.pictures = !mark;
        }
        if self.problems.is_empty() && texts == [None, None] && art.is_empty() {
            self.problems.push("This mod has no screen.html, screen.css or pictures in it".into());
        }
        self.stamps = Some(stamps);
        self.lines = texts[0].as_ref().map_or(0, |t| t.matches('\n').count() + 1);
        self.problems.extend(screen.wear(texts[0].as_deref(), texts[1].as_deref(), &art));
    }

    fn save(&mut self) {
        let Some(place) = &self.place else { return };
        if let Err(e) = remember(&place.join("settings.txt"), "mod", &self.chosen) {
            self.message = format!("Your choice could not be saved: {e}");
        }
    }

    pub fn pick(&mut self, number: usize, screen: &mut Screen) {
        self.message.clear();
        self.chosen = match number {
            0 => String::new(),
            n => match self.list.get(n - 1) {
                Some(m) => m.folder.clone(),
                None => return,
            },
        };
        self.wear(screen);
        self.save();
    }

    pub fn find(&self, screen: &mut Screen) {
        screen.ui.show_row("mods", self.list.iter().position(|m| m.folder == self.chosen).map_or(0, |n| n + 1));
    }

    pub fn worn(&self) -> bool {
        !self.chosen.is_empty()
    }

    pub fn create(&mut self, screen: &mut Screen) {
        self.message.clear();
        let Some(folder) = self.folder() else {
            self.message = "There is nowhere to keep mods on this computer".into();
            return;
        };
        let name = (1..).map(|n| if n == 1 { "My look".to_string() } else { format!("My look {n}") }).find(|n| !folder.join(n).exists()).unwrap_or_default();
        match starter(&folder.join(&name), &name) {
            Ok(()) => {
                self.scan();
                let at = self.list.iter().position(|m| m.folder == name).map_or(0, |n| n + 1);
                self.pick(at, screen);
                self.find(screen);
                self.message = format!("Made \"{name}\". Change its screen.css, save, and watch the game");
            }
            Err(e) => self.message = format!("The mod could not be made: {e}"),
        }
    }

    pub fn show_game(&mut self) {
        self.message.clear();
        if let Some(mods) = self.folder() {
            let _ = std::fs::create_dir_all(mods);
        }
        let Some(folder) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) else { return };
        if !visit(&address(&folder.to_string_lossy())) {
            self.message = format!("The game is in {}", folder.display());
        }
    }

    pub fn watch(&mut self, screen: &mut Screen, looking: bool, dt: f32) {
        self.clock += dt;
        if self.clock < 0.5 {
            return;
        }
        self.clock = 0.0;
        if looking {
            self.scan();
        }
        let (Some(old), Some(folder)) = (self.stamps, self.folder()) else { return };
        let folder = folder.join(&self.chosen);
        if PARTS.map(|p| stamp(&folder.join(p))) != old || gallery(&folder).1 != self.pictures {
            self.message.clear();
            self.wear(screen);
        }
        for lost in screen.ui.missing.iter().filter(|m| m.line <= self.lines) {
            let says = format!("screen.html, line {}: {}", lost.line, lost.says);
            if !self.problems.contains(&says) {
                self.problems.push(says);
                self.fresh = true;
            }
        }
    }

    pub fn count(&self) -> usize {
        self.list.len()
    }

    pub fn news(&mut self) -> Option<String> {
        std::mem::take(&mut self.fresh).then(|| self.problems.iter().take(8).map(|p| short(p, 110)).collect::<Vec<_>>().join("\n"))
    }

    pub fn show(&self, values: &mut Values, keys: &Keys, open: bool) {
        values.flag("settings", open);
        if !open {
            values.rows("mods", 0);
            values.rows("mods.problems", 0);
            return;
        }
        let own = ("Default", "The screen the game comes with", "");
        let all = std::iter::once(own).chain(self.list.iter().map(|m| (m.name.as_str(), m.detail.as_str(), m.folder.as_str())));
        values.rows("mods", self.list.len() + 1);
        for (row, (name, detail, folder)) in all.enumerate() {
            values.put("mods", row, "n", format_args!("{row}"));
            values.put("mods", row, "name", format_args!("{name}"));
            values.put("mods", row, "detail", format_args!("{detail}"));
            values.put("mods", row, "state", format_args!("{}", if folder == self.chosen { "on" } else { "" }));
            values.put("mods", row, "used", format_args!("{}", if folder == self.chosen { "yes" } else { "" }));
        }
        let count = self.problems.len().min(3);
        values.rows("mods.problems", count);
        for (i, text) in self.problems.iter().take(count).enumerate() {
            values.put("mods.problems", i, "text", format_args!("{}", short(text, 84)));
        }
        let key = keys.first(Deed::Plain);
        match (self.message.is_empty(), key) {
            (false, _) => values.set("mods.message", format_args!("{}", self.message)),
            (true, "") => values.set("mods.message", format_args!("Click one to use it. Put a mod in the mods folder and it shows up here")),
            (true, key) => values.set("mods.message", format_args!("Click one to use it. Mods put in the mods folder show up here. {key} brings back the default")),
        }
    }
}

fn address(path: &str) -> String {
    let mut out = String::from(if path.starts_with('/') { "file://" } else { "file:///" });
    for b in path.replace('\\', "/").bytes() {
        if b.is_ascii_alphanumeric() || b"/:-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

fn starter(folder: &Path, name: &str) -> std::io::Result<()> {
    let colors = STYLE.find('}').map_or("", |end| &STYLE[..=end]);
    let style = format!(
        "/* The colours of the game. Change one, save this file, and the game follows straight away.\n   Anything else you write here goes on top of the built-in style. The whole of it is in the examples folder.\n   To move things about, copy screen.html out of the examples folder to here, and change that too. */\n\n{colors}\n"
    );
    std::fs::create_dir_all(folder.join("examples"))?;
    std::fs::write(folder.join("mod.txt"), format!("name = {name}\nby = \nabout = \n"))?;
    std::fs::write(folder.join("screen.css"), style)?;
    std::fs::write(folder.join("examples").join("screen.html"), LAYOUT)?;
    let examples = folder.join("examples");
    std::fs::write(examples.join("screen.css"), STYLE)?;
    std::fs::write(examples.join("extras.html"), format!("{GUIDE}{EXTRAS}"))?;
    std::fs::write(examples.join("extras.css"), EXTRAS_STYLE)?;
    std::fs::write(examples.join("icons.png"), ICONS)?;
    std::fs::write(examples.join("actions.png"), ACTIONS)?;
    std::fs::write(examples.join("pixel.png"), LETTERS)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Place(PathBuf);

    impl Place {
        fn new(name: &str) -> Place {
            let path = std::env::temp_dir().join(format!("plastic-battalion-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(path.join("mods")).unwrap();
            Place(path)
        }

        fn put(&self, folder: &str, file: &str, text: &str) {
            let folder = self.0.join("mods").join(folder);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(file), text).unwrap();
        }

        fn load(&self, screen: &mut Screen) -> Mods {
            Mods::load(Some(self.0.clone()), screen)
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_new_mod_works_and_is_remembered() {
        let place = Place::new("new");
        let mut screen = Screen::new().unwrap();
        let mut mods = place.load(&mut screen);
        mods.create(&mut screen);
        mods.create(&mut screen);
        assert_eq!(mods.problems, Vec::<String>::new());
        assert_eq!((mods.list.len(), mods.chosen.as_str()), (2, "My look 2"));
        assert_eq!(place.load(&mut screen).chosen, "My look 2");
        mods.pick(0, &mut screen);
        assert!(!place.load(&mut screen).worn());
    }

    #[test]
    fn a_style_goes_on_top_and_follows_the_file() {
        let place = Place::new("style");
        place.put("Red", "mod.txt", "name = Very red\nby = Someone\nabout = All red");
        place.put("Red", "screen.css", ":root { --good: #ff0000; }");
        let mut screen = Screen::new().unwrap();
        let usual = screen.ui.color("--good");
        let mut mods = place.load(&mut screen);
        assert_eq!((mods.list[0].name.as_str(), mods.list[0].detail.as_str()), ("Very red", "By Someone. All red"));
        mods.pick(1, &mut screen);
        assert_ne!(screen.ui.color("--good"), usual);
        place.put("Red", "screen.css", ":root { --bad: #00ff00; }");
        mods.watch(&mut screen, true, 1.0);
        assert_eq!(screen.ui.color("--good"), usual);
        assert_eq!(mods.problems, Vec::<String>::new());
    }

    #[test]
    fn mistakes_name_their_own_file_and_line() {
        let place = Place::new("mistakes");
        place.put("Bad", "screen.html", "<div>\n<b>oh no</div>");
        place.put("Bad", "screen.css", "div {\n flot: left;\n}");
        let mut screen = Screen::new().unwrap();
        let mut mods = place.load(&mut screen);
        mods.pick(1, &mut screen);
        assert_eq!(mods.problems.len(), 2, "{:?}", mods.problems);
        assert!(mods.problems[0].starts_with("screen.html, line 2: "), "{:?}", mods.problems);
        assert!(mods.problems[1].starts_with("screen.css, line 2: "), "{:?}", mods.problems);
        place.put("Bad", "screen.html", "<div>\n\n{nothing}</div>");
        place.put("Bad", "screen.css", "");
        mods.watch(&mut screen, false, 1.0);
        assert_eq!(mods.problems, Vec::<String>::new());
        screen.ui.update([800.0, 600.0], 1.0, None, false);
        mods.watch(&mut screen, false, 1.0);
        assert!(mods.problems[0].starts_with("screen.html, line 1: "), "{:?}", mods.problems);
    }

    #[test]
    fn only_folders_in_the_list_can_be_chosen() {
        let place = Place::new("outside");
        std::fs::create_dir_all(place.0.join("secret")).unwrap();
        std::fs::write(place.0.join("settings.txt"), "mod = ../secret").unwrap();
        let mut screen = Screen::new().unwrap();
        let mut mods = place.load(&mut screen);
        assert!(!mods.worn());
        assert!(mods.news().is_some());
        mods.pick(99, &mut screen);
        assert!(!mods.worn());
    }

    #[test]
    fn settings_keep_each_other() {
        let place = Place::new("settings");
        let path = place.0.join("settings.txt");
        for (name, value) in [("mod", "Red"), ("volume", "40"), ("mod", ""), ("volume", "60"), ("mod", "Blue")] {
            remember(&path, name, value).unwrap();
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "volume = 60\nmod = Blue\n");
        assert_eq!(setting(&text, "volume"), Some("60"));
    }

    #[test]
    fn a_layout_can_not_take_the_menu_away() {
        let place = Place::new("layout");
        place.put("Empty", "screen.html", "<div></div>");
        let mut screen = Screen::new().unwrap();
        let mut mods = place.load(&mut screen);
        mods.pick(1, &mut screen);
        let menu = crate::menu::Menu::new(true);
        menu.show(&mut screen.ui.values, &mods, &Keys::usual(), false);
        screen.ui.values.flag("keys", false);
        screen.ui.update([1600.0, 900.0], 1.0, None, false);
        assert!(screen.ui.place("menu").is_some());
    }

    fn open(mods: &Mods, screen: &mut Screen) {
        screen.ui.values.flag("keys", false);
        screen.ui.values.flag("menu", false);
        for name in ["volume", "state", "button"] {
            screen.ui.values.set(&format!("sound.{name}"), format_args!("50"));
        }
        mods.show(&mut screen.ui.values, &Keys::usual(), true);
        screen.ui.update([1600.0, 900.0], 1.0, None, false);
    }

    #[test]
    fn no_mod_can_hide_or_change_the_settings() {
        let place = Place::new("guard");
        let bad = "screen, div, button, .shade, #settings, #list { display: none; opacity: 0; width: 1px; height: 1px; color: #00000000; pointer-events: none; font-size: 90px; padding: 300px; }\n:root { --face: #00000000; --ink: #00000000; }";
        place.put("A bad one", "screen.css", bad);
        let many = "<div repeat='mods'>".to_string() + &"<div class='z'></div>".repeat(4000) + "</div><div id='settings'></div><canvas over='table'></canvas>";
        place.put("A big one", "screen.html", &many);
        place.put("A big one", "screen.css", ".z { width: 5px; height: 5px; background: #ff0000; } .shade { background: #ff0000; }");
        let mut screen = Screen::new().unwrap();
        let mut mods = place.load(&mut screen);
        open(&mods, &mut screen);
        let (at, all) = (screen.ui.place("settings").unwrap(), screen.ui.quads.clone());
        for n in [1, 2] {
            mods.pick(n, &mut screen);
            open(&mods, &mut screen);
            assert_eq!(screen.ui.place("list").unwrap()[2], at[2] - 40.0);
            assert!(screen.ui.quads.len() < 6000);
            let wall = all.iter().find(|q| q.size == [1600.0, 900.0]).unwrap();
            assert!(screen.ui.quads.iter().any(|q| q.size == wall.size && q.back == wall.back));
            let [x, y, w, _] = screen.ui.place("list").unwrap();
            assert_eq!(screen.ui.hit([x + w * 0.5, y + 30.0]), ui::Hit::Action("mods:pick 0"));
        }
        mods.pick(0, &mut screen);
        assert!(!mods.worn());
    }

    #[test]
    fn a_mod_dropped_in_shows_up_while_the_settings_are_open() {
        let place = Place::new("dropped");
        let mut screen = Screen::new().unwrap();
        let mut mods = place.load(&mut screen);
        open(&mods, &mut screen);
        assert_eq!(screen.ui.values.list("mods").unwrap().1, 1);
        place.put("New", "screen.css", "");
        mods.watch(&mut screen, true, 1.0);
        open(&mods, &mut screen);
        assert_eq!(screen.ui.values.list("mods").unwrap().1, 2);
    }

    #[test]
    fn choosing_keeps_the_list_where_it_was() {
        let place = Place::new("still");
        (0..30).for_each(|n| place.put(&format!("A{n:02}"), "screen.html", &"<div></div>".repeat(n)));
        let mut screen = Screen::new().unwrap();
        let mut mods = place.load(&mut screen);
        open(&mods, &mut screen);
        let [x, y, w, h] = screen.ui.place("list").unwrap();
        let at = [x + w * 0.5, y + h * 0.5 + 12.0];
        (0..5).for_each(|_| assert!(screen.ui.wheel(at, [0.0, -1.0])));
        open(&mods, &mut screen);
        let ui::Hit::Action(name) = screen.ui.hit(at) else { panic!() };
        let name = name.to_string();
        assert_ne!(name, "mods:pick 0");
        mods.pick(name[10..].parse().unwrap(), &mut screen);
        open(&mods, &mut screen);
        assert_eq!(screen.ui.hit(at), ui::Hit::Action(&name));
    }

    fn picture(place: &Place, name: &str, data: &[u8]) {
        let path = place.0.join("mods").join("Art").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }

    #[test]
    fn pictures_come_with_a_mod_and_follow_the_file() {
        let place = Place::new("pictures");
        place.put("Art", "screen.html", "<img id='a' src='units/tank.png'/><img id='b' src='examples/no.png'/>");
        place.put("Art", "screen.css", "@font-face { font-family: own; src: url(units/tank.png); sprite-cell: 6px 8px; }\n#a { font-family: own; }");
        picture(&place, "units/tank.png", LETTERS);
        picture(&place, "examples/no.png", LETTERS);
        let mut screen = Screen::new().unwrap();
        let mut mods = place.load(&mut screen);
        mods.pick(1, &mut screen);
        assert_eq!(mods.problems, Vec::<String>::new());
        screen.ui.update([1600.0, 900.0], 1.0, None, false);
        assert_eq!(screen.ui.place("a").unwrap()[2..], [96.0, 32.0]);
        mods.watch(&mut screen, false, 1.0);
        assert_eq!(mods.problems, ["screen.html, line 1: there is no picture called \"examples/no.png\""]);
        assert!(screen.ui.atlas().is_some());
        mods.watch(&mut screen, false, 1.0);
        assert!(screen.ui.atlas().is_none());
        picture(&place, "units/tank.png", ICONS);
        mods.watch(&mut screen, false, 1.0);
        assert!(screen.ui.atlas().is_some());
        screen.ui.update([1600.0, 900.0], 1.0, None, false);
        assert_eq!(screen.ui.place("a").unwrap()[2..], [128.0, 96.0]);
        picture(&place, "units/tank.png", b"not a picture");
        mods.watch(&mut screen, false, 1.0);
        assert!(mods.problems[0].starts_with("units/tank.png: "), "{:?}", mods.problems);
        assert!(mods.problems.iter().any(|p| p.starts_with("screen.css, line 1: ")), "{:?}", mods.problems);
        screen.ui.update([1600.0, 900.0], 1.0, None, false);
        mods.pick(0, &mut screen);
        assert_eq!(mods.problems, Vec::<String>::new());
    }

    #[test]
    fn the_ready_made_parts_have_no_mistakes() {
        let place = Place::new("extras");
        place.put("Parts", "screen.html", &format!("{LAYOUT}{GUIDE}{EXTRAS}"));
        place.put("Parts", "screen.css", EXTRAS_STYLE);
        let mut screen = Screen::new().unwrap();
        let mut mods = place.load(&mut screen);
        mods.pick(1, &mut screen);
        assert_eq!(mods.problems, Vec::<String>::new());
        assert!(["chosen", "bases", "piles"].iter().all(|n| screen.ui.uses(n)));
        let mut plain = Screen::new().unwrap();
        plain.wear(None, None, &[]);
        assert!(!plain.ui.uses("bases"));
    }

    #[test]
    fn the_newest_mod_is_scrolled_into_sight() {
        let place = Place::new("many");
        (0..30).for_each(|n| place.put(&format!("A{n:02}"), "screen.css", ""));
        let mut screen = Screen::new().unwrap();
        let mut mods = place.load(&mut screen);
        mods.create(&mut screen);
        open(&mods, &mut screen);
        let [x, y, w, h] = screen.ui.place("list").unwrap();
        assert_eq!(screen.ui.hit([x + w * 0.5, y + h - 20.0]), ui::Hit::Action("mods:pick 31"));
    }

    #[test]
    fn folders_open_as_links() {
        assert_eq!(address("C:\\A b\\mods"), "file:///C:/A%20b/mods");
        assert_eq!(address("/home/a#b"), "file:///home/a%23b");
    }
}
