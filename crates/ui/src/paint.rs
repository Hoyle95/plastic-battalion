use crate::css::{Align, Color, Fit, Size, Style};
use crate::draw::{POINTS, Pen};
use crate::font::{Bitmap, Font, Glyph};
use crate::markup::{Document, Piece};
use crate::{BOX, CASING, EVERYWHERE, Extra, GLYPH, Kind, MOST_UNDER, PICTURE, PLATE, Quad, Row, SHADOW, Ui, What, edges, pack, spare};

pub(crate) struct Bar {
    pub node: usize,
    pub axis: usize,
    pub track: [f32; 4],
    pub thumb: [f32; 4],
    pub clip: [f32; 4],
}

pub(crate) const THUMB: f32 = 14.0;

pub(crate) struct Slot {
    pub node: usize,
    pub left: f32,
}

pub(crate) struct Caret {
    pub low: [f32; 2],
    pub size: [f32; 2],
    pub clip: [f32; 4],
    pub color: Color,
}

#[derive(Clone, Copy)]
pub(crate) enum Face<'a> {
    Smooth(&'a Font, Glyph),
    Dots(&'a Bitmap, Option<([f32; 2], f32)>, f32),
}

pub(crate) fn face<'a>(font: &'a Font, faces: &'a [Bitmap], s: &Style, c: char, k: f32) -> (Face<'a>, f32) {
    let c = if c == '\u{a0}' { ' ' } else { c };
    match (s.face as usize).checked_sub(1).and_then(|n| faces.get(n)).filter(|b| b.cell[1] > 0.0) {
        Some(b) => {
            let whole = (s.size * k / b.cell[1]).round().max(1.0);
            let (letter, wide) = b.letter(c);
            (Face::Dots(b, letter, whole), wide * whole / k + s.spacing)
        }
        None => {
            let glyph = font.glyph(c);
            (Face::Smooth(font, glyph), glyph.advance * s.size + s.spacing)
        }
    }
}

fn stamp(pen: &mut Pen, face: Face, s: &Style, place: [f32; 3], k: f32, color: u32) {
    let [x, middle, base] = place;
    match face {
        Face::Smooth(font, glyph) if glyph.wide > 0 => {
            let em = s.size * k;
            let cell = em / font.em;
            pen.put(Quad {
                low: [x * k + glyph.left * em, base - font.top * em],
                size: [glyph.wide as f32 * cell, font.tall as f32 * cell],
                data: [glyph.at[0] as f32, glyph.at[1] as f32, glyph.wide as f32, font.tall as f32],
                back: [color; 2],
                edge: (0.014 + s.weight * 0.000085).to_bits(),
                kind: GLYPH,
                clip: [0; 2],
            });
        }
        Face::Dots(b, Some((at, wide)), whole) => {
            let size = [wide * whole, b.cell[1] * whole];
            pen.put(Quad { low: [(x * k).round(), (middle * k - size[1] * 0.5).round()], size, data: [at[0], at[1], wide, b.cell[1]], back: [color, 0], edge: 0, kind: PICTURE, clip: [0; 2] });
        }
        _ => {}
    }
}

pub(crate) fn both(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

pub(crate) fn corners(r: [f32; 4]) -> [f32; 4] {
    [r[0], r[1], r[0] + r[2], r[1] + r[3]]
}

pub(crate) fn within(p: [f32; 2], c: [f32; 4]) -> bool {
    p[0] >= c[0] && p[1] >= c[1] && p[0] < c[2] && p[1] < c[3]
}

fn shade(c: Color, by: f32) -> Color {
    [(c[0] * by).min(1.0), (c[1] * by).min(1.0), (c[2] * by).min(1.0), c[3]]
}

pub(crate) struct Sprite {
    pub at: [f32; 2],
    pub cell: [f32; 2],
}

fn sprite(pen: &mut Pen, p: &Sprite, s: &Style, low: [f32; 2], size: [f32; 2], real: impl Fn(Size, f32) -> Option<f32>, k: f32, fade: f32) {
    let c = p.cell;
    if c[0] < 1.0 || c[1] < 1.0 || size[0] < 1.0 || size[1] < 1.0 {
        return;
    }
    let parts = [size[0] / c[0], size[1] / c[1]];
    let mut want = match s.fit {
        Fit::Fill => size,
        Fit::Own => c.map(|v| v * k),
        Fit::Contain => c.map(|v| v * parts[0].min(parts[1])),
        Fit::Cover => c.map(|v| v * parts[0].max(parts[1])),
        Fit::Sized(given) => {
            let given = [0, 1].map(|i| real(given[i], size[i] / k).map(|v| v * k));
            match given {
                [Some(w), Some(h)] => [w, h],
                [Some(w), None] => [w, w * c[1] / c[0]],
                [None, Some(h)] => [h * c[0] / c[1], h],
                _ => c.map(|v| v * k),
            }
        }
    };
    let whole = (want[0] / c[0]).min(want[1] / c[1]).floor();
    if s.whole && whole >= 1.0 {
        want = c.map(|v| v * whole);
    }
    let want = want.map(|v| v.round().clamp(1.0, 60000.0));
    let old = pen.clip;
    pen.clip = both(old, [low[0], low[1], low[0] + size[0], low[1] + size[1]]);
    let tiled = s.tile && (want[0] < size[0] || want[1] < size[1]) && want[0].max(want[1]) < 4000.0;
    let quad = Quad { data: [p.at[0], p.at[1], c[0], c[1]], back: [pack([1.0; 4], fade), 0], kind: PICTURE, ..Quad::fill(low, want, 0.0, [0.0; 4]) };
    if tiled {
        pen.put(Quad { size, back: [quad.back[0], want[0] as u32 | (want[1] as u32) << 16], ..quad });
    } else {
        let middle = [0, 1].map(|i| if s.tile { low[i] } else { (low[i] + (size[i] - want[i]) * 0.5).round() });
        pen.put(Quad { low: middle, ..quad });
    }
    pen.clip = old;
}

fn span(place: &dyn Fn([f32; 2]) -> Option<[f32; 2]>, a: [f32; 2], b: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
    let (from, to) = (place(a), place(b));
    if let (Some(a), Some(b)) = (from, to) {
        return Some((a, b));
    }
    let (seen, other) = match (from, to) {
        (Some(_), None) => (a, b),
        (None, Some(_)) => (b, a),
        _ => return None,
    };
    let (mut near, mut far) = (0.0f32, 1.0f32);
    let at = |t: f32| [seen[0] + (other[0] - seen[0]) * t, seen[1] + (other[1] - seen[1]) * t];
    for _ in 0..12 {
        let half = (near + far) * 0.5;
        if place(at(half)).is_some() { near = half } else { far = half }
    }
    let end = place(at(near))?;
    Some(if from.is_some() { (from?, end) } else { (end, to?) })
}

fn plate(pen: &mut Pen, [x, y]: [f32; 2], [w, h]: [f32; 2], k: f32, color: Color) {
    pen.put(Quad { data: [k, 0.0, 0.0, 0.0], kind: PLATE, ..Quad::fill([x, y], [w, h], 0.0, color) });
    let line = k.round().max(1.0);
    for (at, size, by) in [([x, y], [w, line], 1.6), ([x, y], [line, h], 1.6), ([x, y + h - line], [w, line], 0.4), ([x + w - line, y], [line, h], 0.4)] {
        pen.put(Quad::fill(at, size, 0.0, shade(color, by)));
    }
}

impl Ui {
    pub(crate) fn paint(&mut self) {
        self.quads.clear();
        self.drawn.clear();
        self.bars.clear();
        self.slots.clear();
        self.ground.clear();
        self.caret = None;
        if !self.nodes.is_empty() {
            self.draw(self.main, 1.0, [0.0; 2], EVERYWHERE);
            if self.main > 0 && self.nodes[0].first.is_some() {
                self.quads.truncate(MOST_UNDER);
                self.draw(0, 1.0, [0.0; 2], EVERYWHERE);
            }
        }
    }

    pub(crate) fn px(&self, clip: [f32; 4]) -> [f32; 4] {
        if clip == EVERYWHERE { clip } else { clip.map(|v| (v * self.scale).round()) }
    }

    pub(crate) fn scrolled(&self, view: usize) -> [f32; 2] {
        let v = &self.views[view];
        let node = &self.nodes[v.node];
        let to = self.scrolls.iter().find(|s| s.0 == (node.element, node.row)).map_or([0.0; 2], |s| s.1);
        [0, 1].map(|i| (to[i].clamp(0.0, spare(v, i)) * self.scale).round() / self.scale)
    }

    fn draw(&mut self, n: usize, fade: f32, shift: [f32; 2], clip: [f32; 4]) {
        let (s, rect, kind, what) = (self.nodes[n].style, self.nodes[n].rect, self.nodes[n].kind, self.nodes[n].what);
        let rect = [rect[0] + shift[0], rect[1] + shift[1], rect[2], rect[3]];
        (self.nodes[n].seen, self.nodes[n].clip) = (rect, clip);
        self.drawn.push(n);
        let k = self.scale;
        if kind == Kind::Words {
            return self.letters(n, fade, clip);
        }
        let fade = fade * s.opacity;
        if let What::Ground = what {
            let mut at = self.nodes[n].first;
            while let Some(c) = at {
                self.ground.push((c, fade * self.nodes[c].style.opacity));
                at = self.nodes[c].next;
            }
            return;
        }
        let mut out = std::mem::take(&mut self.quads);
        let mut pen = Pen::new(&mut out, self.px(clip));
        if let What::Shape(_) = what {
            let place = |p: [f32; 2]| Some([(rect[0] + p[0]) * k, (rect[1] + p[1]) * k]);
            self.trace(n, fade, &place, true, [rect[2], rect[3]], &mut pen);
            self.quads = out;
            return;
        }
        let low = [rect[0], rect[1]].map(|v| (v * k).round());
        let size = [rect[0] + rect[2], rect[1] + rect[3]].map(|v| (v * k).round());
        let size = [size[0] - low[0], size[1] - low[1]];
        let radius = (s.radius * k).min(size[0].min(size[1]) * 0.5).max(0.0);
        if size[0] > 0.0 && size[1] > 0.0 && fade > 0.0 {
            let (move_by, blur, tint) = s.shadow;
            if tint[3] > 0.0 {
                let low = [low[0] + move_by[0] * k, low[1] + move_by[1] * k];
                pen.put(Quad { low, size, data: [radius, 0.0, blur * k, 0.0], back: [pack(tint, fade); 2], edge: 0, kind: SHADOW, clip: [0; 2] });
            }
            let one = s.border_color[1..].iter().all(|c| *c == s.border_color[0]);
            let border = if s.border > 0.0 && s.border_color.iter().any(|c| c[3] > 0.0) { (s.border * k).round().max(1.0) } else { 0.0 };
            if border > 0.0 || s.back.iter().any(|c| c[3] > 0.0) {
                let data = if s.finish > 0 { [k, border, 0.0, 0.0] } else { [radius, if one { border } else { 0.0 }, 0.0, 0.0] };
                pen.put(Quad { low, size, data, back: s.back.map(|c| pack(c, fade)), edge: pack(s.border_color[0], fade), kind: if s.finish > 0 { s.finish } else { BOX }, clip: [0; 2] });
            }
            if let Some(p) = self.sprite(n) {
                let gap = if what == What::Image { [3, 0, 1, 2].map(|i| ((s.padding[i] + s.border) * k).round()) } else { [border; 4] };
                let low = [low[0] + gap[0], low[1] + gap[1]];
                sprite(&mut pen, &p, &s, low, [size[0] - gap[0] - gap[2], size[1] - gap[1] - gap[3]], |v, of| self.real(v, of), k, fade);
            }
            if border > 0.0 && !one && s.finish != CASING {
                let [w, h] = size;
                let strips = [([0.0, 0.0], [w, border]), ([w - border, 0.0], [border, h]), ([0.0, h - border], [w, border]), ([0.0, 0.0], [border, h - border])];
                for ((at, size), color) in strips.into_iter().zip(s.border_color).filter(|s| s.1[3] > 0.0) {
                    pen.put(Quad { back: [pack(color, fade); 2], ..Quad::fill([low[0] + at[0], low[1] + at[1]], size, 0.0, color) });
                }
            }
        }
        self.quads = out;
        if let What::Field(_) = what {
            return self.field(n, fade, rect, clip);
        }
        if let What::Slide(_) = what {
            return self.slider(n, fade, rect, clip);
        }
        let (mut shift, mut inside) = (shift, clip);
        let view = self.nodes[n].view;
        if let Some(v) = view {
            let r = self.views[v].rect;
            let area = corners([r[0] + shift[0], r[1] + shift[1], r[2], r[3]]);
            inside = both(clip, area);
            let to = self.scrolled(v);
            shift = [shift[0] - to[0], shift[1] - to[1]];
        }
        for floating in [false, true] {
            let mut at = self.nodes[n].first;
            while let Some(c) = at {
                at = self.nodes[c].next;
                if self.nodes[c].style.floating == floating {
                    self.draw(c, fade, shift, inside);
                }
            }
        }
        if let Some(v) = view {
            self.rails(n, v, rect, clip, fade);
        }
    }

    fn rails(&mut self, n: usize, v: usize, seen: [f32; 4], clip: [f32; 4], fade: f32) {
        let (k, s, to) = (self.scale, self.nodes[n].style, self.scrolled(v));
        let view = &self.views[v];
        let r = [view.rect[0] + seen[0] - self.nodes[n].rect[0], view.rect[1] + seen[1] - self.nodes[n].rect[1], view.rect[2], view.rect[3]];
        for axis in (0..2).filter(|a| view.bars[*a] && s.bar > 0.0) {
            let track = if axis == 1 { [r[0] + r[2], r[1], s.bar, r[3]] } else { [r[0], r[1] + r[3], r[2], s.bar] };
            let long = track[2 + axis];
            let most = spare(view, axis);
            let size = if most > 0.0 { (long * long / view.extent[axis]).max(18.0).min(long) } else { long };
            let mut thumb = track;
            thumb[axis] += if most > 0.0 { to[axis] / most * (long - size) } else { 0.0 };
            thumb[2 + axis] = size;
            let mut pen = Pen::new(&mut self.quads, if clip == EVERYWHERE { clip } else { clip.map(|v| (v * k).round()) });
            let bounds = |r: [f32; 4]| {
                let c = corners(r).map(|v| (v * k).round());
                ([c[0], c[1]], [c[2] - c[0], c[3] - c[1]])
            };
            let tint = |c: Color| [c[0], c[1], c[2], c[3] * fade];
            let (low, size) = bounds(track);
            pen.put(Quad::fill(low, size, 0.0, tint(s.bar_color[1])));
            if most > 0.0 {
                let ([x, y], [w, h]) = bounds(thumb);
                let color = tint(s.bar_color[0]);
                plate(&mut pen, [x, y], [w, h], k, color);
            }
            self.bars.push(Bar { node: n, axis, track, thumb, clip });
        }
    }

    fn slider(&mut self, n: usize, fade: f32, rect: [f32; 4], clip: [f32; 4]) {
        let What::Slide(at) = self.nodes[n].what else { return };
        let Extra::Slide { value, number, .. } = &self.extras[at] else { return };
        let (s, k, room) = (self.nodes[n].style, self.scale, number.most - number.least);
        let part = if room > 0.0 { ((value - number.least) / room).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let [x, y] = [rect[0] + s.border, rect[1] + s.border].map(|v| (v * k).round());
        let [w, h] = [rect[2] - s.border * 2.0, rect[3] - s.border * 2.0].map(|v| (v * k).round().max(0.0));
        let thumb = (THUMB * k).round().min(w);
        let left = (part * (w - thumb)).round();
        let tint = |c: Color| [c[0], c[1], c[2], c[3] * fade];
        let clip = self.px(clip);
        let mut pen = Pen::new(&mut self.quads, clip);
        pen.put(Quad::fill([x, y], [left, h], 0.0, tint(s.accent)));
        plate(&mut pen, [x + left, y], [thumb, h], k, tint(s.color));
    }

    fn letters(&mut self, n: usize, fade: f32, clip: [f32; 4]) {
        let rect = self.nodes[n].seen;
        if rect[1] >= clip[3] || rect[1] + rect[3] <= clip[1] {
            return;
        }
        let align = self.nodes[n].style.text;
        self.flow(n, rect[2]);
        let k = self.scale;
        let mut out = std::mem::take(&mut self.quads);
        let mut pen = Pen::new(&mut out, self.px(clip));
        let mut top = rect[1];
        for (range, width, high) in &self.lines {
            let left = rect[0] + match align {
                Align::Center => (rect[2] - width) * 0.5,
                Align::End => rect[2] - width,
                _ => 0.0,
            };
            let marks = &self.marks[range.clone()];
            let biggest = marks.iter().map(|m| self.nodes[m.node].style.size).fold(0.0f32, f32::max);
            let middle = top + high * 0.5;
            let base = ((middle + biggest * 0.35) * k).round();
            for m in marks {
                let s = &self.nodes[m.node].style;
                stamp(&mut pen, face(&self.font, &self.faces, s, m.c, k).0, s, [left + m.x, middle, base], k, pack(s.color, fade * s.opacity));
            }
            top += high;
        }
        self.quads = out;
    }

    fn field(&mut self, n: usize, fade: f32, rect: [f32; 4], clip: [f32; 4]) {
        let What::Field(at) = self.nodes[n].what else { return };
        let Extra::Field { value, hint, .. } = &self.extras[at] else { return };
        let (s, k) = (self.nodes[n].style, self.scale);
        let edge = edges(&s);
        let inner = [rect[0] + s.border + s.padding[3], rect[1] + s.border + s.padding[0], (rect[2] - edge[0]).max(0.0), (rect[3] - edge[1]).max(0.0)];
        let key = (self.nodes[n].element, self.nodes[n].row);
        let mut edit = self.edit.take_if(|e| e.key == key);
        let wide = |c: char| face(&self.font, &self.faces, &s, c, k).1;
        let hinted = edit.is_none() && value.is_empty();
        let shown = &self.words[if hinted { hint.clone() } else { value.clone() }];
        let line = |visit: &mut dyn FnMut(usize, char, f32, f32)| {
            let mut x = 0.0;
            let mut step = |i: usize, c: char| {
                let w = wide(c);
                visit(i, c, x, w);
                x += w;
            };
            match &edit {
                Some(e) => e.text.iter().enumerate().for_each(|(i, c)| step(i, *c)),
                None => shown.chars().enumerate().for_each(|(i, c)| step(i, c)),
            }
            x
        };
        let picked = edit.as_ref().map(|e| (e.caret, e.picked()));
        let mut marks = [0.0f32; 3];
        let total = line(&mut |i, _, x, w| {
            if let Some((caret, range)) = &picked {
                for (mark, wanted) in marks.iter_mut().zip([*caret, range.start, range.end]) {
                    if i + 1 == wanted {
                        *mark = x + w;
                    }
                }
            }
        });
        let slack = inner[2] - total - 1.0;
        let mut left = inner[0] + match s.text {
            Align::Center => (slack * 0.5).max(0.0),
            Align::End => slack.max(0.0),
            _ => 0.0,
        };
        let (middle, base) = (inner[1] + inner[3] * 0.5, ((inner[1] + inner[3] * 0.5 + s.size * 0.35) * k).round());
        let room = both(clip, corners([inner[0] - 1.0, rect[1] + s.border, inner[2] + 2.0, rect[3] - s.border * 2.0]));
        let room = if room[2] > room[0] && room[3] > room[1] { room } else { [0.0; 4] };
        let mut out = std::mem::take(&mut self.quads);
        let mut pen = Pen::new(&mut out, self.px(room));
        let mut shift = 0.0;
        if let Some(e) = &edit {
            shift = if slack >= 0.0 { 0.0 } else { e.shift.clamp(0.0, -slack).max(marks[0] - inner[2] + 1.0).min(marks[0]) };
            left -= shift;
            let tall = (s.size * 1.2).min(inner[3] + s.padding[0] + s.padding[2]);
            let row = |a: f32, w: f32| ([((left + a) * k).round(), ((middle - tall * 0.5) * k).round()], [w, (tall * k).round()]);
            if marks[2] > marks[1] {
                let (low, size) = row(marks[1], ((marks[2] - marks[1]) * k).round());
                pen.put(Quad::fill(low, size, 0.0, [s.accent[0], s.accent[1], s.accent[2], s.accent[3] * fade]));
            }
            let (low, size) = row(marks[0], (1.5 * k).round().max(1.0));
            self.caret = Some(Caret { low, size, clip: self.px(room), color: s.color });
        }
        let color = pack(s.color, if hinted { fade * 0.5 } else { fade });
        line(&mut |_, c, x, w| {
            if left + x < room[2] && left + x + w > room[0] {
                stamp(&mut pen, face(&self.font, &self.faces, &s, c, k).0, &s, [left + x, middle, base], k, color);
            }
        });
        self.quads = out;
        if let Some(e) = &mut edit {
            e.shift = shift;
            self.edit = edit;
        }
        self.slots.push(Slot { node: n, left });
    }

    pub(crate) fn sprite(&self, n: usize) -> Option<Sprite> {
        let node = &self.nodes[n];
        let (at, size) = self.store.place((node.picture as usize).checked_sub(1)?);
        let cell = if node.style.cell[0] > 0.0 { [0, 1].map(|i| node.style.cell[i].min(size[i])) } else { size };
        if cell[0] < 1.0 || cell[1] < 1.0 {
            return None;
        }
        let across = (size[0] / cell[0]).floor() as i32;
        let [x, y] = node.style.frame;
        let (x, y) = if y < 0 { (x % across, x / across) } else { (x, y) };
        let fits = x < across && y < (size[1] / cell[1]).floor() as i32;
        fits.then(|| Sprite { at: [at[0] + x as f32 * cell[0], at[1] + y as f32 * cell[1]], cell })
    }

    fn number(&self, at: usize, room: f32) -> f32 {
        self.real(self.numbers[at], room).unwrap_or(0.0)
    }

    fn trace(&self, n: usize, fade: f32, place: &dyn Fn([f32; 2]) -> Option<[f32; 2]>, flat: bool, room: [f32; 2], pen: &mut Pen) {
        let What::Shape(at) = self.nodes[n].what else { return };
        let Extra::Shape { tag, numbers, words, .. } = &self.extras[at] else { return };
        let (s, k) = (&self.nodes[n].style, self.scale);
        let count = numbers.len();
        let get = |i: usize| if i < count { self.number(numbers.start + i, room[i & 1]) } else { 0.0 };
        let tint = |c: Color| [c[0], c[1], c[2], c[3] * fade];
        let (stroke, fill) = (tint(s.stroke), tint(s.fill));
        let (thick, dash) = (s.thick * k, s.dash.map(|v| v * k));
        let line = |pen: &mut Pen, a, b| {
            if let Some((a, b)) = span(place, a, b) {
                pen.line(a, b, thick, dash, stroke);
            }
        };
        let around = |pen: &mut Pen, points: &[[f32; 2]], shut: bool| {
            let mut seen = [[0.0f32; 2]; POINTS];
            let all = points.iter().zip(&mut seen).all(|(p, to)| place(*p).map(|p| *to = p).is_some());
            if all && shut {
                pen.fill(&seen[..points.len()], fill);
            }
            if stroke[3] > 0.0 {
                for i in 0..if shut { points.len() } else { points.len().saturating_sub(1) } {
                    line(pen, points[i], points[(i + 1) % points.len()]);
                }
            }
        };
        match *tag {
            "line" => line(pen, [get(0), get(1)], [get(2), get(3)]),
            "arrow" => {
                if let Some((a, b)) = span(place, [get(0), get(1)], [get(2), get(3)]) {
                    pen.arrow(a, b, thick, dash, stroke);
                }
            }
            "circle" => {
                let (at, r) = ([get(0), get(1)], get(2).max(0.0));
                if flat && dash[0] <= 0.0 {
                    if let Some(at) = place(at) {
                        pen.circle(at, r * k, if stroke[3] > 0.0 { thick } else { 0.0 }, fill, stroke);
                    }
                    return;
                }
                let mut points = [[0.0f32; 2]; 48];
                for (i, p) in points.iter_mut().enumerate() {
                    let (y, x) = (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
                    *p = [at[0] + x * r, at[1] + y * r];
                }
                around(pen, &points, true);
            }
            "rect" => {
                let [x, y, w, h] = [get(0), get(1), get(2).max(0.0), get(3).max(0.0)];
                if flat && dash[0] <= 0.0 {
                    if let (Some(a), Some(b)) = (place([x, y]), place([x + w, y + h])) {
                        let (a, b) = (a.map(f32::round), b.map(f32::round));
                        let border = if stroke[3] > 0.0 && thick > 0.0 { thick.round().max(1.0) } else { 0.0 };
                        pen.put(Quad::frame(a, [b[0] - a[0], b[1] - a[1]], border, fill, stroke));
                    }
                    return;
                }
                around(pen, &[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], true);
            }
            "polyline" | "polygon" => {
                let mut points = [[0.0f32; 2]; POINTS];
                let n = (count / 2).min(POINTS);
                (0..n).for_each(|i| points[i] = [get(i * 2), get(i * 2 + 1)]);
                around(pen, &points[..n], *tag == "polygon");
            }
            "image" => {
                let (Some(p), Some(at)) = (self.sprite(n), place([get(0), get(1)])) else { return };
                let size = |i: usize| if i < count && self.numbers[numbers.start + i] != Size::Auto { get(i) } else { p.cell[i & 1] };
                let size = [size(2), size(3)].map(|v| (v * k).round());
                let low = if flat { at.map(f32::round) } else { [at[0] - size[0] * 0.5, at[1] - size[1] * 0.5].map(f32::round) };
                sprite(pen, &p, &Style { tile: false, fit: Fit::Fill, ..*s }, low, size, |v, of| self.real(v, of), k, fade);
            }
            _ => {
                let Some(at) = place([get(0), get(1)]) else { return };
                let text = self.words[words.clone()].trim();
                let wide: f32 = text.chars().map(|c| face(&self.font, &self.faces, s, self.spell(s, c), k).1).sum();
                let across = match s.text {
                    _ if !flat => 0.5,
                    Align::Center => 0.5,
                    Align::End => 1.0,
                    _ => 0.0,
                };
                let mut x = at[0] / k - wide * across;
                let middle = at[1] / k + if flat { s.size * s.line * 0.5 } else { 0.0 };
                let base = ((middle + s.size * 0.35) * k).round();
                for c in text.chars() {
                    let (letter, wide) = face(&self.font, &self.faces, s, self.spell(s, c), k);
                    stamp(pen, letter, s, [x, middle, base], k, pack(s.color, fade));
                    x += wide;
                }
            }
        }
    }

    pub(crate) fn spell(&self, s: &Style, c: char) -> char {
        let c = if s.upper || s.stencil { c.to_uppercase().next().unwrap_or(c) } else { c };
        if s.stencil && c.is_ascii_alphanumeric() { char::from_u32(0xe000 + c as u32).unwrap_or(c) } else { c }
    }

    pub fn over_table(&self, project: impl Fn([f32; 3]) -> Option<[f32; 2]>, out: &mut Vec<Quad>) {
        let mut pen = Pen::new(out, EVERYWHERE);
        for &(n, fade) in &self.ground {
            let What::Shape(at) = self.nodes[n].what else { continue };
            let Extra::Shape { lift, .. } = self.extras[at] else { continue };
            self.trace(n, fade, &|p| project([p[0], lift, p[1]]), false, [300.0, 180.0], &mut pen);
        }
    }

    pub fn caret(&mut self, seconds: f32) -> Option<Quad> {
        let c = self.caret.as_ref()?;
        if std::mem::take(&mut self.typed) {
            self.since = seconds;
        }
        let on = (seconds - self.since).rem_euclid(1.06) < 0.53;
        on.then(|| Quad { clip: crate::pack_clip(c.clip), ..Quad::fill(c.low, c.size, 0.0, c.color) })
    }

    pub(crate) fn extra(&mut self, doc: &Document, n: usize) {
        let (element, row) = (self.nodes[n].element, self.nodes[n].row);
        let e = &doc.elements[element];
        let text = |ui: &mut Ui, name: &str| {
            let from = ui.words.len();
            if let Some(p) = e.extra(name) {
                crate::fill(&mut ui.words, p, &ui.values, row, e.line, &mut ui.missing);
            }
            from..ui.words.len()
        };
        match self.nodes[n].what {
            What::Field(_) => {
                let [kind, name, hint, least, most, step, long] = ["type", "name", "placeholder", "min", "max", "step", "maxlength"].map(|v| text(self, v));
                let part = |r: std::ops::Range<usize>| self.words[r].trim();
                let number = (part(kind) == "number").then(|| crate::edit::Number::new(part(least), part(most), part(step)));
                let most = part(long).parse().unwrap_or(if number.is_some() { 16 } else { 200 });
                let mut value = text(self, "value");
                if !name.is_empty() {
                    let own = &self.words[name.clone()];
                    if e.action.is_empty() || e.extra("value").is_none() {
                        let from = self.words.len();
                        match self.values.kept(own) {
                            Some(kept) => {
                                let kept = kept.to_string();
                                self.words.push_str(&kept);
                                value = from..self.words.len();
                            }
                            None => self.values.keep(own, &self.words[value.clone()]),
                        }
                    }
                }
                self.nodes[n].what = What::Field(self.extras.len());
                self.extras.push(Extra::Field { value, hint, name, number, most });
            }
            What::Slide(_) => {
                let [name, least, most, step, value] = ["name", "min", "max", "step", "value"].map(|v| text(self, v));
                let part = |r: std::ops::Range<usize>, usual: &'static str| Some(self.words[r].trim()).filter(|t| !t.is_empty()).unwrap_or(usual);
                let number = crate::edit::Number::new(part(least, "0"), part(most, "100"), part(step, "1"));
                let own = &self.words[name.clone()];
                let kept = if name.is_empty() || !e.action.is_empty() && e.extra("value").is_some() { None } else { self.values.kept(own) };
                let value = kept.unwrap_or(part(value, "")).trim().parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(number.least);
                self.nodes[n].what = What::Slide(self.extras.len());
                self.extras.push(Extra::Slide { value: value.clamp(number.least, number.most), name, number });
            }
            What::Canvas(_) => {
                let name = text(self, "name");
                self.nodes[n].what = What::Canvas(self.extras.len());
                self.extras.push(Extra::Canvas { name });
            }
            What::Shape(_) => {
                let tag = crate::markup::SHAPES.into_iter().find(|t| *t == e.tag).unwrap_or("line");
                let names: &[&str] = match tag {
                    "line" | "arrow" => &["x1", "y1", "x2", "y2"],
                    "circle" => &["cx", "cy", "r"],
                    "polyline" | "polygon" => &["points"],
                    "text" => &["x", "y"],
                    _ => &["x", "y", "width", "height"],
                };
                let from = self.numbers.len();
                for name in names {
                    let range = text(self, name);
                    let mut found = 0;
                    for part in self.words[range].split([' ', ',', '\n', '\t', '\r']).filter(|p| !p.is_empty()).take(if *name == "points" { POINTS * 2 } else { 1 }) {
                        let size = match part.strip_suffix('%') {
                            Some(v) => v.parse().ok().map(|v: f32| Size::Part(v / 100.0)),
                            None => part.trim_end_matches("px").parse().ok().map(Size::Px),
                        };
                        let good = size.filter(|s| matches!(s, Size::Px(v) | Size::Part(v) if v.is_finite() && v.abs() < 1e6));
                        if good.is_none() {
                            crate::note(&mut self.missing, format!("{name} doesn't understand \"{}\"", part.chars().take(30).collect::<String>()), e.line);
                        }
                        self.numbers.push(good.unwrap_or(Size::Px(0.0)));
                        found += 1;
                    }
                    if found == 0 && *name != "points" {
                        self.numbers.push(Size::Auto);
                    }
                }
                let lift = text(self, "lift");
                let lift = self.words[lift].trim().parse().ok().filter(|v: &f32| v.is_finite() && v.abs() < 1000.0).unwrap_or(0.0);
                let start = self.words.len();
                for child in &e.children {
                    if let crate::markup::Child::Text(p) = child {
                        crate::fill(&mut self.words, p, &self.values, row, e.line, &mut self.missing);
                    }
                }
                self.nodes[n].what = What::Shape(self.extras.len());
                self.extras.push(Extra::Shape { tag, numbers: from..self.numbers.len(), words: start..self.words.len(), lift });
            }
            _ => {}
        }
    }

    pub(crate) fn dressed(&mut self, src: Option<&[Piece]>, frame: Option<&[Piece]>, row: Row, line: usize, style: &mut Style) -> u16 {
        let from = self.words.len();
        let mut picture = (style.picture as usize).checked_sub(1).and_then(|n| self.links.get(n).copied()).unwrap_or(0);
        if let Some(p) = src {
            crate::fill(&mut self.words, p, &self.values, row, line, &mut self.missing);
            let name = self.words[from..].trim();
            picture = self.store.find(name).map_or(0, |n| n as u16 + 1);
            if picture == 0 && !name.is_empty() {
                let says = format!("there is no picture called \"{}\"", name.chars().take(60).collect::<String>());
                crate::note(&mut self.missing, says, line);
            }
            self.words.truncate(from);
        }
        if let Some(p) = frame {
            crate::fill(&mut self.words, p, &self.values, row, line, &mut self.missing);
            let mut parts = self.words[from..].split_whitespace().map(|v| v.parse::<i32>().ok().filter(|v| (0..100000).contains(v)));
            match (parts.next(), parts.next()) {
                (Some(Some(x)), None) => style.frame = [x, -1],
                (Some(Some(x)), Some(Some(y))) => style.frame = [x, y],
                (None, _) => {}
                _ => crate::note(&mut self.missing, "frame needs one or two numbers".into(), line),
            }
            self.words.truncate(from);
        }
        picture
    }
}
