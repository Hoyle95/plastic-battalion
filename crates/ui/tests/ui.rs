use ui::font::Font;
use ui::{Hit, Quad, Ui};

const LAYOUT: &str = include_str!("../../../assets/ui/screen.html");
const STYLE: &str = include_str!("../../../assets/ui/screen.css");

fn new(layout: &str, style: &str) -> Ui {
    let mut ui = Ui::new(Font::read(include_bytes!("../../../assets/ui/font.bin")));
    assert_eq!(ui.load(layout, style).unwrap(), []);
    ui
}

fn show(ui: &mut Ui) {
    ui.update([1000.0, 500.0], 1.0, None, false);
}

fn boxes(ui: &Ui) -> Vec<&Quad> {
    ui.quads.iter().filter(|q| q.kind == 0).collect()
}

#[test]
fn the_games_own_screen_has_no_mistakes() {
    for layout in [LAYOUT, include_str!("../../../assets/ui/menu.html"), include_str!("../../../assets/ui/settings.html")] {
        let mut ui = Ui::new(Font::read(include_bytes!("../../../assets/ui/font.bin")));
        let mut store = ui::picture::Store::default();
        store.add("icons.png", include_bytes!("../../../assets/ui/icons.png")).unwrap();
        store.add("pixel.png", include_bytes!("../../../assets/ui/pixel.png")).unwrap();
        assert!(ui.dress(store).is_empty());
        assert_eq!(ui.load(layout, STYLE).unwrap(), []);
    }
}

#[test]
fn rows_columns_and_growing() {
    let css = "#a { display: flex; width: 400px; height: 100px; padding: 10px; gap: 5px; } .x { width: 50px; } .y { flex-grow: 1; }";
    let mut ui = new("<div id='a'><div id='p' class='x'></div><div id='q' class='y'></div><div id='r' class='x'></div></div>", css);
    show(&mut ui);
    assert_eq!(ui.place("p"), Some([10.0, 10.0, 50.0, 80.0]));
    assert_eq!(ui.place("q"), Some([65.0, 10.0, 270.0, 80.0]));
    assert_eq!(ui.place("r"), Some([340.0, 10.0, 50.0, 80.0]));
}

#[test]
fn corners_and_centres() {
    let css = "div { position: absolute; width: 100px; height: 40px; } #b { right: 20px; bottom: 10px; } #c { left: 0; right: 0; width: auto; display: flex; justify-content: center; } #d { position: static; }";
    let mut ui = new("<div id='b'></div><div id='c'><div id='d'></div></div>", css);
    show(&mut ui);
    assert_eq!(ui.place("b"), Some([880.0, 450.0, 100.0, 40.0]));
    assert_eq!(ui.place("c"), Some([0.0, 0.0, 1000.0, 40.0]));
    assert_eq!(ui.place("d"), Some([450.0, 0.0, 100.0, 40.0]));
}

#[test]
fn borders_can_have_four_colours() {
    let mut ui = new("<div id='a'></div>", "#a { width: 50px; height: 20px; background: #000; border: 2px solid; border-color: #f00 #0f0 #00f #fff; }");
    show(&mut ui);
    let found: Vec<_> = boxes(&ui).iter().map(|q| (q.low, q.size, q.back[0])).collect();
    let (x, y) = (found[0].0[0], found[0].0[1]);
    let [w, h] = found[0].1;
    assert_eq!(found[1..], [
        ([x, y], [w, 2.0], 0xff0000ff),
        ([x + w - 2.0, y], [2.0, h], 0xff00ff00),
        ([x, y + h - 2.0], [w, 2.0], 0xffff0000),
        ([x, y], [2.0, h - 2.0], 0xffffffff),
    ]);
}

#[test]
fn metal_and_stencils() {
    let mut ui = new("<div id='a'>Ab-1</div>", "#a { width: 90px; height: 40px; background: #456; border: 9px solid #123; appearance: casing; font-family: stencil; }");
    show(&mut ui);
    assert_eq!(ui.quads[0].kind, 3);
    assert_eq!(ui.quads[0].data[..2], [1.0, 9.0]);
    assert_eq!(ui.quads.iter().filter(|q| q.kind == 1).count(), 4);
    for c in "ABCZ059".chars() {
        assert_ne!(ui.font().glyph(char::from_u32(0xe000 + c as u32).unwrap()).at, ui.font().glyph('?').at);
    }
}

#[test]
fn text_wraps_inside_its_box() {
    let mut ui = new("<div id='a'>one two three four five six seven eight</div>", "#a { position: absolute; width: 120px; font-size: 20px; line-height: 1; }");
    show(&mut ui);
    let tall = ui.place("a").unwrap()[3];
    assert!((60.0..=100.0).contains(&tall) && tall % 20.0 == 0.0, "{tall}");
    assert_eq!(ui.quads.len(), "onetwothreefourfivesixseveneight".len());
    assert!(ui.quads.iter().all(|q| q.low[0] > -10.0 && q.low[0] + q.size[0] < 130.0));
}

#[test]
fn the_most_exact_rule_wins() {
    let css = "#a { background: #010101; } .b { background: #020202; } div { background: #030303; } .b.c { background: #040404; } section > .b { background: #050505; }";
    let mut ui = new("<div id='a' class='b c'>x</div><div class='b c'>x</div><div class='b'>x</div><div>x</div><section><div class='b'>x</div></section>", css);
    show(&mut ui);
    let seen: Vec<u32> = boxes(&ui).iter().map(|q| q.back[0] & 255).collect();
    assert_eq!(seen, [1, 4, 2, 3, 5]);
}

#[test]
fn only_changes_cause_work() {
    let mut ui = new("<b>{gold}</b>", "");
    ui.values.set("gold", format_args!("5"));
    show(&mut ui);
    let first = ui.version;
    for _ in 0..10 {
        ui.values.set("gold", format_args!("5"));
        show(&mut ui);
    }
    assert_eq!(ui.version, first);
    ui.values.set("gold", format_args!("50"));
    show(&mut ui);
    assert_eq!((ui.version, ui.quads.len()), (first + 1, 2));
}

#[test]
fn repeated_buttons_can_be_pressed() {
    let css = "#a { display: flex; } button { width: 100px; height: 30px; background: #111; } button:hover { background: #222; } button:disabled { background: #333; }";
    let mut ui = new("<div id='a'><button repeat='list' action='make:{name}' enabled='able'>{name}</button></div>", css);
    ui.values.rows("list", 2);
    for (i, (name, able)) in [("tank", "yes"), ("boat", "")].into_iter().enumerate() {
        ui.values.put("list", i, "name", format_args!("{name}"));
        ui.values.put("list", i, "able", format_args!("{able}"));
    }
    ui.update([1000.0, 500.0], 1.0, Some([50.0, 10.0]), false);
    assert_eq!(boxes(&ui).iter().map(|q| q.back[0] & 255).collect::<Vec<_>>(), [0x22, 0x33]);
    assert_eq!(ui.hit([50.0, 10.0]), Hit::Action("make:tank"));
    assert_eq!(ui.hit([150.0, 10.0]), Hit::Panel);
    assert_eq!(ui.hit([500.0, 300.0]), Hit::Nothing);
    ui.values.rows("list", 0);
    show(&mut ui);
    assert_eq!(ui.hit([50.0, 10.0]), Hit::Nothing);
}

#[test]
fn the_map_says_where_it_was_pressed() {
    let mut ui = new("<map/>", "map { width: 200px; height: 100px; }");
    ui.update([2000.0, 1000.0], 2.0, None, false);
    assert_eq!(ui.hit([200.0, 50.0]), Hit::Map([0.5, 0.25]));
}

#[test]
fn mistakes_name_their_line() {
    let mut ui = new("", "");
    let layout = |ui: &mut Ui, text: &str| ui.load(text, "").unwrap_err();
    let bad = layout(&mut ui, "<div>\n<b>hi</div>");
    assert_eq!((bad.line, bad.says.as_str()), (2, "</div> found, but <b> is still open"));
    assert_eq!(layout(&mut ui, "<div>\n\n<b").line, 3);
    assert_eq!(layout(&mut ui, "<div class='x>").line, 1);
    let list = ui.load("<div colour='red'></div>", "a {\n color: rouge;\n flot: left;\n width: 4em;\n}\nb { color: var(--no); }").unwrap();
    assert_eq!(list.iter().map(|p| p.line).collect::<Vec<_>>(), [1, 2, 3, 4, 6]);
    ui.load("<div>\n{nothing}</div>", "").unwrap();
    show(&mut ui);
    assert_eq!(ui.missing.len(), 1);
}

#[test]
fn broken_files_never_crash() {
    let mut seed = 7u64;
    let mut random = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n.max(1)
    };
    let junk = ["<", ">", "{", "}", "\"", "'", "/", "é", ":", ";", "(", ")", "var(--edge)", "9999999999px", "-5px", "%", "<b>", "&", "*", "#", ".", ","];
    let mut ui = Ui::new(Font::read(include_bytes!("../../../assets/ui/font.bin")));
    ui.values.rows("commands", 3);
    ui.values.flag("match", true);
    ui.values.flag("stats", true);
    for _ in 0..1500 {
        let mut files = [LAYOUT.to_string(), STYLE.to_string()];
        for file in &mut files {
            for _ in 0..random(6) {
                let at = |f: &String, mut i: usize| {
                    while !f.is_char_boundary(i) {
                        i -= 1;
                    }
                    i
                };
                let from = at(file, random(file.len()));
                let to = at(file, (from + random(30)).min(file.len()));
                let new = if random(3) == 0 { "" } else { junk[random(junk.len())] };
                file.replace_range(from..to.max(from), new);
            }
        }
        if ui.load(&files[0], &files[1]).is_ok() {
            ui.update([1280.0, 720.0], 1.0, Some([random(1280) as f32, random(720) as f32]), random(2) == 0);
            ui.hit([random(1280) as f32, random(720) as f32]);
            assert!(ui.quads.iter().all(|q| q.low.iter().chain(&q.size).chain(&q.data).all(|v| v.is_finite())));
        }
    }
}
