use crate::Problem;

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Text(String),
    Value(String),
}

#[derive(Clone, Debug)]
pub enum Child {
    Element(usize),
    Text(Vec<Piece>),
}

#[derive(Clone, Debug, Default)]
pub struct Element {
    pub tag: String,
    pub line: usize,
    pub id: String,
    pub classes: Vec<Piece>,
    pub show: Option<String>,
    pub enabled: Option<String>,
    pub repeat: Option<String>,
    pub action: Vec<Piece>,
    pub width: Vec<Piece>,
    pub more: Vec<(&'static str, Vec<Piece>)>,
    pub parent: Option<usize>,
    pub children: Vec<Child>,
}

#[derive(Default)]
pub struct Document {
    pub elements: Vec<Element>,
}

const EMPTY: [&str; 4] = ["br", "map", "img", "input"];
pub(crate) const SHAPES: [&str; 8] = ["line", "arrow", "circle", "rect", "polyline", "polygon", "image", "text"];

fn extra(tag: &str, shape: bool, key: &str) -> Option<&'static str> {
    let known: &[&'static str] = match tag {
        "img" => &["src", "frame"],
        "input" => &["type", "name", "value", "min", "max", "step", "maxlength", "placeholder"],
        "canvas" => &["name", "over"],
        "line" | "arrow" if shape => &["x1", "y1", "x2", "y2", "lift"],
        "circle" if shape => &["cx", "cy", "r", "lift"],
        "rect" if shape => &["x", "y", "width", "height", "lift"],
        "polyline" | "polygon" if shape => &["points", "lift"],
        "image" if shape => &["src", "frame", "x", "y", "width", "height", "lift"],
        "text" if shape => &["x", "y", "lift"],
        _ => &[],
    };
    known.iter().find(|k| **k == key).copied()
}

impl Element {
    pub fn extra(&self, name: &str) -> Option<&[Piece]> {
        self.more.iter().find(|m| m.0 == name).map(|m| m.1.as_slice())
    }
}
const DEEPEST: usize = 40;
const MOST: usize = 4000;

pub fn pieces(text: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else { break };
        if open > 0 {
            out.push(Piece::Text(decode(&rest[..open])));
        }
        out.push(Piece::Value(rest[open + 1..open + close].trim().to_string()));
        rest = &rest[open + close + 1..];
    }
    if !rest.is_empty() {
        out.push(Piece::Text(decode(rest)));
    }
    out
}

fn decode(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&nbsp;", "\u{a0}"), ("&amp;", "&")].iter().fold(text.to_string(), |t, (a, b)| t.replace(a, b))
}

fn squeeze(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_whitespace() && c != '\u{a0}' {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn void(doc: &Document, n: usize) -> bool {
    let e = &doc.elements[n];
    EMPTY.contains(&e.tag.as_str()) || e.tag != "text" && SHAPES.contains(&e.tag.as_str()) && e.parent.is_some_and(|p| doc.elements[p].tag == "canvas")
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Reader<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn line(&self) -> usize {
        self.text[..self.at].matches('\n').count() + 1
    }

    fn fail<T>(&self, says: impl Into<String>) -> Result<T, Problem> {
        Err(Problem { line: self.line(), says: says.into() })
    }

    fn until(&mut self, stop: impl Fn(char) -> bool) -> &'a str {
        let rest = self.rest();
        let end = rest.find(stop).unwrap_or(rest.len());
        self.at += end;
        &rest[..end]
    }

    fn space(&mut self) {
        self.until(|c| !c.is_whitespace());
    }

    fn eat(&mut self, what: &str) -> bool {
        let found = self.rest().starts_with(what);
        if found {
            self.at += what.len();
        }
        found
    }
}

pub fn parse(text: &str, problems: &mut Vec<Problem>) -> Result<Document, Problem> {
    let mut r = Reader { text, at: 0 };
    let mut doc = Document::default();
    doc.elements.push(Element { tag: "screen".into(), ..Default::default() });
    let mut open = vec![0usize];
    while r.at < text.len() {
        let here = *open.last().unwrap();
        if r.eat("<!--") {
            match r.rest().find("-->") {
                Some(end) => r.at += end + 3,
                None => return r.fail("this comment never ends"),
            }
        } else if r.eat("</") {
            let name = r.until(|c| c == '>' || c.is_whitespace());
            r.space();
            if !r.eat(">") {
                return r.fail(format!("</{name} needs a >"));
            }
            let last = doc.elements[here].children.last();
            if last.is_some_and(|c| matches!(c, Child::Element(n) if doc.elements[*n].tag == name && void(&doc, *n))) {
                continue;
            }
            if open.len() == 1 {
                return r.fail(format!("</{name}> closes something that was never opened"));
            }
            let tag = &doc.elements[here].tag;
            if *tag != name {
                return r.fail(format!("</{name}> found, but <{tag}> is still open"));
            }
            open.pop();
        } else if r.eat("<") {
            let name = r.until(|c| c == '>' || c == '/' || c.is_whitespace()).to_string();
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return r.fail("a tag needs a name straight after the <");
            }
            let mut e = Element { tag: name, line: r.line(), parent: Some(here), ..Default::default() };
            let shape = SHAPES.contains(&e.tag.as_str()) && doc.elements[here].tag == "canvas";
            let mut closed = EMPTY.contains(&e.tag.as_str()) || shape && e.tag != "text";
            loop {
                r.space();
                if r.eat("/>") {
                    closed = true;
                    break;
                }
                if r.eat(">") {
                    break;
                }
                let key = r.until(|c| c == '=' || c == '>' || c == '/' || c.is_whitespace());
                if key.is_empty() {
                    return r.fail(format!("<{} is not finished: it needs a >", e.tag));
                }
                r.space();
                if !r.eat("=") {
                    return r.fail(format!("{key} needs a value, like {key}=\"something\""));
                }
                r.space();
                let quote = if r.eat("\"") { '"' } else if r.eat("'") { '\'' } else { return r.fail(format!("the value of {key} needs quotes")) };
                let value = r.until(|c| c == quote);
                r.at += 1;
                if r.at > text.len() {
                    r.at = text.len();
                    return r.fail(format!("the value of {key} never ends"));
                }
                if let Some(name) = extra(&e.tag, shape, key) {
                    e.more.push((name, pieces(value)));
                    continue;
                }
                match key {
                    "id" => e.id = value.to_string(),
                    "class" => e.classes = pieces(value),
                    "show" => e.show = Some(value.trim().to_string()),
                    "enabled" => e.enabled = Some(value.trim().to_string()),
                    "repeat" => e.repeat = Some(value.trim().to_string()),
                    "action" => e.action = pieces(value),
                    "width" => e.width = pieces(value),
                    _ => problems.push(Problem { line: r.line(), says: format!("<{}> has no setting called {key}", e.tag) }),
                }
            }
            if e.extra("over").is_some_and(|v| *v != [Piece::Text("table".into())]) {
                problems.push(Problem { line: e.line, says: "over only understands \"table\"".into() });
            }
            let n = doc.elements.len();
            if n >= MOST || open.len() >= DEEPEST {
                return r.fail("this layout is too big");
            }
            doc.elements.push(e);
            doc.elements[here].children.push(Child::Element(n));
            if !closed {
                open.push(n);
            }
        } else {
            let words = squeeze(r.until(|c| c == '<'));
            doc.elements[here].children.push(Child::Text(pieces(&words)));
        }
    }
    if open.len() > 1 {
        return r.fail(format!("<{}> is never closed", doc.elements[*open.last().unwrap()].tag));
    }
    Ok(doc)
}
