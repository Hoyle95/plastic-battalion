use crate::Key;
use std::ops::Range;

const LONGEST: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stroke {
    Type(char),
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Back,
    Delete,
    Tab,
    Enter,
    Escape,
    All,
    Copy,
    Cut,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    pub least: f64,
    pub most: f64,
    pub step: f64,
    pub digits: usize,
}

impl Number {
    pub fn new(least: &str, most: &str, step: &str) -> Number {
        let read = |t: &str| t.trim().parse::<f64>().ok().filter(|v| v.is_finite() && v.abs() < 1e12);
        let least = read(least).unwrap_or(-1e12);
        let digits = step.trim().split_once('.').map_or(0, |(_, d)| d.len().min(6));
        Number { least, most: read(most).unwrap_or(1e12).max(least), step: read(step).filter(|v| *v > 0.0).unwrap_or(1.0), digits }
    }

    pub fn show(&self, v: f64) -> String {
        let text = format!("{:.*}", self.digits, v.clamp(self.least, self.most));
        if text.starts_with('-') && !text.contains(|c: char| ('1'..='9').contains(&c)) { text[1..].to_string() } else { text }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum After {
    Nothing,
    Changed,
    Copied(String),
    Done(i32),
    Left,
}

pub struct Edit {
    pub key: Key,
    pub text: Vec<char>,
    pub caret: usize,
    pub mark: usize,
    pub shift: f32,
    pub number: Option<Number>,
    pub most: usize,
    before: String,
}

fn part_of_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Edit {
    pub fn new(key: Key, text: &str, number: Option<Number>, most: usize) -> Edit {
        let letters: Vec<char> = text.chars().filter(|c| !c.is_control()).take(LONGEST).collect();
        Edit { key, caret: letters.len(), mark: 0, text: letters, shift: 0.0, number, most: most.clamp(1, LONGEST), before: text.to_string() }
    }

    pub fn picked(&self) -> Range<usize> {
        self.caret.min(self.mark)..self.caret.max(self.mark)
    }

    pub fn put(&mut self, at: usize, more: bool) {
        self.caret = at.min(self.text.len());
        if !more {
            self.mark = self.caret;
        }
    }

    pub fn all(&mut self) {
        (self.mark, self.caret) = (0, self.text.len());
    }

    pub fn result(&self) -> String {
        let text: String = self.text.iter().collect();
        match self.number {
            None => text,
            Some(n) => text.trim().parse::<f64>().ok().filter(|v| v.is_finite()).map_or(self.before.clone(), |v| n.show(v)),
        }
    }

    pub fn changed(&self) -> bool {
        let new = self.result();
        let same = self.number.is_some() && new.parse::<f64>().ok() == self.before.trim().parse().ok();
        !same && new != self.before
    }

    fn cut(&mut self) -> bool {
        let range = self.picked();
        let some = !range.is_empty();
        self.text.drain(range.clone());
        self.put(range.start, false);
        some
    }

    fn step(&mut self, by: f64) {
        let Some(n) = self.number else { return };
        let old = self.result().parse::<f64>().unwrap_or(n.least.max(0.0));
        self.text = n.show(old + by * n.step).chars().collect();
        self.all();
    }

    fn hop(&self, way: i32) -> usize {
        let mut at = self.caret;
        if way < 0 {
            while at > 0 && !part_of_word(self.text[at - 1]) {
                at -= 1;
            }
            while at > 0 && part_of_word(self.text[at - 1]) {
                at -= 1;
            }
        } else {
            while at < self.text.len() && part_of_word(self.text[at]) {
                at += 1;
            }
            while at < self.text.len() && !part_of_word(self.text[at]) {
                at += 1;
            }
        }
        at
    }

    pub fn stroke(&mut self, stroke: Stroke, shift: bool, ctrl: bool) -> After {
        let range = self.picked();
        match stroke {
            Stroke::Type(c) => {
                let fits = match self.number {
                    None => !c.is_control(),
                    Some(n) => c.is_ascii_digit() || c == '-' && n.least < 0.0 || c == '.' && n.digits > 0,
                };
                if !fits || self.text.len() - range.len() >= self.most {
                    return After::Nothing;
                }
                self.cut();
                self.text.insert(self.caret, c);
                self.put(self.caret + 1, false);
            }
            Stroke::Left if !range.is_empty() && !shift => self.put(range.start, false),
            Stroke::Right if !range.is_empty() && !shift => self.put(range.end, false),
            Stroke::Left => self.put(if ctrl { self.hop(-1) } else { self.caret.saturating_sub(1) }, shift),
            Stroke::Right => self.put(if ctrl { self.hop(1) } else { self.caret + 1 }, shift),
            Stroke::Up | Stroke::Down if self.number.is_some() => {
                self.step(if stroke == Stroke::Up { 1.0 } else { -1.0 } * if shift { 10.0 } else { 1.0 });
            }
            Stroke::Up | Stroke::Home => self.put(0, shift),
            Stroke::Down | Stroke::End => self.put(self.text.len(), shift),
            Stroke::Back | Stroke::Delete => {
                if !self.cut() {
                    let to = match (stroke == Stroke::Back, ctrl) {
                        (true, true) => self.hop(-1),
                        (true, false) => self.caret.saturating_sub(1),
                        (false, true) => self.hop(1),
                        (false, false) => (self.caret + 1).min(self.text.len()),
                    };
                    self.mark = to;
                    self.cut();
                }
            }
            Stroke::Tab => return After::Done(if shift { -1 } else { 1 }),
            Stroke::Enter => return After::Done(0),
            Stroke::Escape => return After::Left,
            Stroke::All => self.all(),
            Stroke::Copy | Stroke::Cut => {
                if range.is_empty() {
                    return After::Nothing;
                }
                let text = self.text[range].iter().collect();
                if stroke == Stroke::Cut {
                    self.cut();
                }
                return After::Copied(text);
            }
        }
        After::Changed
    }
}
