use crate::battle::Battle;
use crate::camera::Camera;
use crate::command::Command;
use crate::text::{BLACK, GREEN, PLASTIC, RED, TAN, Text, WHITE};
use kit::math::vec3;
use sim::{FALLEN, HALF_X, HALF_Z, Make, ONE};

pub const MENU: [(Make, &str); 4] = [(Make::Barracks, "Z"), (Make::Depot, "X"), (Make::Tower, "C"), (Make::Quarters, "V")];
const HEIGHTS: [f32; 4] = [13.0, 6.0, 7.5, 13.5];

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Place(Make),
    Train,
    Cancel,
}

struct Button {
    low: [f32; 2],
    size: [f32; 2],
    action: Action,
    title: String,
    detail: String,
    able: bool,
    lit: bool,
}

fn scale(size: (u32, u32)) -> f32 {
    if size.1 > 1300 { 3.0 } else { 2.0 }
}

fn map(size: (u32, u32)) -> ([f32; 2], [f32; 2]) {
    let s = scale(size);
    let area = [HALF_X as f32 * s * 0.8, HALF_Z as f32 * s * 0.8];
    ([8.0 * s, size.1 as f32 - area[1] - 8.0 * s], area)
}

fn buttons(size: (u32, u32), battle: &Battle, command: &Command) -> Vec<Button> {
    let s = scale(size);
    let (at, area) = map(size);
    let mut x = at[0] + area[0] + 8.0 * s;
    let y = size.1 as f32 - 47.0 * s;
    let plastic = battle.board.plastic[battle.side as usize];
    let mut list = Vec::new();
    let mut put = |action, title: String, detail: String, able, lit| {
        let wide = (title.len().max(detail.len()) as f32 * 6.0 + 10.0) * s;
        list.push(Button { low: [x, y], size: [wide, 25.0 * s], action, title, detail, able, lit });
        x += wide + 4.0 * s;
    };
    match command.site(battle) {
        Some(site) => {
            if let Some(kind) = site.make.trains().filter(|_| site.ready()) {
                let name = if kind == sim::Kind::Truck { "T Make truck" } else { "T Make soldier" };
                let able = plastic >= kind.cost() && (site.queue as usize) < sim::QUEUE;
                put(Action::Train, name.into(), format!("{} plastic", kind.cost()), able, false);
                if site.queue > 0 {
                    put(Action::Cancel, "G Cancel".into(), format!("{} waiting", site.queue), true, false);
                }
            }
        }
        None => {
            for (make, key) in MENU {
                let plan = make.plan();
                put(Action::Place(make), format!("{key} {}", plan.name), format!("{} plastic", plan.cost), plastic >= plan.cost, command.placing() == Some(make));
            }
        }
    }
    list
}

fn inside(p: [f32; 2], low: [f32; 2], size: [f32; 2]) -> bool {
    (0..2).all(|i| p[i] >= low[i] && p[i] <= low[i] + size[i])
}

pub enum Press {
    Table,
    Panel,
    Button(Action),
    Map([f32; 2]),
}

pub fn press(at: [f32; 2], size: (u32, u32), battle: &Battle, command: &Command) -> Press {
    if !battle.based {
        return Press::Table;
    }
    let p = [at[0] * size.0 as f32, at[1] * size.1 as f32];
    let (low, area) = map(size);
    if inside(p, low, area) {
        let part = [(p[0] - low[0]) / area[0], (p[1] - low[1]) / area[1]];
        return Press::Map([(part[0] * 2.0 - 1.0) * HALF_X as f32, (part[1] * 2.0 - 1.0) * HALF_Z as f32]);
    }
    match buttons(size, battle, command).iter().find(|b| inside(p, b.low, b.size)) {
        Some(b) if b.able => Press::Button(b.action),
        Some(_) => Press::Panel,
        None => Press::Table,
    }
}

pub fn show(text: &mut Text, size: (u32, u32), battle: &Battle, command: &Command, camera: &Camera) {
    let s = text.scale;
    let side = battle.side as usize;
    let board = &battle.board;
    text.top(size, 0.0, &format!("Plastic {}   Army {} of {}", board.plastic[side], board.count[side], sim::CAP));

    for (n, site) in board.sites.iter().enumerate().filter(|(_, s)| s.alive()) {
        let plan = site.make.plan();
        let picked = command.picked_site() == Some(n as u16);
        let building = site.built < plan.ticks;
        if !picked && !building && site.health >= plan.health && site.queue == 0 {
            continue;
        }
        let at = site.at.map(|v| v as f32 / ONE as f32);
        let Some(p) = camera.project(vec3(at[0], HEIGHTS[site.make as usize], at[1]), size.0 as f32 / size.1 as f32) else { continue };
        let wide = (9.0 / p[2] * size.1 as f32).clamp(20.0 * s, 70.0 * s);
        let low = [p[0] * size.0 as f32 - wide * 0.5, p[1] * size.1 as f32 - 6.0 * s];
        let mut bar = |row: f32, part: f32, color| {
            let y = low[1] - row * 5.0 * s;
            text.fill([low[0] - s, y - s], [wide + 2.0 * s, 5.0 * s], BLACK, 150);
            text.fill([low[0], y], [wide * part.clamp(0.0, 1.0), 3.0 * s], color, 255);
        };
        let health = site.health as f32 / plan.health as f32;
        bar(0.0, health, if health > 0.35 { GREEN } else { RED });
        if building {
            bar(1.0, site.built as f32 / plan.ticks as f32, WHITE);
        } else if let Some(kind) = site.make.trains().filter(|_| site.queue > 0 && site.army == battle.side) {
            bar(1.0, site.progress as f32 / kind.ticks() as f32, PLASTIC);
        }
    }

    for b in buttons(size, battle, command) {
        text.fill(b.low, b.size, BLACK, if b.able { 190 } else { 120 });
        let edge = if b.lit { WHITE } else { GREEN };
        text.fill([b.low[0], b.low[1] + b.size[1] - s], [b.size[0], s], edge, if b.able { 255 } else { 70 });
        text.plain([b.low[0] + 5.0 * s, b.low[1] + 4.0 * s], &b.title, b.able);
        text.plain([b.low[0] + 5.0 * s, b.low[1] + 14.0 * s], &b.detail, b.able);
    }

    let (low, area) = map(size);
    text.fill([low[0] - s, low[1] - s], [area[0] + 2.0 * s, area[1] + 2.0 * s], BLACK, 200);
    let mut dot = |at: [f32; 2], half: [f32; 2], color, strength| {
        let part = [(at[0] / HALF_X as f32 + 1.0) * 0.5, (at[1] / HALF_Z as f32 + 1.0) * 0.5];
        let half = [half[0] / HALF_X as f32 * 0.5 * area[0], half[1] / HALF_Z as f32 * 0.5 * area[1]];
        let a = [0, 1].map(|i| (low[i] + part[i] * area[i] - half[i]).max(low[i]));
        let b = [0, 1].map(|i| (low[i] + part[i] * area[i] + half[i]).min(low[i] + area[i]));
        text.fill(a, [b[0] - a[0], b[1] - a[1]], color, strength);
    };
    let colors = [GREEN, TAN];
    for p in board.piles.iter().filter(|p| p.amount > 0) {
        let half = if p.scrap { 1.4 } else { 4.0 };
        dot(p.at.map(|v| v as f32 / ONE as f32), [half; 2], PLASTIC, if p.scrap { 130 } else { 255 });
    }
    for site in board.sites.iter().filter(|s| s.alive()) {
        dot(site.at.map(|v| v as f32 / ONE as f32), site.make.plan().half.map(|v| v as f32 / ONE as f32), colors[site.army as usize & 1], 255);
    }
    for u in battle.units.iter().filter(|u| u.figure != FALLEN) {
        dot(u.to, [1.3; 2], colors[(u.army & 1) as usize], 255);
    }
    let look = camera.now;
    let half = [look.distance * 0.45, look.distance * 0.3];
    let line = 0.7;
    for side in [-1.0, 1.0] {
        dot([look.focus.x, look.focus.z + side * half[1]], [half[0], line], WHITE, 200);
        dot([look.focus.x + side * half[0], look.focus.z], [line, half[1]], WHITE, 200);
    }
}

pub fn says(battle: &Battle, command: &Command) -> String {
    if let Some(make) = command.placing() {
        return format!("Click near your base to build a {}. Esc to stop", make.plan().name);
    }
    if let Some(site) = command.site(battle) {
        let plan = site.make.plan();
        let more = match site.make {
            _ if !site.ready() => "Being built",
            Make::Quarters => "Right click some plastic to send new trucks there",
            Make::Barracks => "Right click the table to choose where soldiers gather",
            Make::Depot => "Trucks bring plastic here",
            Make::Tower => "Shoots at enemies nearby",
        };
        return format!("{}  {} of {}  {more}", plan.name, site.health, plan.health);
    }
    match battle.count() {
        0 => "Click a building, or drag to choose soldiers".into(),
        1 => "1 chosen  Right click to send, or to attack".into(),
        n => format!("{n} chosen  Right click to send, or to attack"),
    }
}
