use sdl3_sys::everything::*;
use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};

pub const SLOTS: usize = 2;
pub const TABS: [&str; 4] = ["Camera", "Army", "Base", "Game"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Up,
    Down,
    Left,
    Right,
    TurnLeft,
    TurnRight,
    TiltUp,
    TiltDown,
    Home,
    Everyone,
    Halt,
    Assault,
    Group(usize),
    Build(usize),
    Train(usize),
    Mute,
    Louder,
    Quieter,
    Undo,
    Rotate,
    Upgrade,
    Out,
    Melt,
    Duty(usize),
    Call(usize),
    Again,
    Chat,
    Pause,
    Keys,
    Stats,
    Vsync,
    Benchmark,
    Full,
    Screenshot,
    Hide,
    Plain,
}

pub struct Entry {
    pub deed: Deed,
    pub name: &'static str,
    pub label: &'static str,
    pub tab: usize,
    usual: &'static str,
}

const fn entry(deed: Deed, name: &'static str, label: &'static str, tab: usize, usual: &'static str) -> Entry {
    Entry { deed, name, label, tab, usual }
}

pub const COUNT: usize = 59;
pub const ENTRIES: [Entry; COUNT] = [
    entry(Deed::Up, "camera:up", "Move up", 0, "W, Up"),
    entry(Deed::Down, "camera:down", "Move down", 0, "S, Down"),
    entry(Deed::Left, "camera:left", "Move left", 0, "A, Left"),
    entry(Deed::Right, "camera:right", "Move right", 0, "D, Right"),
    entry(Deed::TurnLeft, "camera:turn-left", "Turn left", 0, "Q"),
    entry(Deed::TurnRight, "camera:turn-right", "Turn right", 0, "E"),
    entry(Deed::TiltUp, "camera:above", "Look from above", 0, "R"),
    entry(Deed::TiltDown, "camera:side", "Look from the side", 0, "F"),
    entry(Deed::Home, "camera:home", "Back to the start", 0, "Home"),
    entry(Deed::Everyone, "army:everyone", "Choose the whole army", 1, "Ctrl+A"),
    entry(Deed::Halt, "army:stop", "Stop", 1, "H"),
    entry(Deed::Assault, "army:attack-move", "Attack move", 1, "Tab"),
    entry(Deed::Group(0), "group:1", "Group 1", 1, "1"),
    entry(Deed::Group(1), "group:2", "Group 2", 1, "2"),
    entry(Deed::Group(2), "group:3", "Group 3", 1, "3"),
    entry(Deed::Group(3), "group:4", "Group 4", 1, "4"),
    entry(Deed::Group(4), "group:5", "Group 5", 1, "5"),
    entry(Deed::Group(5), "group:6", "Group 6", 1, "6"),
    entry(Deed::Group(6), "group:7", "Group 7", 1, "7"),
    entry(Deed::Group(7), "group:8", "Group 8", 1, "8"),
    entry(Deed::Group(8), "group:9", "Group 9", 1, "9"),
    entry(Deed::Build(0), "build:barracks", "Build a barracks", 2, "Z"),
    entry(Deed::Build(1), "build:depot", "Build a depot", 2, "X"),
    entry(Deed::Build(2), "build:tower", "Build a tower", 2, "C"),
    entry(Deed::Build(3), "build:headquarters", "Build a headquarters", 2, "V"),
    entry(Deed::Build(4), "build:garage", "Build a garage", 2, "B"),
    entry(Deed::Build(5), "build:bunker", "Build a bunker", 2, "Comma"),
    entry(Deed::Build(6), "build:flak", "Build an anti-air gun", 2, "."),
    entry(Deed::Rotate, "build:rotate", "Rotate a building before you place it", 2, "R"),
    entry(Deed::Upgrade, "upgrade", "Upgrade a building", 2, "J"),
    entry(Deed::Out, "tower:leave", "Soldiers leave the tower or bunker", 2, "Space"),
    entry(Deed::Melt, "melt", "Melt a building down", 2, "Delete"),
    entry(Deed::Duty(0), "truck:collect", "Trucks collect", 2, "N"),
    entry(Deed::Duty(1), "truck:build", "Trucks build", 2, "L"),
    entry(Deed::Train(0), "train", "Make a rifleman, truck or tank", 2, "T"),
    entry(Deed::Train(1), "train:grenadier", "Make a grenadier or armoured car", 2, "Y"),
    entry(Deed::Train(2), "train:bazooka", "Make a bazooka or repair truck", 2, "U"),
    entry(Deed::Train(3), "train:gunner", "Make a machine gunner or helicopter", 2, "I"),
    entry(Deed::Train(4), "train:sniper", "Make a sniper or wind-up bomb", 2, "O"),
    entry(Deed::Train(5), "train:mortar", "Make a mortar", 2, "P"),
    entry(Deed::Train(6), "train:radio", "Make a radio man", 2, "["),
    entry(Deed::Train(7), "train:medic", "Make a medic", 2, "]"),
    entry(Deed::Call(0), "radio:paratroops", "Radio man calls paratroops", 2, ";"),
    entry(Deed::Call(1), "radio:bombs", "Radio man calls a bombing run", 2, "'"),
    entry(Deed::Undo, "cancel", "Cancel one", 2, "G"),
    entry(Deed::Again, "battle:new", "Play again, once it is over", 3, "F5"),
    entry(Deed::Chat, "battle:chat", "Chat", 3, "Return, Keypad Enter"),
    entry(Deed::Pause, "battle:pause", "Ask a friend for a pause", 3, "Pause"),
    entry(Deed::Keys, "screen:keys", "Change keybinds", 3, "K, F1"),
    entry(Deed::Stats, "screen:stats", "Stats", 3, "F3"),
    entry(Deed::Vsync, "screen:vsync", "Vsync", 3, "Ctrl+F2"),
    entry(Deed::Benchmark, "screen:benchmark", "Benchmark", 3, "Ctrl+F3"),
    entry(Deed::Mute, "sound:mute", "Sound on or off", 3, "M"),
    entry(Deed::Louder, "sound:up", "Louder", 3, "="),
    entry(Deed::Quieter, "sound:down", "Quieter", 3, "-"),
    entry(Deed::Full, "screen:full", "Full screen", 3, "F11"),
    entry(Deed::Screenshot, "screen:screenshot", "Screenshot", 3, "F2"),
    entry(Deed::Hide, "screen:hide", "Hide everything on the screen", 3, "Alt+Z"),
    entry(Deed::Plain, "screen:built-in", "Built-in look, no mod", 3, "F4"),
];

const RETIRED: [&str; 6] = ["battle:host", "battle:join", "battle:500", "battle:1000", "battle:2500", "battle:5000"];
const MOVED: [(&str, &str); 5] = [("screen:keys", "K"), ("screen:stats", "F1"), ("screen:vsync", "F2"), ("screen:benchmark", "F3"), ("screen:screenshot", "F12")];

#[derive(Clone, Copy, PartialEq)]
pub struct Bind {
    pub code: SDL_Scancode,
    pub ctrl: bool,
    pub alt: bool,
}

impl std::fmt::Debug for Bind {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.write())
    }
}

fn text(raw: *const std::ffi::c_char) -> String {
    if raw.is_null() { String::new() } else { unsafe { CStr::from_ptr(raw) }.to_string_lossy().into_owned() }
}

impl Bind {
    pub fn usable(code: SDL_Scancode) -> bool {
        let apart = [SDL_SCANCODE_UNKNOWN, SDL_SCANCODE_ESCAPE, SDL_SCANCODE_BACKSPACE];
        !apart.contains(&code) && !(SDL_SCANCODE_LCTRL.0..=SDL_SCANCODE_RGUI.0).contains(&code.0) && !text(unsafe { SDL_GetScancodeName(code) }).is_empty()
    }

    fn read(from: &str) -> Option<Bind> {
        let after = |start: &str| from.get(..start.len()).filter(|s| s.eq_ignore_ascii_case(start)).map(|s| from[s.len()..].trim());
        let (ctrl, alt) = (after("ctrl+"), after("alt+"));
        let name = ctrl.or(alt).unwrap_or(from);
        let (ctrl, alt) = (ctrl.is_some(), alt.is_some());
        let name = CString::new(if name.eq_ignore_ascii_case("comma") { "," } else { name }).ok()?;
        let code = unsafe { SDL_GetScancodeFromName(name.as_ptr()) };
        Self::usable(code).then_some(Bind { code, ctrl, alt })
    }

    fn held(self) -> &'static str {
        if self.ctrl { "Ctrl+" } else if self.alt { "Alt+" } else { "" }
    }

    fn write(self) -> String {
        let name = text(unsafe { SDL_GetScancodeName(self.code) });
        format!("{}{}", self.held(), if name == "," { "Comma" } else { &name })
    }

    fn show(self) -> String {
        let plain = text(unsafe { SDL_GetScancodeName(self.code) });
        let own = text(unsafe { SDL_GetKeyName(SDL_GetKeyFromScancode(self.code, SDL_KMOD_NONE, false)) });
        let name = if own.is_empty() || !own.is_ascii() { plain } else { own };
        format!("{}{}", self.held(), if name == "Return" { "Enter" } else { &name })
    }
}

pub struct Keys {
    binds: [[Option<Bind>; SLOTS]; COUNT],
    shown: [[String; SLOTS]; COUNT],
    clash: [[bool; SLOTS]; COUNT],
    pub warning: String,
    path: Option<PathBuf>,
}

pub fn named(name: &str) -> Option<Deed> {
    ENTRIES.iter().find(|e| e.name == name).map(|e| e.deed)
}

fn index(deed: Deed) -> usize {
    ENTRIES.iter().position(|e| e.deed == deed).unwrap_or(0)
}

fn pair(from: &str, mut bad: impl FnMut(&str)) -> [Option<Bind>; SLOTS] {
    let mut out = [None; SLOTS];
    let mut count = 0;
    for part in from.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match Bind::read(part) {
            None => bad(&format!("\"{part}\" is not a key that can be used")),
            Some(b) if out.contains(&Some(b)) => {}
            Some(_) if count == SLOTS => bad(&format!("only {SLOTS} keys fit, so \"{part}\" was left out")),
            Some(b) => {
                out[count] = Some(b);
                count += 1;
            }
        }
    }
    out
}

impl Keys {
    pub fn usual() -> Keys {
        let mut keys = Keys {
            binds: ENTRIES.each_ref().map(|e| pair(e.usual, |_| {})),
            shown: std::array::from_fn(|_| Default::default()),
            clash: [[false; SLOTS]; COUNT],
            warning: String::new(),
            path: None,
        };
        keys.refresh();
        keys
    }

    pub fn load(path: Option<PathBuf>) -> (Keys, Vec<String>) {
        let mut keys = Keys::usual();
        let mut problems = Vec::new();
        if let Some(path) = &path {
            match crate::mods::small(path) {
                Ok(text) => problems = keys.read(&text.unwrap_or_default()),
                Err(e) => problems.push(format!("keys.txt could not be read: {e}")),
            }
        }
        keys.path = path;
        (keys, problems)
    }

    fn read(&mut self, text: &str) -> Vec<String> {
        let mut problems = Vec::new();
        let older = !text.contains("screen:hide");
        let silent = !text.contains("battle:chat");
        for (n, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut bad = |says: &str| problems.push(format!("keys.txt, line {}: {says}", n + 1));
            let Some((name, list)) = line.split_once('=') else {
                bad("this needs an = between the action and its keys");
                continue;
            };
            let name = name.trim();
            if RETIRED.contains(&name) || older && MOVED.contains(&(name, list.trim())) || silent && (name, list.trim()) == ("battle:new", "Return") {
                continue;
            }
            match named(name) {
                Some(deed) => {
                    let mut wrong = false;
                    let found = pair(list, |says| {
                        wrong = true;
                        bad(says);
                    });
                    if !wrong || found[0].is_some() {
                        self.binds[index(deed)] = found;
                    }
                }
                None => bad(&format!("there is no action called \"{name}\"")),
            }
        }
        self.refresh();
        problems
    }

    fn write(&self) -> String {
        let mut out = String::from("# The keys for Plastic Battalion. Each action can have two, with a comma between them, or none.\n# Letters are named by their place on a US keyboard. Put Ctrl+ or Alt+ in front to hold that as well.\n");
        let mut tab = usize::MAX;
        for (e, binds) in ENTRIES.iter().zip(&self.binds) {
            if e.tab != tab {
                tab = e.tab;
                out += &format!("\n# {}\n", TABS[tab]);
            }
            let list: Vec<String> = binds.iter().flatten().map(|b| b.write()).collect();
            out += format!("{} = {}", e.name, list.join(", ")).trim_end();
            out += "\n";
        }
        out
    }

    pub fn save(&self) -> Result<(), String> {
        let Some(path) = &self.path else { return Ok(()) };
        keep(path, &self.write()).map_err(|e| format!("The keys could not be saved: {e}"))
    }

    pub fn refresh(&mut self) {
        self.warning.clear();
        for i in 0..COUNT {
            for s in 0..SLOTS {
                self.shown[i][s] = self.binds[i][s].map_or(String::new(), Bind::show);
                self.clash[i][s] = false;
            }
        }
        for a in 0..COUNT {
            for b in a + 1..COUNT {
                if (ENTRIES[a].deed, ENTRIES[b].deed) == (Deed::TiltUp, Deed::Rotate) {
                    continue;
                }
                for (s, t) in (0..SLOTS * SLOTS).map(|n| (n / SLOTS, n % SLOTS)) {
                    let (Some(p), Some(q)) = (self.binds[a][s], self.binds[b][t]) else { continue };
                    let saves = |deed: Deed, own: Bind, other: Bind| matches!(deed, Deed::Group(_)) && own.code == other.code && other.ctrl;
                    if p != q && !saves(ENTRIES[a].deed, p, q) && !saves(ENTRIES[b].deed, q, p) {
                        continue;
                    }
                    self.clash[a][s] = true;
                    self.clash[b][t] = true;
                    if self.warning.is_empty() {
                        let key = if p.ctrl { &self.shown[a][s] } else { &self.shown[b][t] };
                        self.warning = if p == q {
                            format!("{key} is used twice, and only \"{}\" gets it, not \"{}\"", ENTRIES[a].label, ENTRIES[b].label)
                        } else {
                            let (group, other) = if q.ctrl { (a, b) } else { (b, a) };
                            format!("{key} is used by \"{}\", so \"{}\" can't be saved with it", ENTRIES[other].label, ENTRIES[group].label)
                        };
                    }
                }
            }
        }
    }

    pub fn find(&self, code: SDL_Scancode, ctrl: bool, alt: bool) -> Option<Deed> {
        let at = |ctrl| self.binds.iter().position(|b| b.contains(&Some(Bind { code, ctrl, alt })));
        at(ctrl).or_else(|| at(false)).map(|n| ENTRIES[n].deed)
    }

    pub fn rotates(&self, code: SDL_Scancode, ctrl: bool, alt: bool) -> bool {
        self.binds[index(Deed::Rotate)].contains(&Some(Bind { code, ctrl, alt }))
    }

    pub fn tilts_and_rotates(&self) -> bool {
        let turns = self.binds[index(Deed::Rotate)];
        self.binds[index(Deed::TiltUp)].iter().any(|b| b.is_some() && turns.contains(b))
    }

    pub fn held(&self, deed: Deed, ctrl: bool, down: impl Fn(SDL_Scancode) -> bool) -> f32 {
        let on = self.binds[index(deed)].iter().flatten().any(|b| !b.alt && down(b.code) && self.find(b.code, ctrl, false) == Some(deed));
        on as i32 as f32
    }

    pub fn set(&mut self, entry: usize, slot: usize, bind: Option<Bind>) {
        let own = &mut self.binds[entry];
        if bind.is_some() {
            own.iter_mut().filter(|b| **b == bind).for_each(|b| *b = None);
        }
        let group = matches!(ENTRIES[entry].deed, Deed::Group(_));
        own[slot] = bind.map(|b| Bind { ctrl: b.ctrl && !group, alt: b.alt && !group, ..b });
        self.refresh();
    }

    pub fn reset(&mut self) {
        self.binds = Keys::usual().binds;
        self.refresh();
    }

    pub fn shown(&self, entry: usize, slot: usize) -> &str {
        &self.shown[entry][slot]
    }

    pub fn clash(&self, entry: usize, slot: usize) -> bool {
        self.clash[entry][slot]
    }

    pub fn troubled(&self, tab: usize) -> bool {
        ENTRIES.iter().zip(&self.clash).any(|(e, c)| e.tab == tab && c.contains(&true))
    }

    pub fn first(&self, deed: Deed) -> &str {
        self.shown[index(deed)].iter().find(|s| !s.is_empty()).map_or("", |s| s)
    }
}

pub fn keep(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let fresh = path.with_extension("tmp");
    std::fs::write(&fresh, text).and_then(|_| std::fs::rename(&fresh, path))
}

pub fn place() -> Option<PathBuf> {
    unsafe {
        let raw = SDL_GetPrefPath(std::ptr::null(), c"Plastic Battalion".as_ptr());
        if raw.is_null() {
            return None;
        }
        let path = text(raw);
        SDL_free(raw.cast());
        Some(PathBuf::from(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(name: &str) -> Bind {
        Bind::read(name).unwrap()
    }

    #[test]
    fn the_usual_keys_do_not_clash() {
        let keys = Keys::usual();
        assert_eq!(keys.warning, "");
        for (e, b) in ENTRIES.iter().zip(&keys.binds) {
            assert_eq!(b.iter().flatten().count(), e.usual.split(',').filter(|p| !p.is_empty()).count(), "{}", e.name);
        }
        for (i, e) in ENTRIES.iter().enumerate() {
            assert!(ENTRIES[..i].iter().all(|o| o.name != e.name && o.deed != e.deed), "{}", e.name);
        }
    }

    #[test]
    fn one_key_can_tilt_and_rotate() {
        let mut keys = Keys::usual();
        assert!(keys.tilts_and_rotates() && keys.rotates(SDL_SCANCODE_R, false, false));
        assert_eq!(keys.find(SDL_SCANCODE_R, false, false), Some(Deed::TiltUp));
        keys.set(index(Deed::Rotate), 0, Some(bind("PageUp")));
        assert!(!keys.tilts_and_rotates() && keys.rotates(SDL_SCANCODE_PAGEUP, false, false) && !keys.rotates(SDL_SCANCODE_R, false, false));
        keys.set(index(Deed::Halt), 0, Some(bind("PageUp")));
        assert!(!keys.warning.is_empty());
    }

    #[test]
    fn a_saved_file_reads_back_the_same() {
        let mut keys = Keys::usual();
        for (n, name) in [",", "=", "-", "#", ";", "Keypad +", "Ctrl+Comma", "Alt+Comma", "Ctrl+Space", "Page Up"].iter().enumerate() {
            let found = Bind::read(name).or_else(|| Bind::read(&name.replace(' ', "")));
            keys.set(n, 1, Some(found.unwrap_or_else(|| panic!("{name}"))));
        }
        keys.set(12, 0, None);
        let mut other = Keys::usual();
        assert_eq!(other.read(&keys.write()), Vec::<String>::new());
        assert_eq!(other.binds, keys.binds);
    }

    #[test]
    fn an_older_file_gets_the_keys_that_moved() {
        let mut keys = Keys::usual();
        assert!(keys.read("screen:stats = F1\nscreen:screenshot = F12\nscreen:vsync = V\nscreen:keys = K").is_empty());
        assert_eq!([Deed::Stats, Deed::Screenshot, Deed::Vsync].map(|d| keys.first(d)), ["F3", "F2", "V"]);
        assert!(keys.read("battle:new = Return").is_empty());
        assert_eq!([Deed::Again, Deed::Chat].map(|d| keys.first(d)), ["F5", "Enter"]);
        assert!(keys.read("screen:hide = Alt+Z\nscreen:stats = F1").is_empty());
        assert_eq!(keys.first(Deed::Stats), "F1");
    }

    #[test]
    fn mistakes_name_their_line_and_change_nothing() {
        let mut keys = Keys::usual();
        let problems = keys.read("# hello\ntrain = N\nbuild:castle = Z\nscreen:stats\narmy:stop = Banana\ncancel = Escape\nbattle:host = Banana\ncamera:up = I, O, P");
        let lines: Vec<&str> = problems.iter().map(|p| p.split(':').next().unwrap()).collect();
        assert_eq!(lines, ["keys.txt, line 3", "keys.txt, line 4", "keys.txt, line 5", "keys.txt, line 6", "keys.txt, line 8"]);
        assert_eq!(keys.first(Deed::Train(0)), "N");
        assert_eq!(keys.first(Deed::Halt), "H");
        assert_eq!(keys.first(Deed::Undo), "G");
        assert_eq!(keys.first(Deed::Up), "I");
    }

    #[test]
    fn junk_never_crashes() {
        let junk = ["=", ",", "Ctrl+", "ctr", "é", "\0", "train", "#", "\n", " ", "Z", "group:1", "\u{feff}", "+"];
        let mut seed = 7usize;
        for _ in 0..2000 {
            let mut text = String::new();
            for _ in 0..12 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                text += junk[(seed >> 33) % junk.len()];
            }
            Keys::usual().read(&text);
        }
    }

    #[test]
    fn ctrl_falls_back_to_the_plain_key() {
        let keys = Keys::usual();
        assert_eq!(keys.find(SDL_SCANCODE_A, true, false), Some(Deed::Everyone));
        assert_eq!(keys.find(SDL_SCANCODE_A, false, false), Some(Deed::Left));
        assert_eq!(keys.find(SDL_SCANCODE_3, true, false), Some(Deed::Group(2)));
        assert_eq!(keys.find(SDL_SCANCODE_Z, false, true), Some(Deed::Hide));
        assert_eq!(keys.find(SDL_SCANCODE_Z, false, false), Some(Deed::Build(0)));
        assert_eq!(keys.find(SDL_SCANCODE_F3, true, false), Some(Deed::Benchmark));
        assert_eq!(keys.find(SDL_SCANCODE_W, false, true), None);
        assert_eq!(keys.held(Deed::Left, true, |c| c == SDL_SCANCODE_A), 0.0);
        assert_eq!(keys.held(Deed::Left, false, |c| c == SDL_SCANCODE_A), 1.0);
        assert_eq!(keys.held(Deed::Left, true, |c| c == SDL_SCANCODE_LEFT), 1.0);
    }

    #[test]
    fn clashes_are_noticed() {
        let mut keys = Keys::usual();
        let (train, stop) = (index(Deed::Train(0)), index(Deed::Halt));
        keys.set(train, 0, Some(bind("H")));
        assert!(keys.clash(train, 0) && keys.clash(stop, 0) && keys.troubled(1) && keys.troubled(2) && !keys.troubled(0));
        assert!(keys.warning.starts_with("H is used twice, and only \"Stop\""), "{}", keys.warning);
        keys.set(train, 0, Some(bind("Ctrl+1")));
        assert_eq!(keys.warning, "Ctrl+1 is used by \"Make a rifleman, truck or tank\", so \"Group 1\" can't be saved with it");
        keys.reset();
        assert_eq!(keys.warning, "");
        keys.set(train, 1, Some(bind("T")));
        assert_eq!(keys.binds[train], [None, Some(bind("T"))]);
        keys.set(index(Deed::Group(0)), 1, Some(bind("Ctrl+M")));
        assert_eq!(keys.binds[index(Deed::Group(0))][1], Some(bind("M")));
    }
}
