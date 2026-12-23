use std::sync::OnceLock;

const LIST: &str = include_str!("../blocked-names.txt");
const ALIKE: [(char, &str); 25] = [
    ('a', "4@àáâãäåāăąǎαаᴀ"),
    ('b', "8ßвьƀ"),
    ('c', "çćčĉċсϲ¢"),
    ('d', "ďđԁ"),
    ('e', "3èéêëēĕėęěεеёєэ€"),
    ('f', "ƒф"),
    ('g', "9ğĝġģɡг"),
    ('h', "ĥħнһ"),
    ('i', "ìíîïĩīĭįıιіїи"),
    ('j', "ĵј"),
    ('k', "ķĸκкќ"),
    ('l', "ĺļľŀłӏл"),
    ('m', "м"),
    ('n', "ñńņňŋηпп"),
    ('o', "0òóôõöøōŏőοоσθ"),
    ('p', "ρрþ"),
    ('q', "ԛ"),
    ('r', "ŕŗřя"),
    ('s', "5$śŝşšѕ§"),
    ('t', "7+ţťŧτт†"),
    ('u', "ùúûüũūŭůűųυцμ"),
    ('v', "νѵ"),
    ('w', "ŵωшщѡ"),
    ('y', "ýÿŷγуў¥"),
    ('z', "2źżžζз"),
];

type Runs = Vec<(char, usize)>;

struct Rules {
    inside: Vec<Runs>,
    alone: Vec<Runs>,
    numbers: Vec<&'static str>,
    fine: Vec<&'static str>,
}

fn rules() -> &'static Rules {
    static RULES: OnceLock<Rules> = OnceLock::new();
    RULES.get_or_init(|| {
        let mut rules = Rules { inside: Vec::new(), alone: Vec::new(), numbers: Vec::new(), fine: Vec::new() };
        for line in LIST.lines().map(str::trim).filter(|l| !l.is_empty()) {
            match line.split_at(1) {
                ("=", word) => rules.alone.push(runs(word)),
                ("#", number) => rules.numbers.push(number),
                ("-", word) => rules.fine.push(word),
                _ => rules.inside.push(runs(line)),
            }
        }
        rules
    })
}

fn runs(word: &str) -> Runs {
    let mut out: Runs = Vec::new();
    for c in word.chars() {
        match out.last_mut().filter(|r| r.0 == c) {
            Some(last) => last.1 += 1,
            None => out.push((c, 1)),
        }
    }
    out
}

fn holds(text: &Runs, word: &Runs, whole: bool) -> bool {
    if whole && text.len() != word.len() {
        return false;
    }
    text.windows(word.len()).any(|w| w.iter().zip(word).all(|(a, b)| a.0 == b.0 && a.1 >= b.1))
}

fn plain(c: char, one: char) -> Option<char> {
    let c = match c as u32 {
        wide @ 0xFF01..=0xFF5E => char::from_u32(wide - 0xFEE0).unwrap_or(c),
        _ => c,
    };
    let c = c.to_lowercase().next().unwrap_or(c);
    if c.is_ascii_lowercase() {
        return Some(c);
    }
    if "1!¡|".contains(c) {
        return Some(one);
    }
    ALIKE.iter().find(|a| a.1.contains(c)).map(|a| a.0)
}

fn pieces(name: &str, apart: bool) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut before = ' ';
    for c in name.chars() {
        if c.is_whitespace() || apart && ("_-.,:;/\\*~".contains(c) || c.is_uppercase() && before.is_lowercase()) {
            out.push(String::new());
        }
        if !c.is_whitespace() {
            out.last_mut().unwrap().push(c);
        }
        before = c;
    }
    let mut joined: Vec<String> = Vec::new();
    let mut spelled = false;
    for piece in out.into_iter().filter(|p| !p.is_empty()) {
        let single = piece.chars().count() == 1;
        match joined.last_mut().filter(|_| single && spelled) {
            Some(last) => last.push_str(&piece),
            None => joined.push(piece),
        }
        spelled = single;
    }
    joined
}

fn bad(word: &str, whole: bool) -> bool {
    let rules = rules();
    let mut word = word.to_string();
    rules.fine.iter().for_each(|f| word = word.replace(f, " "));
    let own = runs(&word);
    let short = runs(word.strip_suffix('s').unwrap_or(&word));
    let alone = |w: &Runs| holds(&own, w, true) || holds(&short, w, true);
    rules.alone.iter().any(alone) || rules.inside.iter().any(|w| if whole { alone(w) } else { holds(&own, w, false) })
}

pub fn decent(name: &str) -> bool {
    let digits: String = name.chars().filter(char::is_ascii_digit).collect();
    if rules().numbers.iter().any(|n| digits.contains(n)) {
        return false;
    }
    for one in ['i', 'l'] {
        let letters = |text: &str| text.chars().filter_map(|c| plain(c, one)).collect::<String>();
        if bad(&letters(name), true) {
            return false;
        }
        for piece in [false, true].into_iter().flat_map(|apart| pieces(name, apart)) {
            let core = piece.trim_matches(|c: char| !c.is_alphabetic());
            if bad(&letters(&piece), false) || bad(&letters(core), false) {
                return false;
            }
        }
    }
    true
}

pub fn tidy(text: &str, most: usize) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let kept: String = words.chars().filter(|c| c.is_ascii_graphic() || *c == ' ' || c.is_alphanumeric()).take(most).collect();
    kept.trim().to_string()
}

pub fn proper(text: &str, most: usize) -> String {
    Some(tidy(text, most)).filter(|t| decent(t)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyday_names_are_fine() {
        let names = "Sam|Alex|Zoë|Scunthorpe|Penistone|Cockburn|Hancock|Peacock|Dick|Dickens|Assassin|Class 4|Bass|Grape|Drapes|Therapist|Niger|Nigeria|Nigel|\
            Snigger|Montenegro|Raccoon|Pakistan|Yamashita|Shiitake|Bus Hit|Saltwater|Swanky|Nazir|Arsenal|Essex|Sussex|Middlesex|Titan|Titus|Cumbria|Document|Analyst|\
            Canal|Pen Island|Sam 88|1066|Fukuda|Isis|Spicy|Spice|Chinka|Homer|Japan|Jasper|Abode|Prickle|Circumvent|Accumulate|Basement|Kofi|Dyke|Bob's game|\
            Friday night|The table|Tank Boss|Green Army|Sgt. Plastic|a b c|x X x|Player 1|Мария|Иван|世界|Müller|Łukasz|Fagan|Cassandra|Harass|Mass|Push it|Wash it|Computer|Anna Lee|Banal|Skunk";
        let wrong: Vec<&str> = names.split('|').map(str::trim).filter(|n| !decent(n)).collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn blocked_names_are_caught_however_they_are_written() {
        for word in LIST.lines().filter(|l| !l.starts_with('-')) {
            let word = word.trim_start_matches(['=', '#']);
            let spaced = word.chars().map(|c| format!("{c} ")).collect::<String>();
            let dotted = word.chars().map(|c| format!("{c}.")).collect::<String>();
            let long = word.chars().map(|c| if c.is_ascii_digit() { c.to_string() } else { format!("{c}{c}{c}") }).collect::<String>();
            for name in [word.to_string(), word.to_uppercase(), format!("xx {word} 99"), format!("{word}77"), format!("Big_{word}"), spaced, dotted, long] {
                assert!(!decent(&name), "{name}");
            }
        }
        for name in ["$h1t", "a55", "@ss", "Fu ck", "fück", "ｆｕｃｋ", "сука", "N1gga", "DirtyNazi", "H1tl3r", "mr.rape", "14 88", "B1tch", "s.h.i.t", "s|ut"] {
            assert!(!decent(name), "{name}");
        }
    }

    #[test]
    fn names_are_tidied() {
        assert_eq!(tidy("  Sam \n the\u{202e} great, second of that name ", 16), "Sam the great, s");
        assert_eq!((proper("Sam", 16).as_str(), proper("hitler", 16).as_str()), ("Sam", ""));
    }

    #[test]
    fn every_line_of_the_list_is_usable() {
        let mut seen = std::collections::HashSet::new();
        for line in LIST.lines() {
            assert!(seen.insert(line) && line.trim() == line && line.trim_start_matches(['=', '#', '-']).chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()), "{line}");
        }
    }
}
