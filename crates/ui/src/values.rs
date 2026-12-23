use std::fmt::{Arguments, Write};

pub type Row = Option<(usize, usize)>;

struct List {
    name: String,
    count: usize,
    rows: Vec<Vec<(String, String)>>,
}

#[derive(Default)]
pub struct Values {
    flat: Vec<(String, String)>,
    lists: Vec<List>,
    scratch: String,
    pub(crate) changed: bool,
}

fn store(fields: &mut Vec<(String, String)>, name: &str, value: &str) -> bool {
    match fields.iter_mut().find(|f| f.0 == name) {
        Some(f) if f.1 == value => false,
        Some(f) => {
            f.1.clear();
            f.1.push_str(value);
            true
        }
        None => {
            fields.push((name.to_string(), value.to_string()));
            true
        }
    }
}

impl Values {
    pub fn set(&mut self, name: &str, value: Arguments) {
        self.scratch.clear();
        let _ = self.scratch.write_fmt(value);
        self.changed |= store(&mut self.flat, name, &self.scratch);
    }

    pub fn flag(&mut self, name: &str, value: bool) {
        self.changed |= store(&mut self.flat, name, if value { "yes" } else { "" });
    }

    pub fn field(&self, name: &str) -> &str {
        self.kept(name).unwrap_or("")
    }

    pub(crate) fn kept(&self, name: &str) -> Option<&str> {
        self.flat.iter().find(|f| f.0.strip_prefix("field.") == Some(name)).map(|f| f.1.as_str())
    }

    pub(crate) fn keep(&mut self, name: &str, value: &str) {
        let known = self.kept(name).is_some();
        if known || name.len() <= 60 && self.flat.iter().filter(|f| f.0.starts_with("field.")).count() < 256 {
            self.changed |= store(&mut self.flat, &format!("field.{name}"), value) && known;
        }
    }

    pub fn rows(&mut self, list: &str, count: usize) {
        let at = self.lists.iter().position(|l| l.name == list).unwrap_or_else(|| {
            self.lists.push(List { name: list.to_string(), count: 0, rows: Vec::new() });
            self.changed = true;
            self.lists.len() - 1
        });
        let l = &mut self.lists[at];
        self.changed |= l.count != count;
        l.count = count;
        if l.rows.len() < count {
            l.rows.resize_with(count, Vec::new);
        }
    }

    pub fn put(&mut self, list: &str, row: usize, name: &str, value: Arguments) {
        self.scratch.clear();
        let _ = self.scratch.write_fmt(value);
        if let Some(fields) = self.lists.iter_mut().find(|l| l.name == list).and_then(|l| l.rows.get_mut(row)) {
            self.changed |= store(fields, name, &self.scratch);
        }
    }

    pub fn list(&self, name: &str) -> Option<(usize, usize)> {
        self.lists.iter().position(|l| l.name == name).map(|n| (n, self.lists[n].count))
    }

    pub(crate) fn get(&self, row: Row, name: &str) -> Option<&str> {
        let own = row.and_then(|(l, r)| self.lists.get(l)?.rows.get(r)).and_then(|fields| fields.iter().find(|f| f.0 == name));
        own.or_else(|| self.flat.iter().find(|f| f.0 == name)).map(|f| f.1.as_str())
    }
}
