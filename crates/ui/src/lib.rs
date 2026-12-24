pub mod css;
pub mod draw;
pub mod edit;
pub mod font;
pub mod markup;
mod paint;
pub mod picture;
mod touch;
mod values;

use css::{AUTO, Align, Color, Fit, PLAIN, SCROLL, Sheet, Simple, Size, Style, Way};
use edit::{Edit, Number};
use font::{Bitmap, Font};
use markup::{Child, Document, Piece};
use paint::{Bar, Caret, Slot, within};
use picture::{Atlas, Store};
use std::ops::Range;
pub use values::{Row, Values};

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub line: usize,
    pub says: String,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub low: [f32; 2],
    pub size: [f32; 2],
    pub data: [f32; 4],
    pub back: [u32; 2],
    pub edge: u32,
    pub kind: u32,
    pub clip: [u32; 2],
}

const BOX: u32 = 0;
const GLYPH: u32 = 1;
const SHADOW: u32 = 2;
const CASING: u32 = 3;
const PLATE: u32 = 4;
const PICTURE: u32 = 7;
const LINE: u32 = 8;
const TRIANGLE: u32 = 9;
const MOST_NODES: usize = 8000;
const MOST_UNDER: usize = 4096;
pub const EVERYWHERE: [f32; 4] = [-1e9, -1e9, 1e9, 1e9];
const INLINE: [&str; 3] = ["b", "span", "br"];

fn pack(c: Color, fade: f32) -> u32 {
    let [r, g, b, a] = [c[0], c[1], c[2], c[3] * fade].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32);
    r | g << 8 | b << 16 | a << 24
}

fn pack_clip(c: [f32; 4]) -> [u32; 2] {
    let c = c.map(|v| v.clamp(0.0, 65535.0) as u32);
    [c[0] | c[1] << 16, c[2] | c[3] << 16]
}

impl Quad {
    pub fn fill(low: [f32; 2], size: [f32; 2], radius: f32, color: Color) -> Quad {
        Quad { low, size, data: [radius, 0.0, 0.0, 0.0], back: [pack(color, 1.0); 2], edge: 0, kind: BOX, clip: [0, u32::MAX] }
    }

    pub fn frame(low: [f32; 2], size: [f32; 2], border: f32, back: Color, edge: Color) -> Quad {
        Quad { data: [0.0, border, 0.0, 0.0], edge: pack(edge, 1.0), ..Quad::fill(low, size, 0.0, back) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Box,
    Inline,
    Words,
    Shape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Plain,
    Image,
    Field(usize),
    Slide(usize),
    Canvas(usize),
    Ground,
    Shape(usize),
}

enum Extra {
    Field { value: Range<usize>, hint: Range<usize>, name: Range<usize>, number: Option<Number>, most: usize },
    Slide { value: f64, name: Range<usize>, number: Number },
    Canvas { name: Range<usize> },
    Shape { tag: &'static str, numbers: Range<usize>, words: Range<usize>, lift: f32 },
}

struct View {
    node: usize,
    rect: [f32; 4],
    extent: [f32; 2],
    bars: [bool; 2],
}

fn spare(v: &View, axis: usize) -> f32 {
    (v.extent[axis] - v.rect[2 + axis]).max(0.0)
}

#[derive(Clone)]
struct Node {
    kind: Kind,
    element: usize,
    row: Row,
    parent: Option<usize>,
    first: Option<usize>,
    last: Option<usize>,
    next: Option<usize>,
    style: Style,
    classes: Range<usize>,
    runs: Range<usize>,
    rect: [f32; 4],
    want: [f32; 2],
    hover: bool,
    active: bool,
    focus: bool,
    enabled: bool,
    what: What,
    picture: u16,
    view: Option<usize>,
    seen: [f32; 4],
    clip: [f32; 4],
}

#[derive(Clone, Copy)]
struct Mark {
    c: char,
    x: f32,
    wide: f32,
    node: usize,
}

type Key = (usize, Row);

#[derive(Debug, PartialEq)]
pub enum Hit<'a> {
    Nothing,
    Panel,
    Action(&'a str),
    Map([f32; 2]),
    Area(&'a str, [f32; 2]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub low: [f32; 2],
    pub size: [f32; 2],
    pub clip: [f32; 4],
}

pub struct Ui {
    pub hidden: bool,
    font: Font,
    doc: Document,
    sheet: Sheet,
    guard: Sheet,
    own: usize,
    guarding: bool,
    main: usize,
    pub values: Values,
    pub quads: Vec<Quad>,
    pub version: u64,
    pub missing: Vec<Problem>,
    nodes: Vec<Node>,
    drawn: Vec<usize>,
    runs: Vec<(usize, Range<usize>)>,
    words: String,
    marks: Vec<Mark>,
    lines: Vec<(Range<usize>, f32, f32)>,
    hot: Vec<usize>,
    held: Vec<usize>,
    hover: Option<Key>,
    active: Option<Key>,
    action: String,
    window: [f32; 2],
    space: [f32; 2],
    scale: f32,
    stale: bool,
    store: Store,
    atlas: Option<Atlas>,
    faces: Vec<Bitmap>,
    links: Vec<u16>,
    extras: Vec<Extra>,
    numbers: Vec<Size>,
    views: Vec<View>,
    scrolls: Vec<(Key, [f32; 2])>,
    bars: Vec<Bar>,
    slots: Vec<Slot>,
    ground: Vec<(usize, f32)>,
    grab: touch::Grab,
    edit: Option<Edit>,
    caret: Option<Caret>,
    said: Vec<(String, String)>,
    typed: bool,
    since: f32,
    moved: bool,
    wanted: Option<(String, usize)>,
}

fn truth(v: &str) -> bool {
    !matches!(v, "" | "0" | "no")
}

#[derive(PartialEq)]
enum Climb {
    Found,
    Higher,
    Never,
}

impl Ui {
    pub fn new(font: Font) -> Ui {
        Ui {
            font,
            doc: Document::default(),
            sheet: Sheet::default(),
            guard: Sheet::default(),
            own: usize::MAX,
            hidden: false,
            guarding: false,
            main: 0,
            values: Values::default(),
            quads: Vec::new(),
            version: 0,
            missing: Vec::new(),
            nodes: Vec::new(),
            drawn: Vec::new(),
            runs: Vec::new(),
            words: String::new(),
            marks: Vec::new(),
            lines: Vec::new(),
            hot: Vec::new(),
            held: Vec::new(),
            hover: None,
            active: None,
            action: String::new(),
            window: [0.0; 2],
            space: [0.0; 2],
            scale: 1.0,
            stale: true,
            store: Store::default(),
            atlas: None,
            faces: Vec::new(),
            links: Vec::new(),
            extras: Vec::new(),
            numbers: Vec::new(),
            views: Vec::new(),
            scrolls: Vec::new(),
            bars: Vec::new(),
            slots: Vec::new(),
            ground: Vec::new(),
            grab: touch::Grab::None,
            edit: None,
            caret: None,
            said: Vec::new(),
            typed: false,
            since: 0.0,
            moved: false,
            wanted: None,
        }
    }

    pub fn font(&self) -> &Font {
        &self.font
    }

    pub fn dress(&mut self, mut store: Store) -> Vec<String> {
        let (atlas, lost) = store.pack();
        (self.store, self.atlas, self.stale) = (store, Some(atlas), true);
        lost
    }

    pub fn atlas(&mut self) -> Option<Atlas> {
        self.atlas.take()
    }

    pub fn check(&self, sheet: &Sheet, problems: &mut Vec<Problem>) {
        let store = &self.store;
        for link in sheet.links.iter().filter(|l| store.find(&l.name).is_none()) {
            problems.push(Problem { line: link.line, says: format!("there is no picture called \"{}\"", link.name) });
        }
        for face in &sheet.faces {
            if let Err(says) = Bitmap::new(face, store) {
                problems.push(Problem { line: face.line, says });
            }
        }
    }

    pub fn undress(&mut self) {
        (self.store, self.atlas, self.stale) = (Store::default(), None, true);
        self.faces.clear();
        self.links.fill(0);
    }

    pub fn show_row(&mut self, list: &str, row: usize) {
        self.wanted = Some((list.to_string(), row));
    }

    pub fn uses(&self, list: &str) -> bool {
        self.doc.elements.iter().any(|e| e.repeat.as_deref() == Some(list))
    }

    pub fn load(&mut self, layout: &str, style: &str) -> Result<Vec<Problem>, Problem> {
        self.load_with(layout, style, None)
    }

    pub fn load_with(&mut self, layout: &str, style: &str, guard: Option<(&str, &str)>) -> Result<Vec<Problem>, Problem> {
        let mut problems = Vec::new();
        let old = std::mem::replace(&mut self.own, usize::MAX);
        if let Some((own, looks)) = guard {
            let own_from = markup::parse(layout, &mut Vec::new())?.elements.len();
            self.doc = markup::parse(&format!("{layout}\n{own}"), &mut problems)?;
            self.guard = css::parse(looks, &mut Vec::new());
            self.own = own_from;
        } else {
            self.doc = markup::parse(layout, &mut problems)?;
        }
        self.sheet = css::parse(style, &mut problems);
        self.check(&self.sheet, &mut problems);
        self.faces = self.sheet.faces.iter().map(|f| Bitmap::new(f, &self.store).unwrap_or_default()).collect();
        self.links = self.sheet.links.iter().map(|l| self.store.find(&l.name).map_or(0, |n| n as u16 + 1)).collect();
        self.missing.clear();
        (self.edit, self.grab) = (None, touch::Grab::None);
        let own = self.own;
        self.scrolls.retain(|s| s.0.0 >= old && own != usize::MAX);
        self.scrolls.iter_mut().for_each(|s| s.0.0 = s.0.0 - old + own);
        (self.hover, self.active, self.stale) = (None, None, true);
        Ok(problems)
    }

    pub fn color(&self, name: &str) -> Color {
        self.sheet.color(name).unwrap_or([1.0, 0.0, 1.0, 1.0])
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn update(&mut self, window: [f32; 2], scale: f32, mouse: Option<[f32; 2]>, down: bool) -> bool {
        if window != self.window || scale != self.scale {
            (self.window, self.scale, self.stale) = (window, scale, true);
            self.space = window.map(|v| v / scale);
        }
        let mut again = std::mem::take(&mut self.values.changed) | std::mem::take(&mut self.stale);
        if again {
            self.build();
        } else if std::mem::take(&mut self.moved) {
            self.paint();
            again = true;
        }
        if let Some((list, row)) = self.wanted.take()
            && let Some((l, _)) = self.values.list(&list)
            && let Some(n) = self.nodes.iter().position(|n| n.row == Some((l, row)) && self.doc.elements[n.element].repeat.as_ref() == Some(&list))
        {
            self.reveal(n);
            self.paint();
            again = true;
        }
        self.moved = false;
        let over = mouse.and_then(|m| self.over(m)).map(|n| (self.nodes[n].element, self.nodes[n].row));
        let active = if down { self.active.or(over) } else { None };
        if (over, active) != (self.hover, self.active) {
            (self.hover, self.active) = (over, active);
            self.build();
            again = true;
        }
        self.version += again as u64;
        again
    }

    fn over(&self, at: [f32; 2]) -> Option<usize> {
        if self.hidden {
            return None;
        }
        let p = at.map(|v| v / self.scale);
        self.drawn.iter().rev().copied().find(|&n| {
            let node = &self.nodes[n];
            let [x, y, w, h] = node.seen;
            let s = &node.style;
            let scrolls = node.view.is_some_and(|v| self.views[v].bars != [false; 2]);
            let solid = s.back.iter().any(|c| c[3] > 0.0) || s.border > 0.0 || node.picture > 0 || scrolls || matches!(node.what, What::Field(_) | What::Slide(_));
            let e = &self.doc.elements[node.element];
            node.kind == Kind::Box && !s.through && (solid || !e.action.is_empty() || e.tag == "map") && p[0] >= x && p[1] >= y && p[0] < x + w && p[1] < y + h && within(p, node.clip)
        })
    }

    pub fn hit(&mut self, at: [f32; 2]) -> Hit<'_> {
        let Some(mut n) = self.over(at) else { return Hit::Nothing };
        if self.doc.elements[self.nodes[n].element].tag == "map" {
            let [x, y, w, h] = self.nodes[n].seen;
            return Hit::Map([(at[0] / self.scale - x) / w, (at[1] / self.scale - y) / h]);
        }
        loop {
            let node = &self.nodes[n];
            let e = &self.doc.elements[node.element];
            if let What::Canvas(c) = node.what
                && e.action.is_empty()
                && let Extra::Canvas { name } = &self.extras[c]
                && !name.is_empty()
            {
                let [x, y, w, h] = node.seen;
                return Hit::Area(&self.words[name.clone()], [(at[0] / self.scale - x) / w, (at[1] / self.scale - y) / h]);
            }
            if !e.action.is_empty() && !matches!(node.what, What::Field(_) | What::Slide(_)) {
                if !node.enabled {
                    return Hit::Panel;
                }
                self.action.clear();
                fill(&mut self.action, &e.action, &self.values, node.row, e.line, &mut self.missing);
                return Hit::Action(&self.action);
            }
            match node.parent {
                Some(up) => n = up,
                None => return Hit::Panel,
            }
        }
    }

    pub fn map(&self) -> Option<([f32; 2], [f32; 2])> {
        let n = self.drawn.iter().find(|&&n| self.nodes[n].kind == Kind::Box && self.doc.elements[self.nodes[n].element].tag == "map")?;
        let [x, y, w, h] = self.nodes[*n].seen.map(|v| v * self.scale);
        Some(([x, y], [w, h]))
    }

    pub fn canvas(&self, wanted: &str) -> Option<Area> {
        let node = self.drawn.iter().map(|n| &self.nodes[*n]).find(|n| match n.what {
            What::Canvas(c) => matches!(&self.extras[c], Extra::Canvas { name } if self.words[name.clone()] == *wanted),
            _ => false,
        })?;
        let [x, y, w, h] = node.seen.map(|v| (v * self.scale).round());
        let clip = paint::both(self.px(node.clip), [x, y, x + w, y + h]);
        Some(Area { low: [x, y], size: [w, h], clip })
    }

    pub fn place(&self, id: &str) -> Option<[f32; 4]> {
        let n = self.drawn.iter().find(|&&n| self.nodes[n].kind == Kind::Box && self.doc.elements[self.nodes[n].element].id == id)?;
        Some(self.nodes[*n].seen.map(|v| v * self.scale))
    }

    fn build(&mut self) {
        self.nodes.clear();
        self.runs.clear();
        self.words.clear();
        self.extras.clear();
        self.numbers.clear();
        self.views.clear();
        self.hot.clear();
        self.held.clear();
        let doc = std::mem::take(&mut self.doc);
        for (key, chain) in [(self.hover, &mut self.hot), (self.active, &mut self.held)] {
            let mut at = key.map(|k| k.0);
            while let Some(e) = at {
                chain.push(e);
                at = doc.elements.get(e).and_then(|e| e.parent);
            }
        }
        if !doc.elements.is_empty() {
            for guarding in [true, false] {
                if guarding && self.own == usize::MAX {
                    continue;
                }
                self.guarding = guarding;
                self.main = self.node(&doc, 0, None, None, Kind::Box);
                self.fill(&doc, self.main);
                self.arrange(self.main, [0.0, 0.0, self.space[0], self.space[1]]);
            }
        }
        self.doc = doc;
        if let Some(key) = self.edit.as_ref().map(|e| e.key)
            && !self.nodes.iter().any(|n| (n.element, n.row) == key && n.enabled && matches!(n.what, What::Field(_)))
        {
            self.edit = None;
        }
        self.paint();
    }

    fn touched(chain: &[usize], key: Option<Key>, element: usize, row: Row) -> bool {
        key.is_some_and(|k| chain.contains(&element) && (row.is_none() || row == k.1))
    }

    fn node(&mut self, doc: &Document, element: usize, row: Row, parent: Option<usize>, kind: Kind) -> usize {
        let e = &doc.elements[element];
        let from = self.words.len();
        fill(&mut self.words, &e.classes, &self.values, row, e.line, &mut self.missing);
        let base = parent.map_or(PLAIN, |p| Style::inherit(&self.nodes[p].style));
        let n = self.nodes.len();
        let enabled = e.enabled.as_ref().is_none_or(|v| self.ask(v, row, e.line));
        self.nodes.push(Node {
            kind,
            element,
            row,
            parent,
            first: None,
            last: None,
            next: None,
            style: base,
            classes: from..self.words.len(),
            runs: 0..0,
            rect: [0.0; 4],
            want: [0.0; 2],
            hover: Self::touched(&self.hot, self.hover, element, row),
            active: Self::touched(&self.held, self.active, element, row),
            focus: self.edit.as_ref().is_some_and(|f| f.key == (element, row)),
            enabled,
            what: match e.tag.as_str() {
                _ if kind == Kind::Shape => What::Shape(0),
                "img" => What::Image,
                "input" if matches!(e.extra("type"), Some([Piece::Text(t)]) if t == "range") => What::Slide(0),
                "input" => What::Field(0),
                "canvas" if e.extra("over").is_some() => What::Ground,
                "canvas" => What::Canvas(0),
                _ => What::Plain,
            },
            picture: 0,
            view: None,
            seen: [0.0; 4],
            clip: EVERYWHERE,
        });
        let mut style = base;
        if e.tag == "img" {
            (style.fit, style.tile) = (Fit::Fill, false);
        }
        if e.tag == "b" {
            style.weight = 700.0;
        }
        let sheet = if self.guarding { &self.guard } else { &self.sheet };
        for rule in &sheet.rules {
            if self.matches(doc, n, &rule.parts) {
                rule.settings.iter().for_each(|s| s.apply(&mut style));
            }
        }
        if !e.width.is_empty() {
            let from = self.words.len();
            fill(&mut self.words, &e.width, &self.values, row, e.line, &mut self.missing);
            let part = self.words[from..].trim().trim_end_matches('%').parse::<f32>().unwrap_or(0.0);
            self.words.truncate(from);
            style.width = Size::Part(if part.is_finite() { part.clamp(0.0, 100.0) / 100.0 } else { 0.0 });
        }
        if kind == Kind::Shape || self.nodes[n].what == What::Ground {
            style.floating = true;
        }
        if style.picture > 0 || e.tag == "img" || e.tag == "image" {
            self.nodes[n].picture = self.dressed(e.extra("src"), e.extra("frame"), row, e.line, &mut style);
        }
        self.nodes[n].style = style;
        if self.nodes[n].picture > 0 && self.sprite(n).is_none() {
            note(&mut self.missing, format!("there is no frame {} in this picture", style.frame[0]), e.line);
        }
        if style.shown {
            self.extra(doc, n);
        }
        n
    }

    fn suits(&self, doc: &Document, n: usize, s: &Simple) -> bool {
        let node = &self.nodes[n];
        let e = &doc.elements[node.element];
        let has = |c: &String| self.words[node.classes.clone()].split_whitespace().any(|w| w == c);
        s.tag.as_ref().is_none_or(|t| *t == e.tag)
            && s.id.as_ref().is_none_or(|i| *i == e.id)
            && (!s.hover || node.hover && node.enabled)
            && (!s.active || node.active && node.enabled)
            && (!s.disabled || !node.enabled)
            && (!s.focus || node.focus)
            && s.classes.iter().all(has)
    }

    fn matches(&self, doc: &Document, n: usize, parts: &[(bool, Simple)]) -> bool {
        self.climb(doc, n, parts) == Climb::Found
    }

    fn climb(&self, doc: &Document, n: usize, parts: &[(bool, Simple)]) -> Climb {
        let Some(((direct, last), rest)) = parts.split_last() else { return Climb::Found };
        if !self.suits(doc, n, last) {
            return Climb::Higher;
        }
        if rest.is_empty() {
            return Climb::Found;
        }
        let mut up = self.nodes[n].parent;
        while let Some(p) = up {
            match self.climb(doc, p, rest) {
                Climb::Higher if *direct => return Climb::Higher,
                Climb::Higher => up = self.nodes[p].parent,
                sure => return sure,
            }
        }
        Climb::Never
    }

    fn ask(&mut self, what: &str, row: Row, line: usize) -> bool {
        let (name, wanted) = what.strip_prefix('!').map_or((what, true), |n| (n.trim(), false));
        match self.values.get(row, name) {
            Some(v) => truth(v) == wanted,
            None => {
                lost(&mut self.missing, name, line);
                !wanted
            }
        }
    }

    fn link(&mut self, parent: usize, child: usize) {
        match self.nodes[parent].last {
            Some(last) => self.nodes[last].next = Some(child),
            None => self.nodes[parent].first = Some(child),
        }
        self.nodes[parent].last = Some(child);
    }

    fn fill(&mut self, doc: &Document, parent: usize) {
        let (element, row, flex) = (self.nodes[parent].element, self.nodes[parent].row, self.nodes[parent].style.flex);
        if matches!(self.nodes[parent].what, What::Field(_) | What::Slide(_) | What::Shape(_)) {
            return;
        }
        let shapes = matches!(self.nodes[parent].what, What::Canvas(_) | What::Ground);
        let mut words: Option<usize> = None;
        for child in &doc.elements[element].children {
            let own = matches!(child, Child::Element(c) if *c >= self.own);
            if element == 0 && own != self.guarding {
                continue;
            }
            match child {
                Child::Text(pieces) => {
                    self.words(parent, &mut words);
                    self.write(parent, pieces, row, doc.elements[element].line);
                    if flex {
                        self.settle(parent, words.take());
                    }
                }
                Child::Element(c) => {
                    let e = &doc.elements[*c];
                    let inline = !flex && INLINE.contains(&e.tag.as_str()) && e.action.is_empty();
                    if !inline {
                        self.settle(parent, words.take());
                    }
                    self.each(doc, *c, row, |ui, row| {
                        if inline {
                            ui.words(parent, &mut words);
                            ui.inline(doc, *c, row, parent);
                        } else {
                            let shape = shapes && markup::SHAPES.contains(&e.tag.as_str());
                            let n = ui.node(doc, *c, row, Some(parent), if shape { Kind::Shape } else { Kind::Box });
                            if ui.nodes[n].style.shown {
                                ui.link(parent, n);
                                ui.fill(doc, n);
                            }
                        }
                    });
                }
            }
        }
        self.settle(parent, words);
    }

    fn each(&mut self, doc: &Document, element: usize, row: Row, mut then: impl FnMut(&mut Ui, Row)) {
        let e = &doc.elements[element];
        let rows = match &e.repeat {
            Some(name) => match self.values.list(name) {
                Some((list, count)) => (Some(list), count),
                None => return lost(&mut self.missing, name, e.line),
            },
            None => (None, 1),
        };
        for i in 0..rows.1 {
            let row = rows.0.map_or(row, |l| Some((l, i)));
            if self.nodes.len() < MOST_NODES && e.show.as_ref().is_none_or(|v| self.ask(v, row, e.line)) {
                then(self, row);
            }
        }
    }

    fn words(&mut self, parent: usize, words: &mut Option<usize>) {
        if words.is_none() {
            let style = Style::inherit(&self.nodes[parent].style);
            let start = self.runs.len();
            *words = Some(self.nodes.len());
            self.nodes.push(Node { kind: Kind::Words, parent: Some(parent), first: None, last: None, next: None, style, runs: start..start, classes: 0..0, what: What::Plain, picture: 0, view: None, ..self.nodes[parent].clone() });
        }
    }

    fn write(&mut self, node: usize, pieces: &[Piece], row: Row, line: usize) {
        let from = self.words.len();
        fill(&mut self.words, pieces, &self.values, row, line, &mut self.missing);
        self.runs.push((node, from..self.words.len()));
    }

    fn settle(&mut self, parent: usize, words: Option<usize>) {
        let Some(n) = words else { return };
        self.nodes[n].runs.end = self.runs.len();
        let empty = self.runs[self.nodes[n].runs.clone()].iter().all(|r| self.words[r.1.clone()].trim_matches(' ').is_empty());
        if !empty {
            self.link(parent, n);
        }
    }

    fn inline(&mut self, doc: &Document, element: usize, row: Row, parent: usize) {
        let n = self.node(doc, element, row, Some(parent), Kind::Inline);
        if !self.nodes[n].style.shown {
            return;
        }
        let e = &doc.elements[element];
        if e.tag == "br" {
            let from = self.words.len();
            self.words.push('\n');
            self.runs.push((n, from..from + 1));
        }
        for child in &e.children {
            match child {
                Child::Text(pieces) => self.write(n, pieces, row, e.line),
                Child::Element(c) => self.each(doc, *c, row, |ui, row| ui.inline(doc, *c, row, n)),
            }
        }
    }

    fn real(&self, size: Size, of: f32) -> Option<f32> {
        match size {
            Size::Auto => None,
            Size::Px(v) => Some(v),
            Size::Part(v) => Some(v * of),
            Size::Wide(v) => Some(v * self.space[0]),
            Size::High(v) => Some(v * self.space[1]),
        }
    }

    fn bound(&self, s: &Style, i: usize, v: f32, of: f32) -> f32 {
        let v = self.real(s.most[i], of).map_or(v, |m| v.min(m));
        self.real(s.least[i], of).map_or(v, |m| v.max(m)).max(0.0)
    }

    fn measure(&mut self, n: usize, room: [f32; 2]) -> [f32; 2] {
        let s = self.nodes[n].style;
        let edge = edges(&s);
        let mut own = [self.real(s.width, room[0]), self.real(s.height, room[1])];
        if self.nodes[n].what == What::Image
            && let Some(p) = self.sprite(n)
        {
            let part = |i: usize| own[i].map(|v| (v - edge[i]).max(0.0) / p.cell[i]);
            let natural = match (part(0), part(1)) {
                (Some(k), None) | (None, Some(k)) => k,
                _ => 1.0,
            };
            own = [0, 1].map(|i| Some(own[i].unwrap_or(p.cell[i] * natural + edge[i])));
        }
        let mut out = [0, 1].map(|i| self.bound(&s, i, own[i].unwrap_or(room[i] - margins(&s)[i]), room[i]));
        if own[0].is_none() || own[1].is_none() {
            let inside = [0, 1].map(|i| (out[i] - edge[i]).max(0.0));
            let content = self.content(n, inside);
            let mut bars = [s.clip[1] == SCROLL, s.clip[0] == SCROLL];
            for i in [1, 0] {
                let bar = if bars[i] { s.bar } else { 0.0 };
                if own[i].is_none() {
                    out[i] = self.bound(&s, i, content[i] + edge[i] + bar, room[i]);
                }
                bars[1 - i] |= s.clip[i] == AUTO && content[i] + edge[i] > out[i] + 0.01;
            }
        }
        out
    }

    fn content(&mut self, n: usize, room: [f32; 2]) -> [f32; 2] {
        if self.nodes[n].kind == Kind::Words {
            return self.flow(n, room[0]);
        }
        let s = self.nodes[n].style;
        if let What::Field(_) | What::Slide(_) = self.nodes[n].what {
            return [160.0f32.min(room[0]), s.size * s.line];
        }
        let main = (s.flow() == Way::Column) as usize;
        let mut out = [0.0f32; 2];
        let mut count = 0;
        let mut at = self.nodes[n].first;
        while let Some(c) = at {
            at = self.nodes[c].next;
            if self.nodes[c].style.floating {
                continue;
            }
            let mut left = room;
            if main == 1 || s.clip[0] < SCROLL {
                left[main] = (room[main] - out[main]).max(0.0);
            }
            let m = margins(&self.nodes[c].style);
            let size = self.measure(c, left);
            out[main] += size[main] + m[main] + if count > 0 { s.gap } else { 0.0 };
            out[1 - main] = out[1 - main].max(size[1 - main] + m[1 - main]);
            count += 1;
        }
        out
    }

    fn arrange(&mut self, n: usize, rect: [f32; 4]) {
        self.nodes[n].rect = rect;
        if self.nodes[n].kind != Kind::Box {
            return;
        }
        let s = self.nodes[n].style;
        let edge = edges(&s);
        let low = [rect[0] + s.padding[3] + s.border, rect[1] + s.padding[0] + s.border];
        let mut room = [(rect[2] - edge[0]).max(0.0), (rect[3] - edge[1]).max(0.0)];
        if s.clip != [0; 2] && !matches!(self.nodes[n].what, What::Field(_) | What::Slide(_)) {
            let full = room;
            let mut bars = [0, 1].map(|i| s.clip[i] == SCROLL);
            for _ in 0..2 {
                room = [0, 1].map(|i| (full[i] - if bars[1 - i] { s.bar } else { 0.0 }).max(0.0));
                if s.clip.contains(&AUTO) {
                    let need = self.content(n, room);
                    (0..2).for_each(|i| bars[i] |= s.clip[i] == AUTO && need[i] > room[i] + 0.01);
                }
            }
            room = [0, 1].map(|i| (full[i] - if bars[1 - i] { s.bar } else { 0.0 }).max(0.0));
            self.nodes[n].view = Some(self.views.len());
            let area = [low[0] - s.padding[3], low[1] - s.padding[0], room[0] + s.padding[1] + s.padding[3], room[1] + s.padding[0] + s.padding[2]];
            self.views.push(View { node: n, rect: area, extent: [area[2], area[3]], bars });
        }
        let main = (s.flow() == Way::Column) as usize;
        let cross = 1 - main;
        let (mut used, mut grow, mut count, mut soft) = (0.0f32, 0.0f32, 0usize, 0.0f32);
        let mut at = self.nodes[n].first;
        while let Some(c) = at {
            at = self.nodes[c].next;
            let cs = self.nodes[c].style;
            if cs.floating {
                continue;
            }
            let mut left = room;
            if main == 1 || s.clip[0] < SCROLL {
                left[main] = (room[main] - used).max(0.0);
            }
            let want = self.measure(c, left);
            self.nodes[c].want = want;
            used += want[main] + margins(&cs)[main] + if count > 0 { s.gap } else { 0.0 };
            grow += cs.grow;
            count += 1;
            if cs.clip[main] >= SCROLL && [cs.width, cs.height][main] == Size::Auto {
                soft += want[main];
            }
        }
        let squeeze = if soft > 0.0 && s.clip[main] < SCROLL { ((soft - (used - room[main]).max(0.0)) / soft).max(0.0) } else { 1.0 };
        let free = (room[main] - used).max(0.0);
        let spare = if grow > 0.0 { 0.0 } else { free };
        let (mut pen, between) = match s.justify {
            Align::Center => (spare * 0.5, 0.0),
            Align::End => (spare, 0.0),
            Align::Between if count > 1 => (0.0, spare / (count - 1) as f32),
            Align::Around if count > 0 => (spare / count as f32 * 0.5, spare / count as f32),
            _ => (0.0, 0.0),
        };
        at = self.nodes[n].first;
        while let Some(c) = at {
            at = self.nodes[c].next;
            let cs = self.nodes[c].style;
            let m = margins(&cs);
            if cs.floating {
                self.float(c, &cs, [rect[0] + s.border, rect[1] + s.border], [rect[2] - s.border * 2.0, rect[3] - s.border * 2.0]);
                continue;
            }
            let mut size = self.nodes[c].want;
            if squeeze < 1.0 && cs.clip[main] >= SCROLL && [cs.width, cs.height][main] == Size::Auto {
                size[main] *= squeeze;
            }
            if grow > 0.0 {
                size[main] = self.bound(&cs, main, size[main] + free * cs.grow / grow, room[main]);
            }
            let auto = [cs.width, cs.height][cross] == Size::Auto;
            let align = cs.own.unwrap_or(s.items);
            if align == Align::Stretch && auto && self.nodes[c].what != What::Image {
                size[cross] = self.bound(&cs, cross, room[cross] - m[cross], room[cross]);
            }
            let slack = room[cross] - m[cross] - size[cross];
            let mut place = [low[0] + cs.margin[3], low[1] + cs.margin[0]];
            place[main] += pen;
            place[cross] += match align {
                Align::Center => slack * 0.5,
                Align::End => slack,
                _ => 0.0,
            };
            pen += size[main] + m[main] + s.gap + between;
            self.arrange(c, [place[0], place[1], size[0], size[1]]);
        }
        if let Some(v) = self.nodes[n].view {
            let mut far = [0.0f32; 2];
            at = self.nodes[n].first;
            while let Some(c) = at {
                at = self.nodes[c].next;
                let (r, cs) = (self.nodes[c].rect, self.nodes[c].style);
                far[0] = far[0].max(r[0] + r[2] + cs.margin[1] + s.padding[1]);
                far[1] = far[1].max(r[1] + r[3] + cs.margin[2] + s.padding[2]);
            }
            let view = &mut self.views[v];
            view.extent = [0, 1].map(|i| (far[i] - view.rect[i]).min(1e6).max(view.rect[2 + i]));
        }
    }

    fn float(&mut self, n: usize, s: &Style, low: [f32; 2], room: [f32; 2]) {
        if matches!(self.nodes[n].what, What::Shape(_) | What::Ground) {
            self.nodes[n].rect = [low[0], low[1], room[0], room[1]];
            return;
        }
        let m = margins(s);
        let ends = [(3, 1), (0, 2)];
        let near = [0, 1].map(|i| self.real(s.place[ends[i].0], room[i]));
        let far = [0, 1].map(|i| self.real(s.place[ends[i].1], room[i]));
        let left = [0, 1].map(|i| (room[i] - near[i].unwrap_or(0.0) - far[i].unwrap_or(0.0)).max(0.0));
        let own = [s.width, s.height];
        let fixed = [0, 1].map(|i| self.real(own[i], room[i]));
        let want = self.measure(n, left);
        let size = [0, 1].map(|i| match fixed[i] {
            Some(v) => self.bound(s, i, v, room[i]),
            None if near[i].is_some() && far[i].is_some() => self.bound(s, i, left[i] - m[i], room[i]),
            None => want[i],
        });
        let start = [s.margin[3], s.margin[0]];
        let place = [0, 1].map(|i| match (near[i], far[i]) {
            (None, Some(f)) => low[i] + room[i] - f - size[i] - (m[i] - start[i]),
            (v, _) => low[i] + v.unwrap_or(0.0) + start[i],
        });
        self.arrange(n, [place[0], place[1], size[0], size[1]]);
    }

    fn flow(&mut self, n: usize, room: f32) -> [f32; 2] {
        self.marks.clear();
        self.lines.clear();
        for (node, range) in &self.runs[self.nodes[n].runs.clone()] {
            let s = &self.nodes[*node].style;
            for c in self.words[range.clone()].chars() {
                let c = self.spell(s, c);
                let wide = if c == '\n' { 0.0 } else { paint::face(&self.font, &self.faces, s, c, self.scale).1 };
                self.marks.push(Mark { c, x: 0.0, wide, node: *node });
            }
        }
        let room = if self.nodes[n].style.wrap { room + 0.01 } else { f32::MAX };
        let tall = |marks: &[Mark]| marks.iter().map(|m| self.nodes[m.node].style).map(|s| s.size * s.line).fold(0.0f32, f32::max);
        let mut out = [0.0f32; 2];
        let mut at = 0;
        while at < self.marks.len() {
            while self.marks.get(at).is_some_and(|m| m.c == ' ') {
                at += 1;
            }
            let (from, mut end, mut x, mut width) = (at, at, 0.0f32, 0.0f32);
            let mut stop: Option<(usize, f32)> = None;
            let mut broken = false;
            while end < self.marks.len() {
                let m = self.marks[end];
                if m.c == '\n' {
                    broken = true;
                    break;
                }
                if m.c == ' ' {
                    if end == from || self.marks[end - 1].c == ' ' {
                        self.marks[end].wide = 0.0;
                        end += 1;
                        continue;
                    }
                    stop = Some((end, width));
                } else if x + m.wide > room && end > from {
                    if let Some((back, was)) = stop {
                        (end, width) = (back, was);
                    }
                    break;
                }
                self.marks[end].x = x;
                x += m.wide;
                if m.c != ' ' {
                    width = x;
                }
                end += 1;
            }
            let high = tall(&self.marks[from..(end + broken as usize).min(self.marks.len())]);
            if end > from || broken {
                self.lines.push((from..end, width, high));
                out = [out[0].max(width), out[1] + high];
            }
            at = end + broken as usize;
        }
        out
    }
}

fn edges(s: &Style) -> [f32; 2] {
    [s.padding[1] + s.padding[3] + s.border * 2.0, s.padding[0] + s.padding[2] + s.border * 2.0]
}

fn margins(s: &Style) -> [f32; 2] {
    [s.margin[1] + s.margin[3], s.margin[0] + s.margin[2]]
}

fn lost(missing: &mut Vec<Problem>, name: &str, line: usize) {
    if !name.starts_with("field.") {
        note(missing, format!("the game has nothing called \"{name}\""), line);
    }
}

fn note(missing: &mut Vec<Problem>, says: String, line: usize) {
    if missing.len() < 20 && !missing.iter().any(|m| m.says == says) {
        missing.push(Problem { line, says });
    }
}

fn fill(out: &mut String, pieces: &[Piece], values: &Values, row: Row, line: usize, missing: &mut Vec<Problem>) {
    for piece in pieces {
        match piece {
            Piece::Text(t) => out.push_str(t),
            Piece::Value(name) => match values.get(row, name) {
                Some(v) => out.push_str(v),
                None => lost(missing, name, line),
            },
        }
    }
}
