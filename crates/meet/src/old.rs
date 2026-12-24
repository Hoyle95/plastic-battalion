use crate::talk::OTHER;

const OLD: &[u8; 4] = b"PBM1";
const HINT: &str = "Update to play online";

pub fn seen(data: &[u8]) -> Option<u64> {
    let (_, cookie) = data.strip_prefix(OLD)?.split_first().filter(|(kind, _)| (1..=5).contains(*kind))?;
    cookie.first_chunk::<8>().map(|c| u64::from_le_bytes(*c))
}

fn start(kind: u8) -> Vec<u8> {
    let mut out = OLD.to_vec();
    out.push(kind);
    out
}

pub fn cookie(cookie: u64) -> Vec<u8> {
    let mut out = start(65);
    out.extend(cookie.to_le_bytes());
    out
}

pub fn answer(data: &[u8], newest: &str) -> Option<Vec<u8>> {
    let text = |out: &mut Vec<u8>, text: &str| {
        out.push(text.len() as u8);
        out.extend(text.as_bytes());
    };
    match data[4] {
        kind @ (1 | 4) => {
            let mut out = start(if kind == 1 { 66 } else { 69 });
            out.extend(data.get(13..21)?);
            out.push(OTHER);
            Some(out)
        }
        3 => {
            let mut out = start(71);
            out.extend([0, 1]);
            text(&mut out, HINT);
            text(&mut out, "0");
            out.extend([0; 3]);
            Some(out)
        }
        5 => {
            let mut out = start(72);
            text(&mut out, newest);
            Some(out)
        }
        _ => None,
    }
}
