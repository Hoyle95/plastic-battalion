pub mod css;
pub mod font;
pub mod markup;
mod values;

use css::{Align, Color, PLAIN, Sheet, Simple, Size, Style, Way};
use font::Font;
use markup::{Child, Document, Piece};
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
}

const BOX: u32 = 0;
const GLYPH: u32 = 1;
const SHADOW: u32 = 2;
const CASING: u32 = 3;
const MOST_NODES: usize = 4000;
const INLINE: [&str; 3] = ["b", "span", "br"];

fn pack(c: Color, fade: f32) -> u32 {
    let [r, g, b, a] = [c[0], c[1], c[2], c[3] * fade].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32);
    r | g << 8 | b << 16 | a << 24
}

impl Quad {
    pub fn fill(low: [f32; 2], size: [f32; 2], radius: f32, color: Color) -> Quad {
        Quad { low, size, data: [radius, 0.0, 0.0, 0.0], back: [pack(color, 1.0); 2], edge: 0, kind: BOX }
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
    enabled: bool,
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
}

pub struct Ui {
    font: Font,
    doc: Document,
    sheet: Sheet,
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
}

fn truth(v: &str) -> bool {
    !matches!(v, "" | "0" | "no")
}

impl Ui {
    pub fn new(font: Font) -> Ui {
        Ui {
            font,
            doc: Document::default(),
            sheet: Sheet::default(),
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
        }
    }

    pub fn font(&self) -> &Font {
        &self.font
    }

    pub fn load(&mut self, layout: &str, style: &str) -> Result<Vec<Problem>, Problem> {
        let mut problems = Vec::new();
        self.doc = markup::parse(layout, &mut problems)?;
        self.sheet = css::parse(style, &mut problems);
        self.missing.clear();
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
        }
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
        let p = at.map(|v| v / self.scale);
        self.drawn.iter().rev().copied().find(|&n| {
            let node = &self.nodes[n];
            let [x, y, w, h] = node.rect;
            let s = &node.style;
            let solid = s.back.iter().any(|c| c[3] > 0.0) || s.border > 0.0;
            let e = &self.doc.elements[node.element];
            node.kind == Kind::Box && !s.through && (solid || !e.action.is_empty() || e.tag == "map") && p[0] >= x && p[1] >= y && p[0] < x + w && p[1] < y + h
        })
    }

    pub fn hit(&mut self, at: [f32; 2]) -> Hit<'_> {
        let Some(mut n) = self.over(at) else { return Hit::Nothing };
        if self.doc.elements[self.nodes[n].element].tag == "map" {
            let [x, y, w, h] = self.nodes[n].rect;
            return Hit::Map([(at[0] / self.scale - x) / w, (at[1] / self.scale - y) / h]);
        }
        loop {
            let node = &self.nodes[n];
            let e = &self.doc.elements[node.element];
            if !e.action.is_empty() {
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
        let [x, y, w, h] = self.nodes[*n].rect.map(|v| v * self.scale);
        Some(([x, y], [w, h]))
    }

    pub fn place(&self, id: &str) -> Option<[f32; 4]> {
        let n = self.drawn.iter().find(|&&n| self.nodes[n].kind == Kind::Box && self.doc.elements[self.nodes[n].element].id == id)?;
        Some(self.nodes[*n].rect.map(|v| v * self.scale))
    }

    fn build(&mut self) {
        self.nodes.clear();
        self.runs.clear();
        self.words.clear();
        self.quads.clear();
        self.drawn.clear();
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
            let root = self.node(&doc, 0, None, None, Kind::Box);
            self.fill(&doc, root);
            self.arrange(root, [0.0, 0.0, self.space[0], self.space[1]]);
            self.draw(root, 1.0);
        }
        self.doc = doc;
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
            enabled,
        });
        let mut style = base;
        if e.tag == "b" {
            style.weight = 700.0;
        }
        for rule in &self.sheet.rules {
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
        self.nodes[n].style = style;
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
            && s.classes.iter().all(has)
    }

    fn matches(&self, doc: &Document, n: usize, parts: &[(bool, Simple)]) -> bool {
        let Some(((direct, last), rest)) = parts.split_last() else { return true };
        if !self.suits(doc, n, last) {
            return false;
        }
        if rest.is_empty() {
            return true;
        }
        let mut up = self.nodes[n].parent;
        while let Some(p) = up {
            if self.matches(doc, p, rest) {
                return true;
            }
            if *direct {
                return false;
            }
            up = self.nodes[p].parent;
        }
        false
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
        let mut words: Option<usize> = None;
        for child in &doc.elements[element].children {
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
                            let n = ui.node(doc, *c, row, Some(parent), Kind::Box);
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
            self.nodes.push(Node { kind: Kind::Words, parent: Some(parent), first: None, last: None, next: None, style, runs: start..start, classes: 0..0, ..self.nodes[parent].clone() });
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
        let own = [self.real(s.width, room[0]), self.real(s.height, room[1])];
        let mut out = [0, 1].map(|i| self.bound(&s, i, own[i].unwrap_or(room[i] - margins(&s)[i]), room[i]));
        if own[0].is_none() || own[1].is_none() {
            let inside = [0, 1].map(|i| (out[i] - edge[i]).max(0.0));
            let content = self.content(n, inside);
            for i in 0..2 {
                if own[i].is_none() {
                    out[i] = self.bound(&s, i, content[i] + edge[i], room[i]);
                }
            }
        }
        out
    }

    fn content(&mut self, n: usize, room: [f32; 2]) -> [f32; 2] {
        if self.nodes[n].kind == Kind::Words {
            return self.flow(n, room[0]);
        }
        let s = self.nodes[n].style;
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
            left[main] = (room[main] - out[main]).max(0.0);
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
        let room = [(rect[2] - edge[0]).max(0.0), (rect[3] - edge[1]).max(0.0)];
        let main = (s.flow() == Way::Column) as usize;
        let cross = 1 - main;
        let (mut used, mut grow, mut count) = (0.0f32, 0.0f32, 0usize);
        let mut at = self.nodes[n].first;
        while let Some(c) = at {
            at = self.nodes[c].next;
            let cs = self.nodes[c].style;
            if cs.floating {
                continue;
            }
            let mut left = room;
            left[main] = (room[main] - used).max(0.0);
            let want = self.measure(c, left);
            self.nodes[c].want = want;
            used += want[main] + margins(&cs)[main] + if count > 0 { s.gap } else { 0.0 };
            grow += cs.grow;
            count += 1;
        }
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
            if grow > 0.0 {
                size[main] = self.bound(&cs, main, size[main] + free * cs.grow / grow, room[main]);
            }
            let auto = [cs.width, cs.height][cross] == Size::Auto;
            let align = cs.own.unwrap_or(s.items);
            if align == Align::Stretch && auto {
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
    }

    fn float(&mut self, n: usize, s: &Style, low: [f32; 2], room: [f32; 2]) {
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
                let c = if s.upper || s.stencil { c.to_uppercase().next().unwrap_or(c) } else { c };
                let c = if s.stencil && c.is_ascii_alphanumeric() { char::from_u32(0xe000 + c as u32).unwrap_or(c) } else { c };
                let wide = if c == '\n' { 0.0 } else { self.font.glyph(if c == '\u{a0}' { ' ' } else { c }).advance * s.size + s.spacing };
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

    fn draw(&mut self, n: usize, fade: f32) {
        self.drawn.push(n);
        let (s, rect, kind) = (self.nodes[n].style, self.nodes[n].rect, self.nodes[n].kind);
        let k = self.scale;
        if kind == Kind::Words {
            return self.letters(n, fade);
        }
        let fade = fade * s.opacity;
        let low = [rect[0], rect[1]].map(|v| (v * k).round());
        let size = [rect[0] + rect[2], rect[1] + rect[3]].map(|v| (v * k).round());
        let size = [size[0] - low[0], size[1] - low[1]];
        let radius = (s.radius * k).min(size[0].min(size[1]) * 0.5).max(0.0);
        if size[0] > 0.0 && size[1] > 0.0 && fade > 0.0 {
            let (shift, blur, tint) = s.shadow;
            if tint[3] > 0.0 {
                let low = [low[0] + shift[0] * k, low[1] + shift[1] * k];
                self.quads.push(Quad { low, size, data: [radius, 0.0, blur * k, 0.0], back: [pack(tint, fade); 2], edge: 0, kind: SHADOW });
            }
            let one = s.border_color[1..].iter().all(|c| *c == s.border_color[0]);
            let border = if s.border > 0.0 && s.border_color.iter().any(|c| c[3] > 0.0) { (s.border * k).round().max(1.0) } else { 0.0 };
            if border > 0.0 || s.back.iter().any(|c| c[3] > 0.0) {
                self.quads.push(Quad { low, size, data: if s.finish > 0 { [k, border, 0.0, 0.0] } else { [radius, if one { border } else { 0.0 }, 0.0, 0.0] }, back: s.back.map(|c| pack(c, fade)), edge: pack(s.border_color[0], fade), kind: if s.finish > 0 { s.finish } else { BOX } });
            }
            if border > 0.0 && !one && s.finish != CASING {
                let [w, h] = size;
                let strips = [([0.0, 0.0], [w, border]), ([w - border, 0.0], [border, h]), ([0.0, h - border], [w, border]), ([0.0, 0.0], [border, h - border])];
                for ((at, size), color) in strips.into_iter().zip(s.border_color).filter(|s| s.1[3] > 0.0) {
                    self.quads.push(Quad { back: [pack(color, fade); 2], ..Quad::fill([low[0] + at[0], low[1] + at[1]], size, 0.0, color) });
                }
            }
        }
        for floating in [false, true] {
            let mut at = self.nodes[n].first;
            while let Some(c) = at {
                at = self.nodes[c].next;
                if self.nodes[c].style.floating == floating {
                    self.draw(c, fade);
                }
            }
        }
    }

    fn letters(&mut self, n: usize, fade: f32) {
        let rect = self.nodes[n].rect;
        let align = self.nodes[n].style.text;
        self.flow(n, rect[2]);
        let k = self.scale;
        let mut top = rect[1];
        for (range, width, high) in &self.lines {
            let left = rect[0] + match align {
                Align::Center => (rect[2] - width) * 0.5,
                Align::End => rect[2] - width,
                _ => 0.0,
            };
            let marks = &self.marks[range.clone()];
            let biggest = marks.iter().map(|m| self.nodes[m.node].style.size).fold(0.0f32, f32::max);
            let base = ((top + high * 0.5 + biggest * 0.35) * k).round();
            for m in marks {
                let glyph = self.font.glyph(if m.c == '\u{a0}' { ' ' } else { m.c });
                if glyph.wide == 0 {
                    continue;
                }
                let s = &self.nodes[m.node].style;
                let em = s.size * k;
                let cell = em / self.font.em;
                self.quads.push(Quad {
                    low: [(left + m.x) * k + glyph.left * em, base - self.font.top * em],
                    size: [glyph.wide as f32 * cell, self.font.tall as f32 * cell],
                    data: [glyph.at[0] as f32, glyph.at[1] as f32, glyph.wide as f32, self.font.tall as f32],
                    back: [pack(s.color, fade * s.opacity); 2],
                    edge: (0.014 + s.weight * 0.000085).to_bits(),
                    kind: GLYPH,
                });
            }
            top += high;
        }
    }
}

fn edges(s: &Style) -> [f32; 2] {
    [s.padding[1] + s.padding[3] + s.border * 2.0, s.padding[0] + s.padding[2] + s.border * 2.0]
}

fn margins(s: &Style) -> [f32; 2] {
    [s.margin[1] + s.margin[3], s.margin[0] + s.margin[2]]
}

fn lost(missing: &mut Vec<Problem>, name: &str, line: usize) {
    let says = format!("the game has nothing called \"{name}\"");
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
