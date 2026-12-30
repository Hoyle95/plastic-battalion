use crate::battle::Battle;
use crate::camera::Camera;
use crate::colors::NAMES;
use crate::command::Command;
use crate::panel::Screen;
use crate::window::{self, Input};
use kit::math::vec3;
use sim::{FALLEN, Kind, ONE};
use ui::draw::Pen;
use ui::{Hit, Values};

const KINDS: [Kind; 14] = [Kind::Soldier, Kind::Grenadier, Kind::Bazooka, Kind::Gunner, Kind::Sniper, Kind::Mortar, Kind::Truck, Kind::Tank, Kind::Car, Kind::Fixer, Kind::Copter, Kind::Windup, Kind::Radio, Kind::Medic];
const ICONS: [&str; 43] = [
    "rifleman", "grenadier", "bazooka", "machine gunner", "sniper", "mortar", "truck", "tank", "headquarters", "barracks", "depot", "tower", "garage", "", "", "",
    "plastic", "cancel", "upgrade", "eye", "helmet", "", "", "", "", "", "", "", "", "", "", "", "",
    "armoured car", "repair truck", "bunker", "helicopter", "wind-up bomb", "radio man", "anti-air gun", "paratroops", "bombing run", "medic",
];
const ACTIONS: [&str; 34] = [
    "rifleman", "grenadier", "bazooka", "machine gunner", "sniper", "mortar", "radio man", "medic",
    "truck", "tank", "armoured car", "repair truck", "helicopter", "wind-up bomb", "headquarters", "barracks",
    "depot", "tower", "garage", "bunker", "anti-air gun", "paratroops", "bombing run", "attack move",
    "headquarters 2", "headquarters 3", "barracks 2", "tower 2", "tower 3", "cancel", "melt down", "leave",
    "collect", "build",
];
pub const ONLY: &str = "army:only ";
pub const TIMES: usize = 120;
pub const SIZE: usize = 500;

pub fn frame(name: &str) -> usize {
    ICONS.iter().position(|n| n.eq_ignore_ascii_case(name)).unwrap_or(ICONS.len())
}

pub fn icon(values: &mut Values, list: &str, row: usize, name: &str) {
    let n = frame(name);
    values.put(list, row, "frame", format_args!("{}", if n < ICONS.len() { n } else { 13 }));
    values.put(list, row, "icon", format_args!("{}", ICONS.get(n).unwrap_or(&"other")));
}

pub fn face(values: &mut Values, list: &str, row: usize, name: &str) {
    let n = ACTIONS.iter().position(|n| n.eq_ignore_ascii_case(name)).unwrap_or(ACTIONS.len());
    values.put(list, row, "face", format_args!("{n}"));
}

pub fn kind(battle: &Battle, i: usize) -> Option<usize> {
    let u = &battle.units[i];
    KINDS.iter().position(|k| u.figure != FALLEN && k.figure(i) == u.figure & 15)
}

pub fn label(kind: usize) -> &'static str {
    KINDS[kind].name()
}

fn mine(name: &str) -> bool {
    matches!(name, "sound:volume" | "battle:size" | "lobby:name" | "lobby:chat" | "battle:speech" | "lobby:title" | "lobby:password" | "lobby:plastic" | "lobby:most")
}

impl Screen {
    pub fn touch(&mut self, input: &mut Input, size: (u32, u32), pointer: Option<[f32; 2]>) {
        let place = |at: [f32; 2]| [at[0] * size.0 as f32, at[1] * size.1 as f32];
        if let Some((at, clicks)) = input.press {
            if self.ui.press(place(at), clicks, input.shift) {
                input.press = None;
            } else if let Hit::Action(name) = self.ui.hit(place(at))
                && let Some((name, value)) = name.split_once(' ').filter(|(n, _)| mine(n))
            {
                self.asked.push((name.to_string(), value.trim().to_string()));
            }
        }
        if let Some(at) = input.mouse {
            self.ui.drag(place(at));
        }
        if input.release.is_some() {
            self.ui.release();
        }
        let wheel = if input.shift { [input.wheel, 0.0] } else { [-input.slide, input.wheel] };
        if wheel != [0.0; 2]
            && let Some(at) = pointer
            && self.ui.wheel(place(at), wheel)
        {
            input.wheel = 0.0;
        }
        for (stroke, shift, ctrl) in std::mem::take(&mut input.strokes) {
            input.enter |= stroke == ui::edit::Stroke::Enter;
            if let Some(text) = self.ui.stroke(stroke, shift, ctrl) {
                window::copy(&text);
            }
        }
        while let Some(said) = self.ui.said() {
            if mine(&said.0) {
                self.asked.push(said);
            }
        }
    }

    pub fn table(&mut self, size: (u32, u32), camera: &Camera) {
        let aspect = size.0 as f32 / size.1 as f32;
        self.ui.over_table(|[x, up, z]| camera.project(vec3(x, up, z), aspect).map(|p| [p[0] * size.0 as f32, p[1] * size.1 as f32]), &mut self.under);
    }

    pub fn graph(&mut self, times: &[f32; TIMES], next: usize) {
        let Some(area) = self.ui.canvas("speed") else { return };
        let [quiet, good, bad] = ["--quiet", "--good", "--bad"].map(|n| self.ui.color(n));
        let mut pen = Pen::new(&mut self.over, area.clip);
        let line = self.ui.scale().round().max(1.0);
        let height = |ms: f32| area.low[1] + area.size[1] * (1.0 - (ms / 33.4).clamp(0.0, 1.0));
        let step = area.size[0] / (TIMES - 1) as f32;
        let level = height(16.7);
        pen.line([area.low[0], level], [area.low[0] + area.size[0], level], line, [4.0 * line; 2], quiet);
        for i in 0..TIMES - 1 {
            let [a, b] = [i, i + 1].map(|n| times[(next + n) % TIMES]);
            let x = area.low[0] + i as f32 * step;
            pen.line([x, height(a)], [x + step, height(b)], line * 1.5, [0.0; 2], if b > 16.8 { bad } else { good });
        }
    }

    pub fn lists(&mut self, battle: &Battle, command: &Command) {
        let [chosen, bases, piles] = ["chosen", "bases", "piles"].map(|n| self.ui.uses(n));
        let values = &mut self.ui.values;
        let side = battle.side;
        if chosen {
            let mut counts = [(0usize, 0usize); KINDS.len()];
            for u in battle.picked() {
                if let Some(n) = kind(battle, u as usize) {
                    counts[n].0 += 1;
                    counts[n].1 += battle.vigor(u as usize) as usize;
                }
            }
            let kinds = counts.iter().filter(|c| c.0 > 0).count();
            values.rows("chosen", kinds);
            values.set("chosen.size", format_args!("{}", if kinds > 8 { "small-ones" } else { "" }));
            for (row, (n, (count, health))) in counts.into_iter().enumerate().filter(|k| k.1.0 > 0).enumerate() {
                let part = (health * 100).div_ceil(count * 255);
                let across = if kinds > 8 { 7 } else { 4 };
                values.put("chosen", row, "name", format_args!("{}", label(n)));
                values.put("chosen", row, "count", format_args!("{count}"));
                values.put("chosen", row, "health", format_args!("{part}"));
                values.put("chosen", row, "state", format_args!("{}", if part > 35 { "" } else { "low" }));
                values.put("chosen", row, "action", format_args!("{ONLY}{n}"));
                values.put("chosen", row, "spot", format_args!("{}{} r{}", if kinds > 8 { "s" } else { "c" }, row % across, row / across));
                icon(values, "chosen", row, label(n));
                face(values, "chosen", row, label(n));
            }
        }
        let real = |v: i32| v as f32 / ONE as f32;
        if bases {
            let all = || battle.board.sites.iter().enumerate().filter(|(_, s)| s.alive());
            values.rows("bases", all().count());
            for (row, (n, s)) in all().enumerate() {
                let plan = s.make.plan();
                let own = s.army == side;
                values.put("bases", row, "name", format_args!("{}", plan.name));
                values.put("bases", row, "army", format_args!("{}", NAMES[battle.colors[s.army as usize] as usize]));
                values.put("bases", row, "mine", format_args!("{}", if own { "yes" } else { "" }));
                values.put("bases", row, "chosen", format_args!("{}", if command.picked_sites().contains(&(n as u16)) { "yes" } else { "" }));
                values.put("bases", row, "x", format_args!("{:.1}", real(s.at[0])));
                values.put("bases", row, "y", format_args!("{:.1}", real(s.at[1])));
                values.put("bases", row, "left", format_args!("{:.1}", real(s.at[0] - s.half()[0])));
                values.put("bases", row, "top", format_args!("{:.1}", real(s.at[1] - s.half()[1])));
                values.put("bases", row, "wide", format_args!("{:.1}", real(s.half()[0] * 2)));
                values.put("bases", row, "deep", format_args!("{:.1}", real(s.half()[1] * 2)));
                values.put("bases", row, "health", format_args!("{}", (s.health as i64 * 100 / s.most().max(1) as i64).clamp(0, 100)));
                values.put("bases", row, "building", format_args!("{}", if s.unfinished() { "yes" } else { "" }));
                values.put("bases", row, "damaged", format_args!("{}", if s.hurt() { "yes" } else { "" }));
                values.put("bases", row, "melting", format_args!("{}", if s.doomed { "yes" } else { "" }));
                let rally = s.rally.filter(|_| own);
                values.put("bases", row, "rally", format_args!("{}", if rally.is_some() { "yes" } else { "" }));
                let to = rally.unwrap_or(s.at).map(real);
                values.put("bases", row, "rally.x", format_args!("{:.1}", to[0]));
                values.put("bases", row, "rally.y", format_args!("{:.1}", to[1]));
                icon(values, "bases", row, plan.name);
            }
        }
        if piles {
            let all = || battle.board.piles.iter().filter(|p| p.amount > 0 && battle.explored(p.at));
            values.rows("piles", all().count());
            for (row, p) in all().enumerate() {
                values.put("piles", row, "x", format_args!("{:.1}", real(p.at[0])));
                values.put("piles", row, "y", format_args!("{:.1}", real(p.at[1])));
                values.put("piles", row, "amount", format_args!("{}", p.amount));
                values.put("piles", row, "scrap", format_args!("{}", if p.scrap { "yes" } else { "" }));
            }
        }
    }
}
