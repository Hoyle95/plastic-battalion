use crate::edit::{After, Edit, Stroke};
use crate::css::SCROLL;
use crate::paint::{THUMB, both, corners, face, within};
use crate::{Extra, Key, Ui, What, fill, spare};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Grab {
    None,
    Bar(Key, usize, f32),
    Text,
    Slide(Key),
}

impl Ui {
    fn slide(&mut self, key: Key, axis: usize, to: f32) {
        let n = self.scrolls.iter().position(|s| s.0 == key).unwrap_or_else(|| {
            if self.scrolls.len() >= 256 {
                self.scrolls.clear();
            }
            self.scrolls.push((key, [0.0; 2]));
            self.scrolls.len() - 1
        });
        self.scrolls[n].1[axis] = to.max(0.0);
        self.moved = true;
    }

    pub fn wheel(&mut self, at: [f32; 2], by: [f32; 2]) -> bool {
        let mut next = self.over(at);
        let mut found = false;
        while let Some(n) = next {
            let node = &self.nodes[n];
            next = node.parent;
            let Some(v) = node.view else { continue };
            let key = (node.element, node.row);
            let clip = node.style.clip;
            let now = self.scrolled(v);
            for axis in [1, 0] {
                let most = spare(&self.views[v], axis);
                if clip[axis] < SCROLL || most <= 0.0 {
                    continue;
                }
                found = true;
                let to = (now[axis] - by[axis] * 48.0).clamp(0.0, most);
                if by[axis] != 0.0 && to != now[axis] {
                    self.slide(key, axis, to);
                    return true;
                }
            }
        }
        found
    }

    pub fn press(&mut self, at: [f32; 2], clicks: u8, shift: bool) -> bool {
        self.grab = Grab::None;
        let p = at.map(|v| v / self.scale);
        let over = self.over(at);
        let bar = self.bars.iter().rev().find(|b| over == Some(b.node) && within(p, both(corners(b.track), b.clip)));
        if let Some(b) = bar {
            let (node, axis) = (&self.nodes[b.node], b.axis);
            let hold = if within(p, corners(b.thumb)) { p[axis] - b.thumb[axis] } else { b.thumb[2 + axis] * 0.5 };
            self.grab = Grab::Bar((node.element, node.row), axis, hold);
            self.drag(at);
            return true;
        }
        if let Some(n) = over.filter(|n| matches!(self.nodes[*n].what, What::Slide(_))) {
            self.finish(true);
            if self.nodes[n].enabled {
                self.grab = Grab::Slide((self.nodes[n].element, self.nodes[n].row));
                self.drag(at);
            }
            return true;
        }
        let field = over.filter(|n| matches!(self.nodes[*n].what, What::Field(_)) && self.nodes[*n].enabled);
        let key = field.map(|n| (self.nodes[n].element, self.nodes[n].row));
        if self.edit.as_ref().is_some_and(|e| Some(e.key) != key) {
            self.finish(true);
        }
        let Some(n) = field else { return false };
        let fresh = self.edit.is_none();
        if fresh {
            self.focus(n);
        }
        let to = self.letter(n, p[0]);
        if let Some(e) = &mut self.edit {
            if clicks > 1 {
                e.all();
            } else {
                e.put(to, shift && !fresh);
                self.grab = Grab::Text;
            }
        }
        (self.typed, self.moved) = (true, true);
        true
    }

    pub fn drag(&mut self, at: [f32; 2]) -> bool {
        let p = at.map(|v| v / self.scale);
        match self.grab {
            Grab::None => return false,
            Grab::Bar(key, axis, hold) => {
                let Some(b) = self.bars.iter().find(|b| b.axis == axis && (self.nodes[b.node].element, self.nodes[b.node].row) == key) else { return true };
                let Some(v) = self.nodes[b.node].view else { return true };
                let room = b.track[2 + axis] - b.thumb[2 + axis];
                let part = if room > 0.0 { ((p[axis] - hold - b.track[axis]) / room).clamp(0.0, 1.0) } else { 0.0 };
                self.slide(key, axis, part * spare(&self.views[v], axis));
            }
            Grab::Slide(key) => {
                if let Some(n) = self.nodes.iter().position(|n| (n.element, n.row) == key && n.enabled) {
                    self.pull(n, p[0]);
                }
            }
            Grab::Text => {
                let Some(key) = self.edit.as_ref().map(|e| e.key) else { return true };
                let Some(n) = self.slots.iter().map(|s| s.node).find(|n| (self.nodes[*n].element, self.nodes[*n].row) == key) else { return true };
                let to = self.letter(n, p[0]);
                if let Some(e) = &mut self.edit
                    && e.caret != to
                {
                    e.put(to, true);
                    (self.typed, self.moved) = (true, true);
                }
            }
        }
        true
    }

    fn pull(&mut self, n: usize, x: f32) {
        let What::Slide(at) = self.nodes[n].what else { return };
        let Extra::Slide { value, name, number } = &self.extras[at] else { return };
        let (seen, wide) = (self.nodes[n].seen, self.nodes[n].style.border * 2.0 + THUMB);
        let part = ((x - seen[0] - wide * 0.5) / (seen[2] - wide).max(1.0)).clamp(0.0, 1.0) as f64;
        let steps = (part * (number.most - number.least) / number.step).round();
        let text = number.show(if part == 1.0 { number.most } else { number.least + steps * number.step });
        if text.parse() == Ok(*value) {
            return;
        }
        if !name.is_empty() {
            self.values.keep(&self.words[name.clone()], &text);
        }
        self.stale = true;
        self.say(n, text);
    }

    fn say(&mut self, n: usize, text: String) {
        let from = &self.doc.elements[self.nodes[n].element];
        let mut action = String::new();
        fill(&mut action, &from.action, &self.values, self.nodes[n].row, from.line, &mut self.missing);
        if !action.is_empty() {
            self.said.push((action, text));
        }
    }

    pub fn release(&mut self) {
        self.grab = Grab::None;
    }

    fn letter(&self, n: usize, x: f32) -> usize {
        let (Some(slot), Some(e)) = (self.slots.iter().find(|s| s.node == n), &self.edit) else { return 0 };
        let mut left = slot.left;
        for (i, c) in e.text.iter().enumerate() {
            let wide = face(&self.font, &self.faces, &self.nodes[n].style, *c, self.scale).1;
            if x < left + wide * 0.5 {
                return i;
            }
            left += wide;
        }
        e.text.len()
    }

    pub fn typing(&self) -> bool {
        self.edit.is_some()
    }

    pub fn typing_in(&self, id: &str) -> bool {
        self.edit.as_ref().is_some_and(|e| self.doc.elements.get(e.key.0).is_some_and(|el| el.id == id))
    }

    pub fn begin_in(&mut self, id: &str) {
        let found = self.slots.iter().map(|s| s.node).find(|n| self.doc.elements[self.nodes[*n].element].id == id);
        if let Some(n) = found {
            self.focus(n);
        }
    }

    pub fn begin(&mut self) -> bool {
        let first = self.slots.iter().map(|s| s.node).find(|&n| {
            let node = &self.nodes[n];
            let seen = both(corners(node.seen), node.clip);
            let middle = [(seen[0] + seen[2]) * 0.5 * self.scale, (seen[1] + seen[3]) * 0.5 * self.scale];
            node.enabled && self.over(middle) == Some(n)
        });
        if let Some(n) = first {
            self.focus(n);
        }
        first.is_some()
    }

    fn focus(&mut self, n: usize) {
        let What::Field(at) = self.nodes[n].what else { return };
        let Extra::Field { value, number, most, .. } = &self.extras[at] else { return };
        self.edit = Some(Edit::new((self.nodes[n].element, self.nodes[n].row), &self.words[value.clone()], *number, *most));
        (self.typed, self.stale) = (true, true);
        self.reveal(n);
    }

    pub(crate) fn reveal(&mut self, n: usize) {
        let r = self.nodes[n].rect;
        let mut up = self.nodes[n].parent;
        while let Some(p) = up {
            up = self.nodes[p].parent;
            let Some(v) = self.nodes[p].view else { continue };
            let (view, now, clip) = (self.views[v].rect, self.scrolled(v), self.nodes[p].style.clip);
            for axis in (0..2).filter(|a| clip[*a] >= SCROLL) {
                let at = r[axis] - view[axis];
                let to = now[axis].clamp((at + r[2 + axis] - view[2 + axis]).min(at), at.max(0.0));
                if to != now[axis] {
                    self.slide((self.nodes[p].element, self.nodes[p].row), axis, to);
                }
            }
        }
    }

    fn finish(&mut self, keep: bool) {
        let Some(e) = self.edit.take() else { return };
        self.stale = true;
        let Some(n) = self.nodes.iter().position(|n| (n.element, n.row) == e.key) else { return };
        let What::Field(at) = self.nodes[n].what else { return };
        if !keep || !e.changed() {
            return;
        }
        let text = e.result();
        if let Some(Extra::Field { name, .. }) = self.extras.get(at)
            && !name.is_empty()
        {
            self.values.keep(&self.words[name.clone()], &text);
        }
        self.say(n, text);
    }

    pub fn said(&mut self) -> Option<(String, String)> {
        if self.said.is_empty() { None } else { Some(self.said.remove(0)) }
    }

    pub fn stroke(&mut self, stroke: Stroke, shift: bool, ctrl: bool) -> Option<String> {
        let e = self.edit.as_mut()?;
        let key = e.key;
        let after = e.stroke(stroke, shift, ctrl);
        (self.typed, self.moved) = (true, true);
        match after {
            After::Copied(text) => return Some(text),
            After::Left => self.finish(false),
            After::Done(way) => {
                self.finish(true);
                if way != 0 {
                    self.next(key, way);
                }
            }
            _ => {}
        }
        None
    }

    fn next(&mut self, key: Key, way: i32) {
        let count = self.slots.len();
        let Some(at) = self.slots.iter().position(|s| (self.nodes[s.node].element, self.nodes[s.node].row) == key) else { return };
        for i in 1..count {
            let to = self.slots[if way > 0 { at + i } else { at + count - i } % count].node;
            let node = &self.nodes[to];
            let seen = both(corners(node.seen), node.clip);
            let hidden = seen[2] <= seen[0] || seen[3] <= seen[1];
            let middle = [(seen[0] + seen[2]) * 0.5 * self.scale, (seen[1] + seen[3]) * 0.5 * self.scale];
            if node.enabled && (hidden || self.over(middle) == Some(to)) {
                return self.focus(to);
            }
        }
    }
}
