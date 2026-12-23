use crate::battle::Battle;
use crate::camera::Camera;
use crate::command::Command;
use kit::math::vec3;
use sim::{FALLEN, HALF_X, HALF_Z, Make, ONE};
use ui::font::Font;
use ui::{Hit, Quad, Ui, Values};

pub const MENU: [(Make, &str, &str); 4] =
    [(Make::Barracks, "Z", "build:barracks"), (Make::Depot, "X", "build:depot"), (Make::Tower, "C", "build:tower"), (Make::Quarters, "V", "build:headquarters")];
pub const MAX_QUADS: usize = 8192;
const HEIGHTS: [f32; 4] = [13.0, 6.0, 7.5, 13.5];

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Place(Make),
    Train,
    Cancel,
}

pub enum Press {
    Table,
    Panel,
    Button(Action),
    Map([f32; 2]),
}

pub struct Screen {
    pub ui: Ui,
    pub under: Vec<Quad>,
    pub over: Vec<Quad>,
    pub cost: f32,
}

fn action(name: &str) -> Option<Action> {
    match name {
        "train" => Some(Action::Train),
        "cancel" => Some(Action::Cancel),
        _ => MENU.iter().find(|m| m.2 == name).map(|m| Action::Place(m.0)),
    }
}

impl Screen {
    pub fn new() -> Result<Screen, String> {
        let mut ui = Ui::new(Font::read(include_bytes!("../assets/ui/font.bin")));
        ui.load(include_str!("../assets/ui/screen.html"), include_str!("../assets/ui/screen.css")).map_err(|p| format!("screen.html, line {}: {}", p.line, p.says))?;
        Ok(Screen { ui, under: Vec::with_capacity(256), over: Vec::with_capacity(2048), cost: 0.0 })
    }

    pub fn press(&mut self, at: [f32; 2], size: (u32, u32)) -> Press {
        match self.ui.hit([at[0] * size.0 as f32, at[1] * size.1 as f32]) {
            Hit::Nothing => Press::Table,
            Hit::Panel => Press::Panel,
            Hit::Map([x, y]) => Press::Map([(x * 2.0 - 1.0) * HALF_X as f32, (y * 2.0 - 1.0) * HALF_Z as f32]),
            Hit::Action(name) => action(name).map_or(Press::Panel, Press::Button),
        }
    }

    pub fn quads(&self) -> [&[Quad]; 3] {
        [&self.under, &self.ui.quads, &self.over]
    }

    pub fn clear(&mut self) {
        self.under.clear();
        self.over.clear();
    }

    pub fn bars(&mut self, size: (u32, u32), battle: &Battle, command: &Command, camera: &Camera) {
        let s = self.ui.scale();
        let [dark, good, bad, work, plastic] = ["--dark", "--good", "--bad", "--work", "--plastic"].map(|n| self.ui.color(n));
        for (n, site) in battle.board.sites.iter().enumerate().filter(|(_, s)| s.alive()) {
            let plan = site.make.plan();
            let picked = command.picked_site() == Some(n as u16);
            let building = site.built < plan.ticks;
            if !picked && !building && site.health >= plan.health && site.queue == 0 {
                continue;
            }
            let at = site.at.map(|v| v as f32 / ONE as f32);
            let Some(p) = camera.project(vec3(at[0], HEIGHTS[site.make as usize], at[1]), size.0 as f32 / size.1 as f32) else { continue };
            let wide = (9.0 / p[2] * size.1 as f32).clamp(40.0 * s, 140.0 * s).round();
            let low = [(p[0] * size.0 as f32 - wide * 0.5).round(), (p[1] * size.1 as f32 - 12.0 * s).round()];
            let (tall, rim) = ((7.0 * s).round(), (2.0 * s).round());
            let mut bar = |row: f32, part: f32, color| {
                let y = low[1] - row * (tall + rim * 2.0);
                let full = [wide + rim * 2.0, tall + rim * 2.0];
                self.under.push(Quad::fill([low[0] - rim, y - rim], full, full[1] * 0.5, dark));
                self.under.push(Quad::fill([low[0], y], [(wide * part.clamp(0.0, 1.0)).max(tall), tall], tall * 0.5, color));
            };
            let health = site.health as f32 / plan.health as f32;
            bar(0.0, health, if health > 0.35 { good } else { bad });
            if building {
                bar(1.0, site.built as f32 / plan.ticks as f32, work);
            } else if let Some(kind) = site.make.trains().filter(|_| site.queue > 0 && site.army == battle.side) {
                bar(1.0, site.progress as f32 / kind.ticks() as f32, plastic);
            }
        }
    }

    pub fn map(&mut self, battle: &Battle, camera: &Camera) {
        let Some((low, area)) = self.ui.map() else { return };
        let [green, tan, plastic, view] = ["--green", "--tan", "--plastic", "--view"].map(|n| self.ui.color(n));
        let over = &mut self.over;
        let mut dot = |at: [f32; 2], half: [f32; 2], round: f32, color| {
            let part = [(at[0] / HALF_X as f32 + 1.0) * 0.5, (at[1] / HALF_Z as f32 + 1.0) * 0.5];
            let half = [half[0] / HALF_X as f32 * 0.5 * area[0], half[1] / HALF_Z as f32 * 0.5 * area[1]];
            let a = [0, 1].map(|i| (low[i] + part[i] * area[i] - half[i]).max(low[i]));
            let b = [0, 1].map(|i| (low[i] + part[i] * area[i] + half[i]).min(low[i] + area[i]));
            let size = [b[0] - a[0], b[1] - a[1]];
            if size[0] > 0.0 && size[1] > 0.0 {
                over.push(Quad::fill(a, size, size[0].min(size[1]) * round, color));
            }
        };
        let colors = [green, tan];
        for p in battle.board.piles.iter().filter(|p| p.amount > 0) {
            let [r, g, b, a] = plastic;
            dot(p.at.map(|v| v as f32 / ONE as f32), [if p.scrap { 1.4 } else { 4.0 }; 2], 0.5, [r, g, b, if p.scrap { a * 0.5 } else { a }]);
        }
        for site in battle.board.sites.iter().filter(|s| s.alive()) {
            dot(site.at.map(|v| v as f32 / ONE as f32), site.make.plan().half.map(|v| v as f32 / ONE as f32), 0.2, colors[site.army as usize & 1]);
        }
        for u in battle.units.iter().filter(|u| u.figure != FALLEN) {
            dot(u.to, [1.4; 2], 0.5, colors[(u.army & 1) as usize]);
        }
        let look = camera.now;
        let half = [look.distance * 0.45, look.distance * 0.3];
        for side in [-1.0, 1.0] {
            dot([look.focus.x, look.focus.z + side * half[1]], [half[0], 0.6], 0.0, view);
            dot([look.focus.x + side * half[0], look.focus.z], [0.6, half[1]], 0.0, view);
        }
    }

    pub fn drag(&mut self, low: [f32; 2], high: [f32; 2]) {
        let (low, high) = (low.map(f32::round), high.map(f32::round));
        let line = (2.0 * self.ui.scale()).round();
        self.over.push(Quad::frame(low, [high[0] - low[0], high[1] - low[1]], line, self.ui.color("--drag"), self.ui.color("--drag-edge")));
    }
}

pub fn show(values: &mut Values, battle: &Battle, command: &Command, alive: [usize; 2]) {
    let side = battle.side as usize;
    let board = &battle.board;
    values.flag("match", battle.based);
    values.rows("counts", 2);
    if battle.based {
        for (i, (name, kind)) in [("plastic", "plastic"), ("army", "army")].into_iter().enumerate() {
            values.put("counts", i, "kind", format_args!("{kind}"));
            values.put("counts", i, "name", format_args!("{name}"));
        }
        values.put("counts", 0, "value", format_args!("{}", board.plastic[side]));
        values.put("counts", 1, "value", format_args!("{}/{}", board.count[side], sim::CAP));
    } else {
        for (i, name) in ["green", "tan"].into_iter().enumerate() {
            values.put("counts", i, "kind", format_args!("{name}"));
            values.put("counts", i, "name", format_args!("{name}"));
            values.put("counts", i, "value", format_args!("{}", alive[i]));
        }
    }

    let site = command.site(battle).filter(|_| battle.based);
    values.flag("site", site.is_some());
    let (name, health, most) = site.map_or(("", 0, 1), |s| (s.make.plan().name, s.health, s.make.plan().health));
    values.set("site.name", format_args!("{name}"));
    values.set("site.health", format_args!("{health}"));
    values.set("site.most", format_args!("{most}"));
    values.set("site.part", format_args!("{}", health as i64 * 100 / most.max(1) as i64));
    values.set("site.state", format_args!("{}", if (health as i64) * 100 > most as i64 * 35 { "" } else { "low" }));
    say(values, battle, command);

    let trains = site.and_then(|s| s.make.trains().filter(|_| s.ready()));
    values.rows("commands", site.map_or(MENU.len(), |s| trains.is_some() as usize * (1 + (s.queue > 0) as usize)));
    let mut count = 0;
    let mut put = |action: &str, key: &str, name: &str, detail: std::fmt::Arguments, able: bool, on: bool| {
        values.put("commands", count, "action", format_args!("{action}"));
        values.put("commands", count, "key", format_args!("{key}"));
        values.put("commands", count, "name", format_args!("{name}"));
        values.put("commands", count, "detail", detail);
        values.put("commands", count, "able", format_args!("{}", if able { "yes" } else { "" }));
        values.put("commands", count, "state", format_args!("{}", if on { "on" } else { "" }));
        count += 1;
    };
    let plastic = board.plastic[side];
    match site {
        Some(site) => {
            if let Some(kind) = trains {
                let able = plastic >= kind.cost() && (site.queue as usize) < sim::QUEUE;
                put("train", "T", if kind == sim::Kind::Truck { "Truck" } else { "Soldier" }, format_args!("{} plastic", kind.cost()), able, false);
                if site.queue > 0 {
                    put("cancel", "G", "Cancel", format_args!("{} waiting", site.queue), true, false);
                }
            }
        }
        None => {
            for (make, key, action) in MENU {
                let plan = make.plan();
                put(action, key, plan.name, format_args!("{} plastic", plan.cost), plastic >= plan.cost, command.placing() == Some(make));
            }
        }
    }
}

fn say(values: &mut Values, battle: &Battle, command: &Command) {
    let count = battle.count();
    if !battle.based {
        return match count {
            0 => values.set("message", format_args!("Click or drag to choose soldiers")),
            1 => values.set("message", format_args!("1 soldier. Right click to send")),
            n => values.set("message", format_args!("{n} soldiers. Right click to send")),
        };
    }
    if let Some(make) = command.placing() {
        return values.set("message", format_args!("Click near your base to build a {}. Esc to stop", make.plan().name));
    }
    if let Some(site) = command.site(battle) {
        let more = match site.make {
            _ if !site.ready() => "Being built",
            Make::Quarters => "Right click some plastic to send new trucks there",
            Make::Barracks => "Right click the table to choose where soldiers gather",
            Make::Depot => "Trucks bring plastic here",
            Make::Tower => "Shoots at enemies nearby",
        };
        return values.set("message", format_args!("{more}"));
    }
    match count {
        0 => values.set("message", format_args!("Click a building, or drag to choose soldiers")),
        n => values.set("message", format_args!("{n} chosen. Right click to send, or to attack")),
    }
}
