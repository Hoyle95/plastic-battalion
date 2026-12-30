use crate::battle::Battle;
use crate::camera::Camera;
use crate::colors::NAMES;
use crate::command::Command;
use crate::keys::{Deed, Keys};
use kit::math::vec3;
use crate::scene::{COPTER, FIXER, MEDIC, RADIO, TRUCK};
use sim::{Duty, FALLEN, HALF_X, HALF_Z, Kind, Make, ONE, SIGHT_X, SIGHT_Z, Site};
use ui::font::Font;
use ui::picture::Store;
use ui::{Hit, Quad, Ui, Values};

pub const MENU: [(Make, &str); 7] = [(Make::Barracks, "build:barracks"), (Make::Depot, "build:depot"), (Make::Tower, "build:tower"), (Make::Quarters, "build:headquarters"), (Make::Garage, "build:garage"), (Make::Bunker, "build:bunker"), (Make::Flak, "build:flak")];
const TRAIN: [&str; 8] = ["train", "train:grenadier", "train:bazooka", "train:gunner", "train:sniper", "train:mortar", "train:radio", "train:medic"];
const CALLS: [&str; 2] = ["radio:paratroops", "radio:bombs"];
pub const MAX_QUADS: usize = 8192;
const MOST_BARS: usize = 2500;
const DIGITS: [u16; 11] = [0b111_101_101_101_111, 0b010_110_010_010_111, 0b111_001_111_100_111, 0b111_001_111_001_111, 0b101_101_111_001_001, 0b111_100_111_001_111, 0b111_100_111_101_111, 0b111_001_001_010_010, 0b111_101_111_101_111, 0b111_101_111_001_111, 0b001_001_010_100_100];
pub const LAYOUT: &str = include_str!("../assets/ui/screen.html");
pub const STYLE: &str = include_str!("../assets/ui/screen.css");
const PICTURES: [(&str, &[u8]); 4] = [("icons.png", ICONS), ("actions.png", ACTIONS), ("pixel.png", LETTERS), ("corners.png", CORNERS)];
const CORNERS: &[u8] = include_bytes!("../assets/ui/corners.png");
pub const ACTIONS: &[u8] = include_bytes!("../assets/ui/actions.png");
pub const ICONS: &[u8] = include_bytes!("../assets/ui/icons.png");
pub const LETTERS: &[u8] = include_bytes!("../assets/ui/pixel.png");
const SETTINGS: &str = include_str!("../assets/ui/settings.html");
const MENUS: &str = concat!(include_str!("../assets/ui/menu.html"), "\n", include_str!("../assets/ui/lobby.html"));
const WRENCH: [&str; 12] = [
    "..kkkkkkkk..",
    ".kkykkkkykk.",
    "kkyykkkkyykk",
    "kkyyykkyyykk",
    "kkkyyyyyykkk",
    "kkkkyyyykkkk",
    "kkkkkyykkkkk",
    "kkkkkyykkkkk",
    "kkkkkyykkkkk",
    "kkkkyyyykkkk",
    ".kkkyyyykkk.",
    "..kkkkkkkk..",
];
const HEIGHTS: [f32; 7] = [13.0, 6.0, 7.5, 11.8, 11.5, 6.4, 6.4];

pub enum Press {
    Table,
    Panel,
    Map([f32; 2]),
}

pub struct Screen {
    pub ui: Ui,
    pub under: Vec<Quad>,
    pub over: Vec<Quad>,
    pub cost: f32,
    pub asked: Vec<(String, String)>,
    squad: Vec<u8>,
}

impl Screen {
    pub fn new() -> Result<Screen, String> {
        let ui = Ui::new(Font::read(include_bytes!("../assets/ui/font.bin")));
        let mut screen = Screen { ui, under: Vec::with_capacity(256), over: Vec::with_capacity(2048), cost: 0.0, asked: Vec::new(), squad: Vec::new() };
        match screen.wear(None, None, &[]).first() {
            Some(problem) => Err(problem.clone()),
            None => Ok(screen),
        }
    }

    pub fn wear(&mut self, layout: Option<&str>, style: Option<&str>, pictures: &[(String, Vec<u8>)]) -> Vec<String> {
        let mut says = Vec::new();
        let mut store = Store::default();
        for (name, data) in PICTURES {
            says.extend(store.add(name, data).err().map(|e| format!("{name}: {e}")));
        }
        for (name, data) in pictures {
            if let Err(e) = store.add(name, data) {
                says.push(format!("{name}: {e}"));
                if says.len() >= 12 {
                    says.push("The other pictures were left out".into());
                    break;
                }
            }
        }
        says.extend(self.ui.dress(store).iter().map(|n| format!("{n}: there is no room left for this picture")));
        let mut body = LAYOUT;
        if let Some(text) = layout {
            let mut small = Vec::new();
            match ui::markup::parse(text, &mut small) {
                Ok(_) => body = text,
                Err(p) => small.push(p),
            }
            says.extend(small.iter().map(|p| format!("screen.html, line {}: {}", p.line, p.says)));
        }
        let looks = format!("{STYLE}\n{}", style.unwrap_or(""));
        let own = STYLE.matches('\n').count() + 1;
        let mut small = Vec::new();
        let sheet = ui::css::parse(&looks, &mut small);
        self.ui.check(&sheet, &mut small);
        says.extend(small.iter().map(|p| match p.line.checked_sub(own) {
            Some(line) if line > 0 => format!("screen.css, line {line}: {}", p.says),
            _ => format!("the built-in screen.css, line {}: {}", p.line, p.says),
        }));
        if let Err(p) = self.ui.load_with(&format!("{body}\n{MENUS}"), &looks, Some((SETTINGS, STYLE))) {
            says.push(format!("the game's menus, line {}: {}", p.line, p.says));
        }
        says
    }

    pub fn press(&mut self, at: [f32; 2], size: (u32, u32)) -> Press {
        match self.ui.hit([at[0] * size.0 as f32, at[1] * size.1 as f32]) {
            Hit::Nothing => Press::Table,
            Hit::Panel | Hit::Action(_) | Hit::Area(..) => Press::Panel,
            Hit::Map([x, y]) => Press::Map([(x * 2.0 - 1.0) * HALF_X as f32, (y * 2.0 - 1.0) * HALF_Z as f32]),
        }
    }

    pub fn quads(&self) -> [&[Quad]; 3] {
        if self.ui.hidden { [&[]; 3] } else { [&self.under, &self.ui.quads, &self.over] }
    }

    pub fn clear(&mut self) {
        self.under.clear();
        self.over.clear();
    }

    pub fn bars(&mut self, size: (u32, u32), battle: &Battle, command: &Command, camera: &Camera) {
        let s = self.ui.scale();
        let [dark, good, bad, work, plastic, white] = ["--dark", "--good", "--bad", "--work", "--plastic", "--view"].map(|n| self.ui.color(n));
        for (n, site) in battle.board.sites.iter().enumerate().filter(|(_, s)| s.alive()) {
            let plan = site.make.plan();
            let picked = command.picked_sites().contains(&(n as u16));
            let building = site.built < plan.ticks;
            let seats = site.make == Make::Bunker && site.ready() && (battle.watching || site.army == battle.side);
            if !picked && !building && !seats && site.health >= site.most() && site.queue == 0 && !site.rising {
                continue;
            }
            let at = site.at.map(|v| v as f32 / ONE as f32);
            let Some(p) = camera.project(vec3(at[0], HEIGHTS[site.make as usize] + match (site.make, site.level) { (_, 0 | 1) => 0.0, (Make::Tower, _) => 2.4, (Make::Barracks, _) => 3.0, _ => 5.0 }, at[1]), size.0 as f32 / size.1 as f32) else { continue };
            let wide = (9.0 / p[2] * size.1 as f32).clamp(40.0 * s, 140.0 * s).round();
            let low = [(p[0] * size.0 as f32 - wide * 0.5).round(), (p[1] * size.1 as f32 - 12.0 * s).round()];
            let (tall, rim) = ((7.0 * s).round(), (2.0 * s).round());
            let mut bar = |row: f32, part: f32, color| {
                let y = low[1] - row * (tall + rim * 2.0);
                let full = [wide + rim * 2.0, tall + rim * 2.0];
                self.under.push(Quad::fill([low[0] - rim, y - rim], full, 0.0, dark));
                self.under.push(Quad::fill([low[0], y], [(wide * part.clamp(0.0, 1.0)).max(1.0), tall], 0.0, color));
            };
            let health = site.health as f32 / site.most() as f32;
            bar(0.0, health, if health > 0.35 { good } else { bad });
            if building {
                bar(1.0, site.built as f32 / plan.ticks as f32, work);
            } else if site.rising {
                bar(1.0, site.extra as f32 / site.price() as f32, work);
            } else if site.queue > 0 && (battle.watching || site.army == battle.side) {
                bar(1.0, site.progress as f32 / site.line[0].ticks() as f32, plastic);
            }
            if seats {
                let dot = (3.0 * s).round().max(1.0);
                let rows = if site.rising || site.queue > 0 { 2.0 } else { 1.0 };
                let signs = [site.crewed().min(9), 10, sim::CREW];
                let (across, down) = (dot * 11.0, dot * 5.0);
                let corner = [(p[0] * size.0 as f32 - across * 0.5).round(), low[1] - rows * (tall + rim * 2.0) - down + tall - dot];
                self.under.push(Quad::fill([corner[0] - dot * 2.0, corner[1] - dot], [across + dot * 4.0, down + dot * 2.0], 0.0, dark));
                for (n, sign) in signs.into_iter().enumerate() {
                    for k in (0..15).filter(|k| DIGITS[sign] >> (14 - k) & 1 == 1) {
                        let at = [corner[0] + (n * 4 + k % 3) as f32 * dot, corner[1] + (k / 3) as f32 * dot];
                        self.under.push(Quad::fill(at, [dot; 2], 0.0, if site.crewed() == 0 { plastic } else { white }));
                    }
                }
            }
            if site.hurt() && !site.doomed && (battle.watching || site.army == battle.side) {
                let dot = (3.0 * s).round().max(1.0);
                let rows = if site.rising || site.queue > 0 { 2.0 } else { 1.0 };
                let corner = [(p[0] * size.0 as f32 - dot * 6.0).round(), low[1] - rows * (tall + rim * 2.0) - dot * if seats { 19.0 } else { 12.0 }];
                for (y, line) in WRENCH.iter().enumerate() {
                    let mut from = 0;
                    for run in line.as_bytes().chunk_by(|a, b| a == b) {
                        let color = if run[0] == b'k' { bad } else { white };
                        if run[0] != b'.' {
                            self.under.push(Quad::fill([corner[0] + from as f32 * dot, corner[1] + y as f32 * dot], [run.len() as f32 * dot, dot], 0.0, color));
                        }
                        from += run.len();
                    }
                }
            }
        }
    }

    pub fn health(&mut self, size: (u32, u32), battle: &Battle, camera: &Camera) {
        let s = self.ui.scale();
        let [dark, good, bad] = ["--dark", "--good", "--bad"].map(|n| self.ui.color(n));
        let (w, h) = (size.0 as f32, size.1 as f32);
        for (i, part, solid) in battle.hurt().take(MOST_BARS) {
            let (high, long) = match battle.units[i].figure & 15 {
                0..TRUCK | RADIO | MEDIC => (5.6, 2.6),
                TRUCK..=FIXER => (6.4, 5.0),
                COPTER => (5.4, 5.0),
                _ => (5.4, 3.4),
            };
            let [x, z] = battle.place(i);
            let Some(p) = camera.project(vec3(x, high + battle.lift(i), z), w / h) else { continue };
            if !(-0.05..1.05).contains(&p[0]) || !(-0.05..1.05).contains(&p[1]) {
                continue;
            }
            let near = long / p[2] * h;
            let wide = near.clamp(long * 5.0 * s, long * 14.0 * s).round();
            let (tall, rim) = ((wide / long * 0.32).clamp(2.0 * s, 5.0 * s).round(), s.round().max(1.0));
            let low = [(p[0] * w - wide * 0.5).round(), (p[1] * h - tall).round()];
            let fade = |[r, g, b, a]: [f32; 4]| [r, g, b, a * solid];
            self.under.push(Quad::fill([low[0] - rim, low[1] - rim], [wide + rim * 2.0, tall + rim * 2.0], 0.0, fade(dark)));
            self.under.push(Quad::fill(low, [(wide * part).round().max(1.0), tall], 0.0, fade(if part > 0.35 { good } else { bad })));
        }
    }

    pub fn map(&mut self, battle: &Battle, camera: &Camera) {
        let Some((low, area)) = self.ui.map() else { return };
        let [plastic, view] = ["--plastic", "--view"].map(|n| self.ui.color(n));
        let colors = battle.colors.map(|c| self.ui.color(&format!("--{}", NAMES[c as usize])));
        let over = &mut self.over;
        let mut dot = |at: [f32; 2], half: [f32; 2], color| {
            let part = [(at[0] / HALF_X as f32 + 1.0) * 0.5, (at[1] / HALF_Z as f32 + 1.0) * 0.5];
            let half = [half[0] / HALF_X as f32 * 0.5 * area[0], half[1] / HALF_Z as f32 * 0.5 * area[1]];
            let a = [0, 1].map(|i| (low[i] + part[i] * area[i] - half[i]).max(low[i]));
            let b = [0, 1].map(|i| (low[i] + part[i] * area[i] + half[i]).min(low[i] + area[i]));
            let size = [b[0] - a[0], b[1] - a[1]];
            if size[0] > 0.0 && size[1] > 0.0 {
                over.push(Quad::fill(a, size, 0.0, color));
            }
        };
        if battle.fogged() {
            let clear = |x: usize, z: usize| battle.sees((x * 2 + 1) + (z * 2 + 1) * SIGHT_X);
            for z in 0..SIGHT_Z / 2 {
                let mut from = 0;
                while from < SIGHT_X / 2 {
                    let here = clear(from, z);
                    let run = (from..SIGHT_X / 2).take_while(|&x| clear(x, z) == here).count();
                    if here {
                        let middle = [(from * 6 + run * 3) as f32 - HALF_X as f32, (z * 6 + 3) as f32 - HALF_Z as f32];
                        dot(middle, [run as f32 * 3.0, 3.0], [0.5, 0.62, 0.4, 0.3]);
                    }
                    from += run;
                }
            }
        }
        for p in battle.board.piles.iter().filter(|p| p.amount > 0 && battle.explored(p.at)) {
            let [r, g, b, a] = plastic;
            dot(p.at.map(|v| v as f32 / ONE as f32), [if p.scrap { 1.4 } else { 4.0 }; 2], [r, g, b, if p.scrap { a * 0.5 } else { a }]);
        }
        for site in battle.board.sites.iter().filter(|s| s.alive()) {
            dot(site.at.map(|v| v as f32 / ONE as f32), site.half().map(|v| v as f32 / ONE as f32), colors[site.army as usize]);
        }
        for u in battle.units.iter().filter(|u| u.figure != FALLEN) {
            dot(u.to, [1.4; 2], colors[(u.army & 127) as usize]);
        }
        if battle.fogged() {
            for b in &battle.board.blips {
                dot(b.at.map(|v| v as f32 / ONE as f32), [2.0; 2], [1.0, 0.25, 0.15, 0.75]);
            }
        }
        let look = camera.now;
        let half = [look.distance * 0.45, look.distance * 0.3];
        for side in [-1.0, 1.0] {
            dot([look.focus.x, look.focus.z + side * half[1]], [half[0], 0.6], view);
            dot([look.focus.x + side * half[0], look.focus.z], [0.6, half[1]], view);
        }
    }

    pub fn kind(&mut self, at: [f32; 2]) -> Option<usize> {
        match self.ui.hit(at) {
            Hit::Action(name) => name.strip_prefix(crate::extras::ONLY)?.parse().ok(),
            _ => None,
        }
    }

    pub fn gather(&mut self, battle: &Battle, pointer: Option<[f32; 2]>) {
        self.squad.clear();
        let kind = pointer.and_then(|at| self.kind(at));
        if let Some(kind) = kind {
            self.squad.extend(battle.picked().into_iter().filter(|&u| crate::extras::kind(battle, u as usize) == Some(kind)).map(|u| battle.vigor(u as usize)));
            self.squad.sort_unstable();
        }
        let (count, across) = (self.squad.len(), across(self.squad.len()));
        let hurt = self.squad.iter().filter(|v| **v < 255).count();
        let values = &mut self.ui.values;
        values.flag("squad", count > 0);
        values.set("squad.name", format_args!("{}", kind.map_or("", crate::extras::label)));
        values.set("squad.count", format_args!("{count}"));
        values.set("squad.hurt", format_args!("{}", if hurt > 0 { format!("{hurt} hurt") } else { "none hurt".into() }));
        values.rows("squad.lines", count.div_ceil(across).min(LINES));
        let more = count.saturating_sub(across * LINES);
        values.set("squad.more", format_args!("{}", if more > 0 { format!("and {more} more in better health") } else { String::new() }));
    }

    pub fn squad(&mut self) {
        let Some([x, y, wide, _]) = self.ui.place("grid").filter(|_| !self.squad.is_empty()) else { return };
        let s = self.ui.scale();
        let [dark, good, bad] = ["--shade", "--good", "--bad"].map(|n| self.ui.color(n));
        let across = across(self.squad.len());
        let (step, down, gap) = (wide / across as f32, 13.0 * s, (3.0 * s).round());
        for (n, v) in self.squad.iter().take(across * LINES).enumerate() {
            let low = [(x + (n % across) as f32 * step).round(), (y + (n / across) as f32 * down).round()];
            let size = [(step - gap).floor(), (down - gap).floor()];
            let part = *v as f32 / 255.0;
            self.over.push(Quad::fill(low, size, 0.0, dark));
            self.over.push(Quad::fill(low, [(size[0] * part).max(1.0), size[1]], 0.0, if part > 0.35 { good } else { bad }));
        }
    }

    pub fn drag(&mut self, low: [f32; 2], high: [f32; 2]) {
        let (low, high) = (low.map(f32::round), high.map(f32::round));
        let line = (2.0 * self.ui.scale()).round();
        self.over.push(Quad::frame(low, [high[0] - low[0], high[1] - low[1]], line, self.ui.color("--drag"), self.ui.color("--drag-edge")));
    }
}

const LINES: usize = 20;

fn across(count: usize) -> usize {
    match count {
        0..=40 => 8,
        41..=160 => 12,
        _ => 20,
    }
}

struct Price(bool, i32, u8, bool, i32);

impl std::fmt::Display for Price {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.3 { f.write_str("needs an upgrade") } else if self.0 { write!(f, "{} plastic, {} s", self.1, self.4) } else { write!(f, "needs HQ {}", self.2) }
    }
}

fn cheapest<T: Copy>(list: impl Iterator<Item = T>, cost: impl Fn(T) -> i32) -> Vec<(usize, T)> {
    let mut list: Vec<(usize, T)> = list.enumerate().collect();
    list.sort_by_key(|&(n, item)| (cost(item), n));
    list
}

fn perk(who: Kind) -> [&'static str; 3] {
    match who {
        Kind::Gunner => ["Shoots further from up here", "Twin machine gun", "Stops soldiers and helicopters"],
        Kind::Grenadier => ["Throws further from up here", "Grenade launcher", "Quick blasts at crowds"],
        Kind::Bazooka => ["Reloads faster up here", "Rocket rack", "Wrecks tanks, cars and helicopters"],
        Kind::Sniper => ["Sees further and reloads faster", "Long rifle", "Very far shots that hurt vehicles too"],
        Kind::Mortar => ["Can hit enemies close by", "Heavy mortar", "Fast shelling, very far away"],
        Kind::Radio => ["Hears further, and can call planes", "Radio mast", "Hears furthest, and calls are ready twice as fast"],
        Kind::Medic => ["Heals soldiers near the tower", "First aid post", "Heals up to six soldiers at once"],
        _ => ["Shoots faster from up here", "Machine gun", "Mows down soldiers"],
    }
}

pub fn show(values: &mut Values, battle: &Battle, command: &Command, keys: &Keys, alive: [usize; 2]) {
    let side = battle.side as usize;
    let board = &battle.board;
    values.flag("match", battle.based);
    let armies: Vec<usize> = (0..sim::ARMIES).filter(|a| board.sites.iter().any(|s| s.army as usize == *a)).collect();
    values.rows("counts", if battle.watching { armies.len() } else { 2 });
    if battle.watching {
        for (i, &army) in armies.iter().enumerate() {
            let name = NAMES[battle.colors[army] as usize];
            values.put("counts", i, "kind", format_args!("{name}"));
            values.put("counts", i, "name", format_args!("{name}, {} plastic", board.plastic[army]));
            values.put("counts", i, "value", format_args!("{}", board.count[army]));
        }
    } else if battle.based {
        for (i, (name, kind)) in [("plastic", "plastic"), ("army", "army")].into_iter().enumerate() {
            values.put("counts", i, "kind", format_args!("{kind}"));
            values.put("counts", i, "name", format_args!("{name}"));
        }
        values.put("counts", 0, "value", format_args!("{}", board.plastic[side]));
        values.put("counts", 1, "value", format_args!("{}/{}", board.count[side], board.most));
    } else {
        for (i, name) in battle.colors.map(|c| NAMES[c as usize]).into_iter().take(2).enumerate() {
            values.put("counts", i, "kind", format_args!("{name}"));
            values.put("counts", i, "name", format_args!("{name}"));
            values.put("counts", i, "value", format_args!("{}", alive[i]));
        }
    }

    let site = command.site(battle).filter(|_| battle.based);
    values.flag("site", site.is_some());
    let (name, health, most) = site.map_or(("", 0, 1), |s| {
        let all = || command.picked_sites().iter().filter_map(|&n| battle.board.sites.get(n as usize));
        (s.make.plan().name, all().map(|s| s.health).sum(), all().map(|s| s.most()).sum())
    });
    let picked = command.picked_sites();
    let many = picked.len();
    match site.filter(|s| s.make.top() > 1 && s.ready()) {
        _ if many > 1 => values.set("site.name", format_args!("{many} x {name}")),
        None if site.is_some_and(|s| s.make == Make::Bunker && s.ready()) => values.set("site.name", format_args!("{name} {} / {}", site.map_or(0, |s| s.crewed()), sim::CREW)),
        Some(s) => values.set("site.name", format_args!("{name} {}", s.level)),
        None => values.set("site.name", format_args!("{name}")),
    }
    values.set("site.health", format_args!("{health}"));
    values.set("site.most", format_args!("{most}"));
    values.set("site.part", format_args!("{}", health as i64 * 100 / most.max(1) as i64));
    values.set("site.state", format_args!("{}", if (health as i64) * 100 > most as i64 * 35 { "" } else { "low" }));
    say(values, battle, command, keys);

    let trucks = battle.picked().iter().filter(|&&u| battle.truck(u as usize)).count();
    let fighters = Command::fighters(battle);
    let trains = site.filter(|s| !s.doomed).map_or(&[][..], |s| s.make.trains());
    let rises = site.is_some_and(|s| s.ready() && s.level < s.make.top() && !s.rising && !s.doomed);
    let guard = site.filter(|s| s.guard.is_some() || s.crewed() > 0);
    let radios: Vec<u16> = command.radios(battle).into_iter().map(|r| r.1).collect();
    let calls = if radios.is_empty() { 0 } else { CALLS.len() };
    let mut line: Vec<usize> = picked.iter().flat_map(|&n| board.mates(n as usize)).collect();
    line.sort_unstable();
    line.dedup();
    let waiting: usize = line.iter().map(|&n| board.sites[n].queue as usize).sum();
    let least = line.iter().filter(|&&n| !board.sites[n].doomed).map(|&n| board.sites[n].queue as usize).min().unwrap_or(0);
    let undo = site.is_some_and(|s| !s.doomed && (waiting > 0 || s.rising));
    let melts = command.picked_site().is_some_and(|n| board.meltable(n as usize, battle.side));
    let all = site.map_or(if trucks > 0 { 2 } else { 0 } + (fighters > 0) as usize + calls, |_| trains.len() + rises as usize + calls + guard.is_some() as usize + undo as usize + melts as usize);
    let others = all - trains.len();
    values.rows("trains", trains.len());
    values.rows("orders", others);
    values.set("orders.wide", format_args!("{}", if others > 4 { "three" } else { "two" }));
    values.flag("building", battle.based && !battle.watching);
    values.flag("training", !trains.is_empty());
    values.flag("ordering", others > 0);
    values.flag("gathered", site.is_none() && battle.count() > 0);
    values.set("picked", format_args!("{}", battle.count()));
    let mut count = 0;
    let ring = |n: usize, cost: i32| {
        let wait = radios.iter().min().map_or(0, |w| (*w as usize).div_ceil(sim::TICKS_PER_SECOND as usize));
        let on = command.calling() == Some(n);
        let detail = if on { "click the table".to_string() } else if wait > 0 { format!("ready in {wait}") } else { format!("{cost} plastic") };
        (detail, if on || wait > 0 { 0 } else { cost }, wait == 0 && board.plastic[side] >= cost, on)
    };
    let mut put = |action: &str, key: &str, name: &str, [picture, face]: [&str; 2], detail: std::fmt::Arguments, (price, time): (i32, i32), able: bool, on: bool| {
        let (list, row, wide) = if count < trains.len() { ("trains", count, 4) } else { ("orders", count - trains.len(), if others > 4 { 3 } else { 2 }) };
        values.put(list, row, "action", format_args!("{action}"));
        values.put(list, row, "key", format_args!("{key}"));
        values.put(list, row, "name", format_args!("{name}"));
        values.put(list, row, "detail", detail);
        crate::extras::icon(values, list, row, picture);
        crate::extras::face(values, list, row, face);
        values.put(list, row, "able", format_args!("{}", if able { "yes" } else { "" }));
        values.put(list, row, "state", format_args!("{}", if on { "on" } else { "" }));
        bill(values, list, row, wide, detail, (price, time), board.plastic[side]);
        count += 1;
    };
    let plastic = board.plastic[side];
    let stands = |make: Make| board.sites.iter().any(|s| s.army == battle.side && s.make == make && s.ready());
    match site {
        Some(site) => {
            for (n, kind) in cheapest(trains.iter().copied(), Kind::cost) {
                let raw = !line.iter().any(|&n| board.sites[n].level >= kind.level());
                let open = board.tier[side] >= kind.tier() && !raw;
                let able = open && plastic >= kind.cost() && least < sim::QUEUE;
                put(TRAIN[n], keys.first(Deed::Train(n)), kind.name(), [kind.name(); 2], format_args!("{}", Price(open, kind.cost(), kind.tier(), raw, (kind.ticks() + 10) / 20)), if open { (kind.cost(), (kind.ticks() + 10) / 20) } else { (0, 0) }, able, false);
            }
            if rises {
                let able = if site.make == Make::Quarters { stands(if site.level == 1 { Make::Barracks } else { Make::Garage }) } else { site.rises(board.tier[side]) };
                let next = match (site.make, site.level) {
                    (Make::Quarters, 1) => "headquarters 2",
                    (Make::Quarters, _) => "headquarters 3",
                    (Make::Tower, 1) => "tower 2",
                    (Make::Tower, _) => "tower 3",
                    _ => "barracks 2",
                };
                let detail = match site.make {
                    _ if able => format_args!("{} plastic, {} s", site.price(), Make::wait(site.price())),
                    Make::Quarters if site.level == 1 => format_args!("needs a barracks"),
                    Make::Quarters => format_args!("needs a garage"),
                    Make::Tower if board.tier[side] > 1 => format_args!("needs a soldier"),
                    _ => format_args!("needs HQ 2"),
                };
                let name = if site.make == Make::Tower && site.level == 2 && guard.is_some() { perk(site.who)[1] } else { "Upgrade" };
                put("upgrade", keys.first(Deed::Upgrade), name, ["upgrade", next], detail, if able { (site.price(), Make::wait(site.price())) } else { (0, 0) }, able, false);
            }
            for (n, (name, cost)) in sim::CALLS.into_iter().enumerate().take(calls) {
                let (detail, bare, able, on) = ring(n, cost);
                put(CALLS[n], keys.first(Deed::Call(n)), name, [name; 2], format_args!("{detail}"), (bare, 0), able, on);
            }
            if site.crewed() > 0 {
                put("tower:leave", keys.first(Deed::Out), "Everyone out", ["rifleman", "leave"], format_args!("{} / {} riflemen", site.crewed(), sim::CREW), (0, 0), true, false);
            } else if guard.is_some() {
                let kind = site.who;
                let sure = command.sure(battle);
                let detail = if site.leaving { "climbing down" } else if sure { "press again" } else { kind.name() };
                put("tower:leave", keys.first(Deed::Out), if sure { "Are you sure?" } else { "Leave tower" }, [kind.name(), "leave"], format_args!("{detail}"), (0, 0), !site.leaving, site.leaving || sure);
            }
            if undo {
                let detail = if waiting > 0 { format_args!("{waiting} waiting") } else { format_args!("stop upgrade") };
                put("cancel", keys.first(Deed::Undo), "Cancel", ["cancel"; 2], detail, (0, 0), true, false);
            }
            if melts {
                let on = site.doomed;
                let detail = if on { "marked".to_string() } else { format!("{} plastic back", picked.iter().map(|&n| &board.sites[n as usize]).filter(|s| !s.doomed).map(|s| s.paid / 2).sum::<i32>()) };
                put("melt", keys.first(Deed::Melt), "Melt down", ["melt down"; 2], format_args!("{detail}"), (0, 0), true, on);
            }
        }
        None => {
            if fighters > 0 {
                let on = command.assault();
                put("army:attack-move", keys.first(Deed::Assault), "Attack move", ["", "attack move"], format_args!("{}", if on { "right click" } else { "off" }), (0, 0), true, on);
            }
            for (n, (name, cost)) in sim::CALLS.into_iter().enumerate().take(calls) {
                let (detail, bare, able, on) = ring(n, cost);
                put(CALLS[n], keys.first(Deed::Call(n)), name, [name; 2], format_args!("{detail}"), (bare, 0), able, on);
            }
            let duty = Command::duty(battle);
            for (what, action, name) in [(Duty::Collect, "truck:collect", "Collect"), (Duty::Build, "truck:build", "Build")].into_iter().filter(|_| trucks > 0) {
                let on = duty == Some(what);
                put(action, keys.first(Deed::Duty(what as usize)), name, [name; 2], format_args!("{}", if on { "on" } else { "off" }), (0, 0), true, on);
            }
        }
    }
    values.rows("builds", if battle.based && !battle.watching { MENU.len() } else { 0 });
    for (n, (own, (make, action))) in cheapest(MENU.into_iter(), |m| m.0.plan().cost).into_iter().enumerate().filter(|_| battle.based && !battle.watching) {
        let plan = make.plan();
        let open = board.tier[side] >= make.tier();
        values.put("builds", n, "action", format_args!("{action}"));
        values.put("builds", n, "key", format_args!("{}", keys.first(Deed::Build(own))));
        values.put("builds", n, "name", format_args!("{}", plan.name));
        values.put("builds", n, "detail", format_args!("{}", Price(open, plan.cost, make.tier(), false, Make::wait(plan.cost))));
        crate::extras::icon(values, "builds", n, plan.name);
        crate::extras::face(values, "builds", n, plan.name);
        let detail = Price(open, plan.cost, make.tier(), false, Make::wait(plan.cost));
        bill(values, "builds", n, 4, format_args!("{detail}"), if open { (plan.cost, Make::wait(plan.cost)) } else { (0, 0) }, board.plastic[side]);
        values.put("builds", n, "able", format_args!("{}", if open { "yes" } else { "" }));
        values.put("builds", n, "state", format_args!("{}", if command.placing() == Some(make) { "on" } else { "" }));
    }
}

fn bill(values: &mut Values, list: &str, row: usize, wide: usize, detail: std::fmt::Arguments, (price, time): (i32, i32), plastic: i32) {
    values.put(list, row, "spot", format_args!("c{} r{}", row % wide, row / wide));
    let paid = |v: i32, says: &str| if v > 0 { format!("{v}{says}") } else { String::new() };
    values.put(list, row, "price", format_args!("{}", paid(price, "")));
    values.put(list, row, "time", format_args!("{}", paid(time, " s")));
    values.put(list, row, "poor", format_args!("{}", if price > plastic { "poor" } else { "" }));
    values.put(list, row, "note", format_args!("{}", if price > 0 { String::new() } else { detail.to_string() }));
}

fn stopped(site: &Site, trucks: usize, battle: &Battle, crew: usize) -> String {
    let work = |doing: &str| match crew {
        0 => "Waiting for a truck set to Build".to_string(),
        1 => format!("1 truck {doing}"),
        n => format!("{n} trucks {doing}"),
    };
    let makes = !site.make.trains().is_empty();
    if site.doomed {
        let stop = if makes { "Marked to melt down, so it makes nothing" } else { "Marked to melt down" };
        return format!("{stop}. {}", work("melting"));
    }
    let stop = match makes {
        true if site.make == Make::Quarters && trucks == 0 => "Damaged. It can make one truck to repair it",
        true => "Damaged, so it makes nothing until repaired",
        false => "Damaged",
    };
    format!("{stop}. {}", if battle.besieged(site) { "Enemies are too close to repair it".to_string() } else { work("repairing") })
}

fn say(values: &mut Values, battle: &Battle, command: &Command, keys: &Keys) {
    if battle.watching {
        values.set("message.state", format_args!(""));
        return values.set("message", format_args!("Move the camera to look around, or click the map"));
    }
    let own = |s: &&Site| s.alive() && s.army == battle.side && (s.doomed || s.hurt());
    let bad = command.site(battle).filter(|_| battle.based && command.placing().is_none()).filter(own);
    values.set("message.state", format_args!("{}", if bad.is_some() { "warn" } else { "" }));
    if let Some((site, n)) = bad.zip(command.picked_site()) {
        let crew = if site.doomed { battle.melting(n) } else { battle.board.hoses.iter().filter(|h| h.work == Some(n)).count() };
        let trucks = battle.board.hoses.iter().filter(|h| battle.units[h.unit as usize].army & 127 == battle.side).count();
        return values.set("message", format_args!("{}", stopped(site, trucks, battle, crew)));
    }
    let count = battle.count();
    if let Some(n) = command.calling() {
        return values.set("message", format_args!("{}: click a place you can see. Esc to stop", sim::CALLS[n].0));
    }
    if command.assault() {
        return values.set("message", format_args!("Right click where to go. They attack the first enemy they meet"));
    }
    if !battle.based {
        return match count {
            0 => values.set("message", format_args!("Click or drag to choose soldiers")),
            1 => values.set("message", format_args!("1 soldier. Right click to send")),
            n => values.set("message", format_args!("{n} soldiers. Right click to send")),
        };
    }
    if let Some(make) = command.placing() {
        let name = make.plan().name;
        return match keys.first(Deed::Rotate) {
            "" => values.set("message", format_args!("Click near your base to place the {name}. Esc to stop")),
            key => values.set("message", format_args!("Click near your base to place the {name}. {key} to rotate, Esc to stop")),
        };
    }
    if let Some(site) = command.site(battle).filter(|_| command.sure(battle)) {
        values.set("message.state", format_args!("warn"));
        let [_, name, _] = perk(site.who);
        return values.set("message", format_args!("Are you sure? Without this soldier the {} is lost: back to level 2, and no plastic back", name.to_lowercase()));
    }
    if let Some(site) = command.site(battle) {
        let perk = perk(site.who);
        let more = match site.make {
            _ if site.unfinished() => {
                let (paid, cost) = (site.paid, site.make.plan().cost);
                if site.queue > 0 {
                    return values.set("message", format_args!("{paid} of {cost} plastic. {} waiting until it is built", site.queue));
                }
                return match battle.board.hoses.iter().filter(|h| h.work == command.picked_site()).count() {
                    0 => values.set("message", format_args!("{paid} of {cost} plastic. Waiting for a truck set to Build")),
                    1 => values.set("message", format_args!("{paid} of {cost} plastic, 1 truck building")),
                    n => values.set("message", format_args!("{paid} of {cost} plastic, {n} trucks building")),
                };
            }
            _ if site.rising => {
                let trucks = battle.board.hoses.iter().filter(|h| h.work == command.picked_site()).count();
                return values.set("message", format_args!("Upgrade: {} of {} plastic, trucks at work: {trucks}", site.extra, site.price()));
            }
            Make::Quarters => "Right click some plastic to send new trucks there",
            Make::Barracks if command.picked_sites().len() > 1 => "Right click the table to choose where they all gather",
            Make::Garage if command.picked_sites().len() > 1 => "Right click the table to choose where they all gather",
            Make::Barracks => "Right click the table to choose where soldiers gather",
            Make::Depot => "Trucks bring plastic here",
            Make::Garage => "Right click the table to choose where vehicles gather",
            Make::Bunker if site.crewed() == 0 => "Empty, room for 6. Choose riflemen, then right click it",
            Make::Bunker if site.room() == 0 => "Full: 6 of 6 riflemen inside. Right click an enemy to aim at it",
            Make::Bunker => return values.set("message", format_args!("{} of {} riflemen inside, room for {} more. Right click an enemy to aim at it", site.crewed(), sim::CREW, site.room())),
            Make::Flak => "Shoots at helicopters and planes by itself",
            Make::Tower if site.guard.is_none() => "Empty. Choose a soldier, then right click it",
            Make::Tower if site.leaving => "The soldier is climbing down",
            Make::Tower if site.level == 1 => return values.set("message", format_args!("{}. No roof yet, so the soldier can be shot", perk[0])),
            Make::Tower if site.level == 2 => return values.set("message", format_args!("{}. Level 3 gives this soldier a {}", perk[0], perk[1].to_lowercase())),
            Make::Tower => return values.set("message", format_args!("{}. {}", perk[1], perk[2])),
        };
        return values.set("message", format_args!("{more}"));
    }
    let trucks = battle.picked().iter().filter(|&&u| battle.truck(u as usize)).count();
    if trucks > 0 && trucks == count {
        let called = battle.board.hoses.iter().any(|h| battle.chosen(h.unit) && h.work.is_some() && h.duty == Duty::Collect);
        let does = match Command::duty(battle) {
            _ if called => "at work on a building, then back to their usual job",
            Some(Duty::Collect) => "collecting plastic",
            Some(Duty::Build) => "building, and collecting when there is nothing to build",
            None => "different jobs",
        };
        return values.set("message", format_args!("{count} {}: {does}", if count == 1 { "truck" } else { "trucks" }));
    }
    match count {
        0 => values.set("message", format_args!("Choose what to build, or drag to choose soldiers")),
        n => values.set("message", format_args!("{n} chosen. Right click to send, or to attack")),
    }
}
