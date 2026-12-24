use crate::Problem;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Auto,
    Px(f32),
    Part(f32),
    Wide(f32),
    High(f32),
}

pub type Color = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Row,
    Column,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
    Between,
    Around,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    Fill,
    Contain,
    Cover,
    Own,
    Sized([Size; 2]),
}

pub const HIDDEN: u8 = 1;
pub const SCROLL: u8 = 2;
pub const AUTO: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub shown: bool,
    pub floating: bool,
    pub flex: bool,
    pub way: Way,
    pub gap: f32,
    pub justify: Align,
    pub items: Align,
    pub own: Option<Align>,
    pub grow: f32,
    pub width: Size,
    pub height: Size,
    pub least: [Size; 2],
    pub most: [Size; 2],
    pub place: [Size; 4],
    pub margin: [f32; 4],
    pub padding: [f32; 4],
    pub border: f32,
    pub border_color: [Color; 4],
    pub radius: f32,
    pub back: [Color; 2],
    pub shadow: ([f32; 2], f32, Color),
    pub opacity: f32,
    pub through: bool,
    pub color: Color,
    pub size: f32,
    pub weight: f32,
    pub line: f32,
    pub spacing: f32,
    pub upper: bool,
    pub stencil: bool,
    pub finish: u32,
    pub text: Align,
    pub wrap: bool,
    pub face: u8,
    pub clip: [u8; 2],
    pub bar: f32,
    pub bar_color: [Color; 2],
    pub accent: Color,
    pub picture: u16,
    pub cell: [f32; 2],
    pub frame: [i32; 2],
    pub fit: Fit,
    pub tile: bool,
    pub whole: bool,
    pub stroke: Color,
    pub thick: f32,
    pub dash: [f32; 2],
    pub fill: Color,
}

pub const PLAIN: Style = Style {
    shown: true,
    floating: false,
    flex: false,
    way: Way::Row,
    gap: 0.0,
    justify: Align::Start,
    items: Align::Stretch,
    own: None,
    grow: 0.0,
    width: Size::Auto,
    height: Size::Auto,
    least: [Size::Auto; 2],
    most: [Size::Auto; 2],
    place: [Size::Auto; 4],
    margin: [0.0; 4],
    padding: [0.0; 4],
    border: 0.0,
    border_color: [[0.0; 4]; 4],
    radius: 0.0,
    back: [[0.0; 4]; 2],
    shadow: ([0.0; 2], 0.0, [0.0; 4]),
    opacity: 1.0,
    through: false,
    color: [1.0; 4],
    size: 16.0,
    weight: 400.0,
    line: 1.3,
    spacing: 0.0,
    upper: false,
    stencil: false,
    finish: 0,
    text: Align::Start,
    wrap: true,
    face: 0,
    clip: [0; 2],
    bar: 12.0,
    bar_color: [[0.35, 0.4, 0.3, 1.0], [0.1, 0.12, 0.09, 1.0]],
    accent: [0.5, 0.5, 0.3, 1.0],
    picture: 0,
    cell: [0.0; 2],
    frame: [0, -1],
    fit: Fit::Own,
    tile: true,
    whole: false,
    stroke: [0.0; 4],
    thick: 1.0,
    dash: [0.0; 2],
    fill: [0.0; 4],
};

impl Style {
    pub fn flow(&self) -> Way {
        if self.flex { self.way } else { Way::Column }
    }

    pub fn inherit(from: &Style) -> Style {
        Style {
            color: from.color,
            size: from.size,
            weight: from.weight,
            line: from.line,
            spacing: from.spacing,
            upper: from.upper,
            stencil: from.stencil,
            text: from.text,
            wrap: from.wrap,
            face: from.face,
            bar: from.bar,
            bar_color: from.bar_color,
            accent: from.accent,
            whole: from.whole,
            stroke: from.stroke,
            thick: from.thick,
            dash: from.dash,
            fill: from.fill,
            ..PLAIN
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Simple {
    pub tag: Option<String>,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub hover: bool,
    pub active: bool,
    pub disabled: bool,
    pub focus: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub name: String,
    pub line: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face {
    pub name: String,
    pub line: usize,
    pub source: String,
    pub cell: [f32; 2],
    pub letters: String,
    pub even: bool,
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub parts: Vec<(bool, Simple)>,
    pub rank: (usize, usize, usize),
    pub settings: Vec<Setting>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    Shown(bool),
    Floating(bool),
    Flex(bool),
    Way(Way),
    Gap(f32),
    Justify(Align),
    Items(Align),
    Own(Option<Align>),
    Grow(f32),
    Width(Size),
    Height(Size),
    Least(usize, Size),
    Most(usize, Size),
    Place(usize, Size),
    Margin(usize, f32),
    Padding(usize, f32),
    Border(f32),
    BorderColor([Color; 4]),
    Radius(f32),
    Back([Color; 2]),
    Shadow([f32; 2], f32, Color),
    Opacity(f32),
    Through(bool),
    Color(Color),
    FontSize(f32),
    Weight(f32),
    Line(f32),
    Spacing(f32),
    Upper(bool),
    Stencil(bool),
    Finish(u32),
    Text(Align),
    Wrap(bool),
    Face(u8),
    Clip(usize, u8),
    Bar(f32),
    BarColor([Color; 2]),
    Accent(Color),
    Picture(u16),
    Cell([f32; 2]),
    Frame([i32; 2]),
    Fit(Fit),
    Tile(bool),
    Whole(bool),
    Stroke(Color),
    Thick(f32),
    Dash([f32; 2]),
    Fill(Color),
}

impl Setting {
    pub fn apply(&self, s: &mut Style) {
        match *self {
            Setting::Shown(v) => s.shown = v,
            Setting::Floating(v) => s.floating = v,
            Setting::Flex(v) => s.flex = v,
            Setting::Way(v) => s.way = v,
            Setting::Gap(v) => s.gap = v,
            Setting::Justify(v) => s.justify = v,
            Setting::Items(v) => s.items = v,
            Setting::Own(v) => s.own = v,
            Setting::Grow(v) => s.grow = v,
            Setting::Width(v) => s.width = v,
            Setting::Height(v) => s.height = v,
            Setting::Least(i, v) => s.least[i] = v,
            Setting::Most(i, v) => s.most[i] = v,
            Setting::Place(i, v) => s.place[i] = v,
            Setting::Margin(i, v) => s.margin[i] = v,
            Setting::Padding(i, v) => s.padding[i] = v,
            Setting::Border(v) => s.border = v,
            Setting::BorderColor(v) => s.border_color = v,
            Setting::Radius(v) => s.radius = v,
            Setting::Back(v) => s.back = v,
            Setting::Shadow(a, b, c) => s.shadow = (a, b, c),
            Setting::Opacity(v) => s.opacity = v,
            Setting::Through(v) => s.through = v,
            Setting::Color(v) => s.color = v,
            Setting::FontSize(v) => s.size = v,
            Setting::Weight(v) => s.weight = v,
            Setting::Line(v) => s.line = v,
            Setting::Spacing(v) => s.spacing = v,
            Setting::Upper(v) => s.upper = v,
            Setting::Stencil(v) => s.stencil = v,
            Setting::Finish(v) => s.finish = v,
            Setting::Text(v) => s.text = v,
            Setting::Wrap(v) => s.wrap = v,
            Setting::Face(v) => s.face = v,
            Setting::Clip(i, v) => s.clip[i] = v,
            Setting::Bar(v) => s.bar = v,
            Setting::BarColor(v) => s.bar_color = v,
            Setting::Accent(v) => s.accent = v,
            Setting::Picture(v) => s.picture = v,
            Setting::Cell(v) => s.cell = v,
            Setting::Frame(v) => s.frame = v,
            Setting::Fit(v) => s.fit = v,
            Setting::Tile(v) => s.tile = v,
            Setting::Whole(v) => s.whole = v,
            Setting::Stroke(v) => s.stroke = v,
            Setting::Thick(v) => s.thick = v,
            Setting::Dash(v) => s.dash = v,
            Setting::Fill(v) => s.fill = v,
        }
    }
}

#[derive(Default)]
pub struct Sheet {
    pub rules: Vec<Rule>,
    pub names: Vec<(String, String)>,
    pub links: Vec<Link>,
    pub faces: Vec<Face>,
}

const NAMED: [(&str, u32); 14] = [
    ("white", 0xffffffff), ("black", 0x000000ff), ("transparent", 0), ("red", 0xff0000ff), ("green", 0x008000ff), ("blue", 0x0000ffff),
    ("yellow", 0xffff00ff), ("orange", 0xffa500ff), ("gray", 0x808080ff), ("grey", 0x808080ff), ("tan", 0xd2b48cff), ("gold", 0xffd700ff),
    ("silver", 0xc0c0c0ff), ("brown", 0xa52a2aff),
];

pub fn color(text: &str) -> Option<Color> {
    let text = text.trim();
    let split = |v: u32| [24, 16, 8, 0].map(|s| (v >> s & 255) as f32 / 255.0);
    if let Some(hex) = text.strip_prefix('#') {
        if !hex.is_ascii() {
            return None;
        }
        let v = u32::from_str_radix(hex, 16).ok()?;
        let wide = |v: u32, n: u32| (0..n).fold(0, |all, i| all << 8 | (v >> ((n - 1 - i) * 4) & 15) * 17);
        return match hex.len() {
            3 => Some(split(wide(v, 3) << 8 | 255)),
            4 => Some(split(wide(v, 4))),
            6 => Some(split(v << 8 | 255)),
            8 => Some(split(v)),
            _ => None,
        };
    }
    if let Some(inside) = text.strip_prefix("rgba(").or(text.strip_prefix("rgb(")).and_then(|t| t.strip_suffix(')')) {
        let mut out = [0.0, 0.0, 0.0, 1.0];
        let mut count = 0;
        for part in inside.split([',', '/', ' ']).filter(|p| !p.is_empty()) {
            let whole = part.strip_suffix('%');
            let v: f32 = whole.unwrap_or(part).parse().ok()?;
            let slot = out.get_mut(count)?;
            *slot = if whole.is_some() { v / 100.0 } else if count < 3 { v / 255.0 } else { v }.clamp(0.0, 1.0);
            count += 1;
        }
        return (count >= 3).then_some(out);
    }
    NAMED.iter().find(|n| n.0.eq_ignore_ascii_case(text)).map(|n| split(n.1))
}

fn number(text: &str) -> Option<f32> {
    text.trim().parse::<f32>().ok().filter(|v| v.is_finite() && v.abs() < 1e6)
}

fn length(text: &str) -> Option<f32> {
    let text = text.trim();
    match text.strip_suffix("px") {
        Some(n) => number(n),
        None => number(text).filter(|v| *v == 0.0),
    }
}

fn size(text: &str) -> Option<Size> {
    let text = text.trim();
    let ending = |end: &str| text.strip_suffix(end).and_then(number).map(|v| v / 100.0);
    if text == "auto" || text == "none" {
        return Some(Size::Auto);
    }
    length(text).map(Size::Px).or(ending("%").map(Size::Part)).or(ending("vw").map(Size::Wide)).or(ending("vh").map(Size::High))
}

fn align(text: &str) -> Option<Align> {
    Some(match text.trim() {
        "start" | "flex-start" | "left" => Align::Start,
        "center" => Align::Center,
        "end" | "flex-end" | "right" => Align::End,
        "stretch" => Align::Stretch,
        "space-between" => Align::Between,
        "space-around" | "space-evenly" => Align::Around,
        _ => return None,
    })
}

fn split(text: &str, by: impl Fn(char) -> bool) -> Vec<&str> {
    let mut deep = 0;
    let mut from = 0;
    let mut out = Vec::new();
    for (i, c) in text.char_indices() {
        match c {
            '(' => deep += 1,
            ')' => deep -= 1,
            _ if deep == 0 && by(c) => {
                out.push(&text[from..i]);
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&text[from..]);
    out.into_iter().map(str::trim).filter(|s| !s.is_empty()).collect()
}

fn sides(value: &str, make: impl Fn(usize, f32) -> Setting) -> Option<Vec<Setting>> {
    let v: Vec<f32> = value.split_whitespace().map(length).collect::<Option<_>>()?;
    let all = match v[..] {
        [a] => [a; 4],
        [a, b] => [a, b, a, b],
        [a, b, c] => [a, b, c, b],
        [a, b, c, d] => [a, b, c, d],
        _ => return None,
    };
    Some((0..4).map(|i| make(i, all[i])).collect())
}

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

fn quoted(text: &str) -> String {
    let inside = ['"', '\''].iter().find_map(|q| text.strip_prefix(*q)?.strip_suffix(*q)).unwrap_or(text);
    inside.chars().map(|c| match c as u32 {
        v @ 0xf000..=0xf07f => char::from_u32(v - 0xf000).unwrap_or(c),
        _ => c,
    }).collect()
}

fn address(value: &str) -> Option<String> {
    let inside = value.strip_prefix("url(")?.strip_suffix(')')?.trim();
    Some(quoted(inside)).filter(|n| !n.is_empty() && n.len() < 200)
}

fn pair(value: &str) -> Option<[f32; 2]> {
    let v: Vec<f32> = value.split_whitespace().map(length).collect::<Option<_>>()?;
    match v[..] {
        [a] => Some([a, a]),
        [a, b] => Some([a, b]),
        _ => None,
    }
}

fn flow(value: &str) -> Option<u8> {
    ["visible", "hidden", "scroll", "auto"].iter().position(|n| *n == value).map(|n| n as u8)
}

fn picture(value: &str, line: usize, links: &mut Vec<Link>) -> Option<Setting> {
    let name = address(value)?;
    let n = links.iter().position(|l| l.name == name).unwrap_or(links.len());
    if n == links.len() {
        links.push(Link { name, line });
    }
    (n < 1000).then_some(Setting::Picture(n as u16 + 1))
}

fn face(settings: &[(usize, &str)], problems: &mut Vec<Problem>, line: &impl Fn(usize) -> usize, start: usize) -> Option<Face> {
    let mut out = Face { line: line(start), ..Default::default() };
    for (at, part) in settings {
        let (name, value) = part.split_once(':').unwrap_or((part, ""));
        let (name, value) = (name.trim(), value.trim());
        let good = match name {
            "font-family" => {
                out.name = quoted(value);
                !out.name.is_empty()
            }
            "src" => address(value).map(|v| out.source = v).is_some(),
            "sprite-cell" => pair(value).filter(|c| c.iter().all(|v| *v >= 1.0 && v.fract() == 0.0)).map(|v| out.cell = v).is_some(),
            "letters" => {
                out.letters = quoted(value).replace("\\\"", "\"").replace("\\\\", "\\");
                !out.letters.is_empty() && out.letters.chars().count() <= 2000
            }
            "letter-width" => {
                out.even = value == "even";
                matches!(value, "even" | "own")
            }
            _ => {
                problems.push(Problem { line: line(*at), says: format!("a font has no setting called {name}") });
                continue;
            }
        };
        if !good {
            problems.push(Problem { line: line(*at), says: format!("{name} doesn't understand \"{}\"", quoted(value)) });
        }
    }
    let lacks = if out.name.is_empty() { "font-family" } else if out.source.is_empty() { "src: url(...)" } else { return Some(out) };
    problems.push(Problem { line: line(start), says: format!("this font needs a {lacks}") });
    None
}

fn setting(name: &str, value: &str, line: usize, links: &mut Vec<Link>, faces: &[Face]) -> Result<Vec<Setting>, bool> {
    let one = |s: Option<Setting>| s.map(|s| vec![s]).ok_or(true);
    if let Some(i) = SIDES.iter().position(|s| *s == name) {
        return one(size(value).map(|v| Setting::Place(i, v)));
    }
    if let Some((kind, side)) = name.split_once('-')
        && let Some(i) = SIDES.iter().position(|s| *s == side)
        && matches!(kind, "margin" | "padding")
    {
        return one(length(value).map(|v| if kind == "margin" { Setting::Margin(i, v) } else { Setting::Padding(i, v.max(0.0)) }));
    }
    match name {
        "display" => match value {
            "none" => Ok(vec![Setting::Shown(false)]),
            "flex" => Ok(vec![Setting::Shown(true), Setting::Flex(true)]),
            "block" => Ok(vec![Setting::Shown(true), Setting::Flex(false)]),
            _ => Err(true),
        },
        "position" => match value {
            "absolute" => Ok(vec![Setting::Floating(true)]),
            "static" | "relative" => Ok(vec![Setting::Floating(false)]),
            _ => Err(true),
        },
        "flex-direction" => match value {
            "row" => Ok(vec![Setting::Way(Way::Row)]),
            "column" => Ok(vec![Setting::Way(Way::Column)]),
            _ => Err(true),
        },
        "gap" => one(length(value).map(|v| Setting::Gap(v.max(0.0)))),
        "justify-content" => one(align(value).map(Setting::Justify)),
        "align-items" => one(align(value).map(Setting::Items)),
        "align-self" => if value == "auto" { Ok(vec![Setting::Own(None)]) } else { one(align(value).map(|v| Setting::Own(Some(v)))) },
        "flex-grow" | "flex" => one(number(value).map(|v| Setting::Grow(v.max(0.0)))),
        "width" => one(size(value).map(Setting::Width)),
        "height" => one(size(value).map(Setting::Height)),
        "min-width" => one(size(value).map(|v| Setting::Least(0, v))),
        "min-height" => one(size(value).map(|v| Setting::Least(1, v))),
        "max-width" => one(size(value).map(|v| Setting::Most(0, v))),
        "max-height" => one(size(value).map(|v| Setting::Most(1, v))),
        "margin" => sides(value, Setting::Margin).ok_or(true),
        "padding" => sides(value, |i, v| Setting::Padding(i, v.max(0.0))).ok_or(true),
        "border" => {
            if value == "none" {
                return Ok(vec![Setting::Border(0.0)]);
            }
            let mut out = Vec::new();
            for part in split(value, char::is_whitespace) {
                match (length(part), color(part)) {
                    (Some(v), _) => out.push(Setting::Border(v.max(0.0))),
                    (_, Some(c)) => out.push(Setting::BorderColor([c; 4])),
                    _ if part == "solid" => {}
                    _ => return Err(true),
                }
            }
            Ok(out)
        }
        "border-width" => one(length(value).map(|v| Setting::Border(v.max(0.0)))),
        "border-color" => {
            let c: Vec<Color> = split(value, char::is_whitespace).into_iter().map(color).collect::<Option<_>>().ok_or(true)?;
            one(match c[..] {
                [a] => Some([a; 4]),
                [a, b] => Some([a, b, a, b]),
                [a, b, c] => Some([a, b, c, b]),
                [a, b, c, d] => Some([a, b, c, d]),
                _ => None,
            }.map(Setting::BorderColor))
        }
        "border-radius" => one(length(value).map(|v| Setting::Radius(v.max(0.0)))),
        "background" | "background-color" => {
            if value == "none" {
                return Ok(vec![Setting::Back([[0.0; 4]; 2])]);
            }
            if let Some(inside) = value.strip_prefix("linear-gradient(").and_then(|v| v.strip_suffix(')')) {
                let mut parts = split(inside, |c| c == ',');
                if parts.first().is_some_and(|p| *p == "to bottom" || *p == "180deg") {
                    parts.remove(0);
                }
                return match parts[..] {
                    [a, b] => match (color(a), color(b)) {
                        (Some(a), Some(b)) => Ok(vec![Setting::Back([a, b])]),
                        _ => Err(true),
                    },
                    _ => Err(true),
                };
            }
            if value.starts_with("url(") {
                return one(picture(value, line, links));
            }
            one(color(value).map(|c| Setting::Back([c; 2])))
        }
        "background-image" => if value == "none" { Ok(vec![Setting::Picture(0)]) } else { one(picture(value, line, links)) },
        "background-size" | "object-fit" => one(match value {
            "fill" | "stretch" => Some(Fit::Fill),
            "contain" => Some(Fit::Contain),
            "cover" => Some(Fit::Cover),
            "none" | "auto" => Some(Fit::Own),
            _ => {
                let v: Vec<&str> = value.split_whitespace().collect();
                match v[..] {
                    [a] => size(a).map(|a| Fit::Sized([a, Size::Auto])),
                    [a, b] => size(a).zip(size(b)).map(|(a, b)| Fit::Sized([a, b])),
                    _ => None,
                }
            }
        }.map(Setting::Fit)),
        "background-repeat" => match value {
            "repeat" => Ok(vec![Setting::Tile(true)]),
            "no-repeat" => Ok(vec![Setting::Tile(false)]),
            _ => Err(true),
        },
        "image-rendering" => match value {
            "auto" | "pixelated" => Ok(vec![Setting::Whole(false)]),
            "crisp-edges" => Ok(vec![Setting::Whole(true)]),
            _ => Err(true),
        },
        "sprite-cell" => one(pair(value).filter(|c| c.iter().all(|v| *v >= 1.0)).map(Setting::Cell)),
        "sprite-frame" => {
            let v: Option<Vec<i32>> = value.split_whitespace().map(|v| v.parse().ok().filter(|v| (0..=99999).contains(v))).collect();
            one(match v.ok_or(true)?[..] {
                [n] => Some([n, -1]),
                [x, y] => Some([x, y]),
                _ => None,
            }.map(Setting::Frame))
        }
        "overflow" => flow(value).map(|v| vec![Setting::Clip(0, v), Setting::Clip(1, v)]).ok_or(true),
        "overflow-x" => one(flow(value).map(|v| Setting::Clip(0, v))),
        "overflow-y" => one(flow(value).map(|v| Setting::Clip(1, v))),
        "scrollbar-width" => one(if value == "none" { Some(0.0) } else { length(value) }.map(|v| Setting::Bar(v.clamp(0.0, 60.0)))),
        "scrollbar-color" => match split(value, char::is_whitespace)[..] {
            [a, b] => one(color(a).zip(color(b)).map(|(a, b)| Setting::BarColor([a, b]))),
            _ => Err(true),
        },
        "accent-color" => one(color(value).map(Setting::Accent)),
        "stroke" => one(if value == "none" { Some([0.0; 4]) } else { color(value) }.map(Setting::Stroke)),
        "stroke-width" => one(length(value).or(number(value)).map(|v| Setting::Thick(v.clamp(0.0, 200.0)))),
        "stroke-dasharray" => one(if value == "none" { Some([0.0; 2]) } else { pair(&value.replace(',', " ")) }.map(|v| Setting::Dash(v.map(|v| v.max(0.0))))),
        "fill" => one(if value == "none" { Some([0.0; 4]) } else { color(value) }.map(Setting::Fill)),
        "box-shadow" => {
            if value == "none" {
                return Ok(vec![Setting::Shadow([0.0; 2], 0.0, [0.0; 4])]);
            }
            let parts = split(value, char::is_whitespace);
            match parts[..] {
                [x, y, blur, tint] => match (length(x), length(y), length(blur), color(tint)) {
                    (Some(x), Some(y), Some(b), Some(c)) => Ok(vec![Setting::Shadow([x, y], b.max(0.0), c)]),
                    _ => Err(true),
                },
                _ => Err(true),
            }
        }
        "opacity" => one(number(value).map(|v| Setting::Opacity(v.clamp(0.0, 1.0)))),
        "pointer-events" => match value {
            "none" => Ok(vec![Setting::Through(true)]),
            "auto" => Ok(vec![Setting::Through(false)]),
            _ => Err(true),
        },
        "color" => one(color(value).map(Setting::Color)),
        "font-size" => one(length(value).filter(|v| *v >= 1.0 && *v <= 500.0).map(Setting::FontSize)),
        "font-weight" => match value {
            "normal" => Ok(vec![Setting::Weight(400.0)]),
            "bold" => Ok(vec![Setting::Weight(700.0)]),
            _ => one(number(value).map(|v| Setting::Weight(v.clamp(100.0, 1000.0)))),
        },
        "line-height" => one(number(value).map(|v| Setting::Line(v.clamp(0.5, 5.0)))),
        "letter-spacing" => one(length(value).map(Setting::Spacing)),
        "text-transform" => match value {
            "uppercase" => Ok(vec![Setting::Upper(true)]),
            "none" => Ok(vec![Setting::Upper(false)]),
            _ => Err(true),
        },
        "font-family" => match value {
            "stencil" => Ok(vec![Setting::Stencil(true), Setting::Face(0)]),
            "plain" => Ok(vec![Setting::Stencil(false), Setting::Face(0)]),
            _ => {
                let name = quoted(value);
                one(faces.iter().rposition(|f| f.name == name).map(|n| Setting::Face(n as u8 + 1))).map(|mut s| {
                    s.push(Setting::Stencil(false));
                    s
                })
            }
        },
        "appearance" => one(["none", "casing", "plate", "crate", "stripes"].iter().position(|n| *n == value).map(|n| Setting::Finish(if n == 0 { 0 } else { n as u32 + 2 }))),
        "text-align" => one(align(value).map(Setting::Text)),
        "white-space" => match value {
            "nowrap" => Ok(vec![Setting::Wrap(false)]),
            "normal" => Ok(vec![Setting::Wrap(true)]),
            _ => Err(true),
        },
        _ => Err(false),
    }
}

fn simple(text: &str) -> Option<Simple> {
    let mut out = Simple::default();
    let mut rest = text;
    while !rest.is_empty() {
        let kind = rest.chars().next().unwrap();
        let from = if matches!(kind, '.' | '#' | ':') { 1 } else { 0 };
        let end = rest[from..].find(['.', '#', ':']).map_or(rest.len(), |e| e + from);
        let name = rest[from..end].to_string();
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '*')) {
            return None;
        }
        match kind {
            '.' => out.classes.push(name),
            '#' => out.id = Some(name),
            ':' => match name.as_str() {
                "hover" => out.hover = true,
                "active" => out.active = true,
                "disabled" => out.disabled = true,
                "focus" => out.focus = true,
                _ => return None,
            },
            '*' => {}
            _ => out.tag = Some(name),
        }
        rest = &rest[end..];
    }
    Some(out)
}

fn selector(text: &str) -> Option<Vec<(bool, Simple)>> {
    let spaced = text.replace('>', " > ");
    let mut out: Vec<(bool, Simple)> = Vec::new();
    let mut direct = false;
    for word in spaced.split_whitespace() {
        if word == ">" {
            if direct || out.is_empty() {
                return None;
            }
            direct = true;
        } else {
            out.push((direct, simple(word)?));
            direct = false;
        }
    }
    (!out.is_empty() && !direct).then_some(out)
}

fn string_end(text: &str, quote: char) -> Option<usize> {
    let mut skip = false;
    for (i, c) in text.char_indices() {
        match c {
            _ if skip => skip = false,
            '\\' => skip = true,
            '\n' => return None,
            _ if c == quote => return Some(i),
            _ => {}
        }
    }
    None
}

fn tidy(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['/', '"', '\'']) {
        clean.push_str(&rest[..at]);
        rest = &rest[at..];
        let first = rest.chars().next().unwrap();
        if rest.starts_with("/*") {
            let end = rest.find("*/").map_or(rest.len(), |e| e + 2);
            clean.extend(rest[..end].chars().filter(|c| *c == '\n'));
            rest = &rest[end..];
        } else if let Some(end) = Some(first).filter(|c| *c != '/').and_then(|c| string_end(&rest[1..], c)) {
            clean.push(first);
            clean.extend(rest[1..end + 1].chars().map(|c| if matches!(c, '{' | '}' | ';' | ':' | '(' | ')' | ',') { char::from_u32(0xf000 + c as u32).unwrap_or(c) } else { c }));
            clean.push(first);
            rest = &rest[end + 2..];
        } else {
            clean.push(first);
            rest = &rest[1..];
        }
    }
    clean.push_str(rest);
    clean
}

pub fn parse(text: &str, problems: &mut Vec<Problem>) -> Sheet {
    let clean = tidy(text);

    let ends: Vec<usize> = clean.match_indices('\n').map(|(at, _)| at).collect();
    let line = |at: usize| ends.partition_point(|end| *end < at) + 1;
    let first = |from: usize| from + clean[from..].len() - clean[from..].trim_start().len();
    let mut blocks = Vec::new();
    let mut at = 0;
    while let Some(open) = clean[at..].find('{') {
        let Some(close) = clean[at + open..].find('}') else {
            problems.push(Problem { line: line(first(at)), says: "this rule needs a } at the end".into() });
            break;
        };
        blocks.push((at, at + open, at + open + close));
        at += open + close + 1;
    }
    if !clean[at..].trim().is_empty() && !clean[at..].contains('{') {
        problems.push(Problem { line: line(first(at)), says: "this isn't part of any rule".into() });
    }

    let mut sheet = Sheet::default();
    let pairs = |open: usize, close: usize| {
        let mut out = Vec::new();
        let mut from = open + 1;
        for part in clean[open + 1..close].split(';') {
            if !part.trim().is_empty() {
                out.push((first(from), part.trim()));
            }
            from += part.len() + 1;
        }
        out
    };
    for &(_, open, close) in &blocks {
        for (_, pair) in pairs(open, close) {
            if let Some((name, value)) = pair.split_once(':')
                && name.trim().starts_with("--")
            {
                sheet.names.push((name.trim().to_string(), value.trim().to_string()));
            }
        }
    }
    for &(start, open, close) in blocks.iter().filter(|b| clean[b.0..b.1].trim() == "@font-face") {
        if sheet.faces.len() >= 32 {
            problems.push(Problem { line: line(first(start)), says: "there are too many fonts. The most is 32".into() });
            break;
        }
        sheet.faces.extend(face(&pairs(open, close), problems, &line, first(start)));
    }
    let mut links = Vec::new();
    for (order, &(start, open, close)) in blocks.iter().enumerate() {
        if clean[start..open].trim() == "@font-face" {
            continue;
        }
        let mut settings = Vec::new();
        for (at, pair) in pairs(open, close) {
            let Some((name, value)) = pair.split_once(':') else {
                problems.push(Problem { line: line(at), says: format!("\"{}\" needs a : between the name and the value", pair.lines().next().unwrap_or("")) });
                continue;
            };
            let name = name.trim();
            if name.starts_with("--") {
                continue;
            }
            let Some(value) = sheet.expand(value.trim()) else {
                problems.push(Problem { line: line(at), says: format!("{name} uses a var() that isn't set anywhere") });
                continue;
            };
            match setting(name, &value, line(at), &mut links, &sheet.faces) {
                Ok(s) => settings.extend(s),
                Err(true) => problems.push(Problem { line: line(at), says: format!("{name} doesn't understand \"{}\"", quoted(&value)) }),
                Err(false) => problems.push(Problem { line: line(at), says: format!("{name} isn't supported") }),
            }
        }
        for name in clean[start..open].split(',') {
            if name.trim() == ":root" {
                continue;
            }
            let Some(parts) = selector(name) else {
                problems.push(Problem { line: line(first(start)), says: format!("\"{}\" isn't a selector this game knows", name.trim()) });
                continue;
            };
            let mut rank = (0, 0, order);
            for (_, s) in &parts {
                rank.0 += s.id.is_some() as usize * 100 + s.classes.len() + (s.hover as usize) + (s.active as usize) + (s.disabled as usize) + (s.focus as usize);
                rank.1 += s.tag.is_some() as usize;
            }
            sheet.rules.push(Rule { parts, rank, settings: settings.clone() });
        }
    }
    sheet.links = links;
    sheet.rules.sort_by_key(|r| r.rank);
    sheet
}

impl Sheet {
    pub fn named(&self, name: &str) -> Option<&str> {
        self.names.iter().rev().find(|n| n.0 == name).map(|n| n.1.as_str())
    }

    fn expand(&self, value: &str) -> Option<String> {
        let mut value = value.to_string();
        for _ in 0..16 {
            let Some(at) = value.find("var(") else { return Some(value) };
            let end = at + value[at..].find(')')?;
            let inside = self.named(value[at + 4..end].trim())?.to_string();
            value.replace_range(at..=end, &inside);
            if value.len() > 4000 {
                return None;
            }
        }
        None
    }

    pub fn color(&self, name: &str) -> Option<Color> {
        color(&self.expand(self.named(name)?)?)
    }
}
