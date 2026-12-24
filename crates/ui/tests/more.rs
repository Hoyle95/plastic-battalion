use ui::edit::Stroke;
use ui::font::Font;
use ui::picture::{Store, read};
use ui::{Hit, Quad, Ui};

const FULL: &[u8] = include_bytes!("pictures/full.png");
const FEW: &[u8] = include_bytes!("pictures/few.png");
const PLAIN: &[u8] = include_bytes!("pictures/plain.png");
const DEEP: &[u8] = include_bytes!("pictures/deep.png");
const BITS: &[u8] = include_bytes!("pictures/bits.png");
const PICTURE: u32 = 7;
const LINE: u32 = 8;
const TRIANGLE: u32 = 9;

fn bare() -> Ui {
    let mut ui = Ui::new(Font::read(include_bytes!("../../../assets/ui/font.bin")));
    let mut store = Store::default();
    store.add("full.png", FULL).unwrap();
    store.add("few.png", FEW).unwrap();
    assert_eq!(ui.dress(store), Vec::<String>::new());
    ui
}

fn new(layout: &str, style: &str) -> Ui {
    let mut ui = bare();
    assert_eq!(ui.load(layout, style).unwrap(), []);
    ui
}

fn show(ui: &mut Ui) {
    ui.update([1000.0, 500.0], 1.0, None, false);
}

fn kind(ui: &Ui, kind: u32) -> Vec<Quad> {
    ui.quads.iter().filter(|q| q.kind == kind).copied().collect()
}

fn random(seed: &mut u64, n: usize) -> usize {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 33) as usize % n.max(1)
}

#[test]
fn every_kind_of_picture_reads() {
    let at = |file: &[u8], x: usize, y: usize| {
        let p = read(file).unwrap();
        let i = (y * p.size[0] + x) * 4;
        <[u8; 4]>::try_from(&p.pixels[i..i + 4]).unwrap()
    };
    for (x, y) in [(0, 0), (39, 29), (7, 4), (20, 13), (11, 28), (3, 2)] {
        let c = [(x * 6) as u8, (y * 8) as u8, (x * y) as u8];
        assert_eq!(at(PLAIN, x, y), [c[0], c[1], c[2], 255]);
        assert_eq!(at(FULL, x, y), if (x + y) % 3 > 0 { [c[0], c[1], c[2], 255] } else { [0; 4] });
        let few = [[0, 0, 0, 0], [255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [9, 8, 7, 255]];
        assert_eq!(at(FEW, x, y), few[(x / 3 + y) % 5]);
        let v = ((x * 1000 + y) >> 8) as u8;
        assert_eq!(at(DEEP, x, y), [v, v, v, 255]);
        let v = ((x + y) % 2 * 255) as u8;
        assert_eq!(at(BITS, x, y), [v, v, v, 255]);
    }
    assert_eq!(read(BITS).unwrap().size, [41, 30]);
}

#[test]
fn junk_pictures_never_crash() {
    let mut seed = 3;
    for i in 0..6000 {
        let mut file = [FULL, FEW, PLAIN, DEEP, BITS][i % 5].to_vec();
        for _ in 0..1 + random(&mut seed, 4) {
            let at = random(&mut seed, file.len());
            match random(&mut seed, 4) {
                0 => file.truncate(at),
                1 => file.insert(at, random(&mut seed, 256) as u8),
                _ => file[at] = random(&mut seed, 256) as u8,
            }
            if file.is_empty() {
                break;
            }
        }
        if let Ok(p) = read(&file) {
            assert_eq!(p.pixels.len(), p.size[0] * p.size[1] * 4);
        }
    }
    let mut huge = FULL.to_vec();
    huge[16..24].copy_from_slice(&[0x7f, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xff, 0xff]);
    assert!(read(&huge).is_err());
    assert!(read(b"GIF89a").is_err());
    assert!(read(b"").is_err());
}

#[test]
fn pictures_have_a_limit_together() {
    let mut store = Store::default();
    let mut big = FULL.to_vec();
    big[16..24].copy_from_slice(&[0, 0, 8, 0, 0, 0, 8, 0]);
    store.add("one.png", FULL).unwrap();
    assert!(store.add("big.png", &big).unwrap_err().contains("no room"));
    assert_eq!(store.count(), 1);
}

#[test]
fn a_picture_has_its_own_size_and_frames() {
    let css = "#a { sprite-cell: 10px 10px; } #b { width: 80px; } #c { sprite-cell: 10px; sprite-frame: 5; width: 20px; height: 20px; }";
    let mut ui = new("<img id='a' src='full.png' frame='{n}'/><img id='b' src='FULL.png'/><img id='c' src='full.png'/>", css);
    ui.values.set("n", format_args!("6"));
    show(&mut ui);
    assert_eq!(ui.place("a").unwrap()[2..], [10.0, 10.0]);
    assert_eq!(ui.place("b").unwrap()[2..], [80.0, 60.0]);
    let found = kind(&ui, PICTURE);
    let start = found[1].data;
    assert_eq!(start[2..], [40.0, 30.0]);
    assert_eq!([found[0].data[0] - start[0], found[0].data[1] - start[1], found[0].data[2]], [20.0, 10.0, 10.0]);
    assert_eq!([found[2].data[0] - start[0], found[2].data[1] - start[1]], [10.0, 10.0]);
    assert!(ui.missing.is_empty());
    ui.values.set("n", format_args!("99"));
    show(&mut ui);
    assert_eq!(ui.missing.len(), 1);
}

#[test]
fn pictures_fit_their_box() {
    let css = "div { width: 100px; height: 100px; background: url(full.png); } .contain { background-size: contain; background-repeat: no-repeat; } .cover { background-size: cover; background-repeat: no-repeat; } .crisp { background-size: contain; background-repeat: no-repeat; image-rendering: crisp-edges; }";
    let mut ui = new("<div></div><div class='contain'></div><div class='cover'></div><div class='crisp'></div>", css);
    show(&mut ui);
    let found = kind(&ui, PICTURE);
    assert_eq!((found[0].size, found[0].back[1]), ([100.0, 100.0], 40 | 30 << 16));
    assert_eq!((found[1].low, found[1].size), ([0.0, 113.0], [100.0, 75.0]));
    assert_eq!((found[2].size, found[2].clip), ([133.0, 100.0], [200 << 16, 100 | 300 << 16]));
    assert_eq!(found[3].size, [80.0, 60.0]);
}

#[test]
fn missing_pictures_and_fonts_say_where() {
    let mut ui = bare();
    let css = "div { background: url('no.png'); }\n@font-face {\n font-family: a;\n src: url(gone.png);\n}\n@font-face { font-family: b; }\np { font-family: a; }\nb { font-family: nobody; }";
    let lines: Vec<_> = ui.load("<div></div>\n<img src='x.png'/>", css).unwrap().iter().map(|p| p.line).collect();
    assert_eq!(lines, [6, 8, 1, 2]);
    show(&mut ui);
    assert_eq!((ui.missing.len(), ui.missing[0].line), (1, 2));
}

#[test]
fn a_mod_can_bring_a_font() {
    let css = "@font-face { font-family: 'dots'; src: url(few.png); sprite-cell: 8px 10px; letters: \"AB;{}'\\\"C\"; letter-width: even; } div { font-family: dots; font-size: 20px; position: absolute; } b { font-family: plain; }";
    let mut ui = new("<div id='a'>a;b?</div>", css);
    show(&mut ui);
    let found = kind(&ui, PICTURE);
    assert_eq!(found.iter().map(|q| q.low[0]).collect::<Vec<_>>(), [0.0, 16.0, 32.0]);
    assert_eq!((found[0].size, found[1].data[0] - found[0].data[0]), ([16.0, 20.0], 16.0));
    assert_eq!(ui.place("a").unwrap()[2], 54.0 + 10.0);
    ui.update([1000.0, 500.0], 1.4, None, false);
    assert_eq!(kind(&ui, PICTURE)[0].size, [24.0, 30.0]);
}

#[test]
fn junk_fonts_never_crash() {
    let mut seed = 5;
    let words = ["0px", "1px", "7px 9px", "99999px", "-3px", "nan", "'", "\"", "\\", "é", "url(few.png)", "url()", "even", "own", ";", "{", "}", "AAAA", "2px"];
    for _ in 0..3000 {
        let mut part = || words[random(&mut seed, words.len())];
        let css = format!("@font-face {{ font-family: f; src: url(few.png); sprite-cell: {}; letters: \"{}{}\"; letter-width: {}; }} div {{ font-family: f; font-size: 9px; }}", part(), part(), part(), part());
        let mut ui = bare();
        if ui.load("<div>Hello é \u{a0} there</div>", &css).is_ok() {
            show(&mut ui);
        }
    }
}

const LIST: &str = "#list { position: absolute; width: 100px; height: 90px; overflow-y: auto; scrollbar-width: 10px; } .row { height: 30px; background: #123; }";

fn list(count: usize) -> Ui {
    let mut ui = new("<div id='list'><div repeat='rows' class='row' action='pick {n}'></div></div>", LIST);
    ui.values.rows("rows", count);
    for i in 0..count {
        ui.values.put("rows", i, "n", format_args!("{i}"));
    }
    show(&mut ui);
    ui
}

#[test]
fn a_long_list_scrolls_and_clips() {
    let mut ui = list(10);
    let rows: Vec<_> = ui.quads.iter().filter(|q| q.size[1] == 30.0).collect();
    assert_eq!((rows.len(), rows[0].size[0]), (3, 90.0));
    assert!(rows.iter().all(|q| q.clip == [0, 90 | 90 << 16]));
    assert_eq!(ui.hit([5.0, 65.0]), Hit::Action("pick 2"));
    assert_eq!(ui.hit([5.0, 95.0]), Hit::Nothing);
    assert!(ui.wheel([5.0, 5.0], [0.0, -1.0]));
    show(&mut ui);
    assert_eq!(ui.hit([5.0, 5.0]), Hit::Action("pick 1"));
    for _ in 0..20 {
        assert!(ui.wheel([5.0, 5.0], [0.0, -1.0]));
        show(&mut ui);
    }
    assert_eq!(ui.hit([5.0, 85.0]), Hit::Action("pick 9"));
    assert!(!ui.wheel([500.0, 5.0], [0.0, -1.0]));
    ui.values.rows("rows", 2);
    show(&mut ui);
    assert_eq!(ui.hit([95.0, 5.0]), Hit::Action("pick 0"));
    assert!(!ui.wheel([5.0, 5.0], [0.0, -1.0]));
}

#[test]
fn the_bar_can_be_dragged() {
    let mut ui = list(10);
    assert!(ui.press([95.0, 5.0], 1, false));
    assert!(ui.drag([95.0, 500.0]));
    show(&mut ui);
    assert_eq!(ui.hit([5.0, 85.0]), Hit::Action("pick 9"));
    ui.drag([95.0, -50.0]);
    show(&mut ui);
    assert_eq!(ui.hit([5.0, 5.0]), Hit::Action("pick 0"));
    ui.release();
    assert!(!ui.drag([95.0, 500.0]));
    assert!(!ui.press([5.0, 5.0], 1, false));
}

#[test]
fn lists_inside_lists_clip_to_both() {
    let css = "#a { position: absolute; width: 100px; height: 60px; overflow: auto; scrollbar-width: 0; } #b { height: 80px; overflow: hidden; } #c { height: 200px; background: #fff; } #d { height: 50px; }";
    let mut ui = new("<div id='a'><div id='b'><div id='c' action='deep'></div></div><div id='d'></div></div>", css);
    show(&mut ui);
    assert_eq!(ui.quads[0].clip, [0, 100 | 60 << 16]);
    ui.wheel([5.0, 5.0], [0.0, -1.0]);
    show(&mut ui);
    assert_eq!(ui.quads[0].clip, [0, 100 | 32 << 16]);
    assert_eq!(ui.hit([5.0, 30.0]), Hit::Action("deep"));
    assert_ne!(ui.hit([5.0, 40.0]), Hit::Action("deep"));
}

#[test]
fn a_growing_list_stays_inside_its_window() {
    let css = "#w { position: absolute; display: flex; flex-direction: column; width: 200px; height: 200px; } #list { flex-grow: 1; overflow-y: auto; } .row { height: 30px; } #end { height: 40px; }";
    let mut ui = new("<div id='w'><div id='list'><div repeat='rows' class='row'></div></div><div id='end'></div></div>", css);
    ui.values.rows("rows", 50);
    show(&mut ui);
    assert_eq!(ui.place("list").unwrap()[3], 160.0);
    assert_eq!(ui.place("end").unwrap()[1], 160.0);
    ui.values.rows("rows", 1);
    show(&mut ui);
    assert_eq!(ui.place("list").unwrap()[3], 160.0);
}

fn typed(ui: &mut Ui, text: &str) {
    text.chars().for_each(|c| {
        ui.stroke(Stroke::Type(c), false, false);
    });
}

fn press(ui: &mut Ui, stroke: Stroke) {
    ui.stroke(stroke, false, false);
    show(ui);
}

const FIELDS: &str = "<input id='a' action='rename {which}' value='{name}' maxlength='8'/><input id='b' type='number' min='-5' max='20' step='0.5' action='size' value='{size}'/><input id='c' name='note' placeholder='Say'/><b>{field.note}</b>";

fn fields() -> Ui {
    let mut ui = new(FIELDS, "input { position: absolute; width: 100px; height: 20px; } #b { top: 30px; } #c { top: 60px; } input:focus { background: #111; }");
    ui.values.set("which", format_args!("tank"));
    ui.values.set("name", format_args!("Bob"));
    ui.values.set("size", format_args!("3"));
    show(&mut ui);
    assert!(ui.missing.is_empty(), "{:?}", ui.missing);
    ui
}

#[test]
fn text_fields_type_and_answer() {
    let mut ui = fields();
    assert!(!ui.typing());
    assert!(ui.press([90.0, 10.0], 1, false));
    show(&mut ui);
    assert_eq!(ui.quads[0].back[0] & 255, 0x11);
    typed(&mut ui, "by and more");
    press(&mut ui, Stroke::Home);
    press(&mut ui, Stroke::Delete);
    assert_eq!(ui.said(), None);
    press(&mut ui, Stroke::Enter);
    assert_eq!(ui.said(), Some(("rename tank".into(), "obby an".into())));
    assert!(!ui.typing());
    ui.press([90.0, 10.0], 1, false);
    typed(&mut ui, "x");
    press(&mut ui, Stroke::Escape);
    assert_eq!((ui.said(), ui.typing()), (None, false));
}

#[test]
fn sliders_follow_the_mouse() {
    let mut ui = new("<input type='range' min='10' max='110' step='10' value='{size}' action='size {which}' enabled='yours'/><input id='b' type='range' name='own'/><b>{field.own}</b>", "input { position: absolute; width: 114px; height: 20px; } #b { top: 30px; }");
    ui.values.set("which", format_args!("tank"));
    ui.values.set("size", format_args!("10"));
    ui.values.flag("yours", true);
    show(&mut ui);
    assert!(ui.missing.is_empty() && !matches!(ui.hit([50.0, 10.0]), Hit::Action(_)), "{:?}", ui.missing);
    assert!(ui.press([57.0, 10.0], 1, false));
    assert_eq!(ui.said(), Some(("size tank".into(), "60".into())));
    ui.values.set("size", format_args!("60"));
    show(&mut ui);
    assert!(ui.drag([58.0, 90.0]) && ui.said().is_none());
    for (x, size) in [(500.0, "110"), (-9.0, "10")] {
        ui.drag([x, 10.0]);
        assert_eq!(ui.said(), Some(("size tank".into(), size.into())));
    }
    ui.release();
    assert!(!ui.drag([57.0, 10.0]) && !ui.typing());
    ui.press([57.0, 40.0], 1, false);
    show(&mut ui);
    assert!(ui.said().is_none());
    assert_eq!(ui.values.field("own"), "50");
    ui.values.flag("yours", false);
    show(&mut ui);
    assert!(ui.press([57.0, 10.0], 1, false) && ui.said().is_none());
}

#[test]
fn number_fields_stay_in_range() {
    let mut ui = fields();
    ui.press([90.0, 40.0], 2, false);
    typed(&mut ui, "9a9");
    press(&mut ui, Stroke::Tab);
    assert_eq!(ui.said(), Some(("size".into(), "20.0".into())));
    assert!(ui.typing());
    press(&mut ui, Stroke::Escape);
    ui.press([90.0, 40.0], 2, false);
    typed(&mut ui, "--");
    press(&mut ui, Stroke::Enter);
    assert_eq!(ui.said(), None);
    ui.press([90.0, 40.0], 2, false);
    press(&mut ui, Stroke::Up);
    ui.press([500.0, 400.0], 1, false);
    assert_eq!(ui.said(), Some(("size".into(), "3.5".into())));
}

#[test]
fn tab_goes_round_and_names_are_kept() {
    let mut ui = fields();
    ui.press([90.0, 40.0], 1, false);
    press(&mut ui, Stroke::Tab);
    typed(&mut ui, "Hi you");
    ui.stroke(Stroke::Left, true, true);
    assert_eq!(ui.stroke(Stroke::Copy, false, true), Some("you".into()));
    assert_eq!(ui.stroke(Stroke::Cut, false, true), Some("you".into()));
    press(&mut ui, Stroke::Tab);
    assert!(ui.typing());
    assert_eq!(kind(&ui, 1).iter().filter(|q| q.low[1] > 50.0).count(), 2);
    typed(&mut ui, "Al");
    press(&mut ui, Stroke::Enter);
    assert_eq!(ui.said(), Some(("rename tank".into(), "Al".into())));
}

#[test]
fn a_long_text_keeps_the_caret_in_sight() {
    let mut ui = new("<input name='x'/>", "input { width: 60px; height: 20px; padding: 0 5px; }");
    show(&mut ui);
    ui.press([20.0, 10.0], 1, false);
    typed(&mut ui, "a very long line of text that does not fit");
    show(&mut ui);
    let caret = ui.caret(0.0).unwrap();
    assert!((40.0..60.0).contains(&caret.low[0]), "{caret:?}");
    assert!(ui.caret(0.6).is_none());
    press(&mut ui, Stroke::Home);
    assert_eq!(ui.caret(9.0).unwrap().low[0], 5.0);
}

#[test]
fn shapes_draw_in_their_area() {
    let css = "canvas { width: 200px; height: 100px; stroke: #fff; stroke-width: 2px; } .solid { fill: #f00; }";
    let mut ui = new("<canvas name='plan'><line x1='0' y1='0' x2='{end}%' y2='100%'/><circle cx='50' cy='50' r='10'/><polygon class='solid' points='0,0 40,0 40,40 20,10 0,40'/><arrow x1='0' y1='0' x2='50' y2='0'/><image src='full.png' x='5' y='5'/><text x='1' y='1'>Hi</text></canvas>", css);
    ui.values.set("end", format_args!("50"));
    show(&mut ui);
    let lines = kind(&ui, LINE);
    assert_eq!(lines[0].data, [1.0, 1.0, 101.0, 101.0]);
    assert_eq!(lines.len(), 1 + 5 + 1);
    assert_eq!(kind(&ui, TRIANGLE).len(), 3 + 1);
    assert_eq!((kind(&ui, PICTURE).len(), kind(&ui, 1).len()), (1, 2));
    let area = ui.canvas("plan").unwrap();
    assert_eq!((area.low, area.size), ([0.0; 2], [200.0, 100.0]));
    assert!(ui.canvas("other").is_none());
    assert!(ui.missing.is_empty(), "{:?}", ui.missing);
}

#[test]
fn shapes_lie_on_the_table() {
    let mut ui = new("<canvas over='table'><line x1='-10' y1='5' x2='900' y2='5' lift='2'/><circle cx='0' cy='0' r='5'/><text x='0' y='0'>A</text></canvas>", "canvas { stroke: #fff; }");
    show(&mut ui);
    assert_eq!(ui.quads.len(), 0);
    let mut out = Vec::new();
    ui.over_table(|[x, y, z]| (x < 300.0).then_some([x + 100.0, z + 100.0 - y]), &mut out);
    assert_eq!(out.len(), 1 + 48 + 1);
    assert_eq!(out[0].low[1], 102.5);
    assert!((399.0..401.0).contains(&(out[0].low[0] + out[0].size[0])));
}

#[test]
fn canvases_say_where_they_were_pressed() {
    let mut ui = new("<canvas name='plan'></canvas>", "canvas { position: absolute; width: 200px; height: 100px; background: #000; }");
    show(&mut ui);
    assert_eq!(ui.hit([50.0, 50.0]), Hit::Area("plan", [0.25, 0.5]));
}

#[test]
fn odd_layouts_never_crash_or_hang() {
    let layout = format!("{FIELDS}<div class='s'><div class='s'><div repeat='rows' class='s'><img src='{{n}}.png' frame='{{n}}'/><canvas name='c'><polygon points='1 2 3,4 5% 6 7'/><circle cx='4' cy='nan' r='-9'/><rect x='1' y='2' width='9e9' height='3'/></canvas><canvas over='table'><rect x='1' y='1' width='5' height='5'/></canvas></div></div></div>");
    let style = "@font-face { font-family: f; src: url(few.png); sprite-cell: 5px 6px; } .s { overflow: auto; max-height: 90px; padding: 3px; border: 1px solid #fff; background: url(full.png); } input { width: 90px; font-family: f; } canvas { width: 50px; height: 40px; stroke: red; fill: blue; stroke-dasharray: 3px 1px; } img { object-fit: cover; sprite-cell: 9px; }";
    let junk = ["<", ">", "{", "}", "\"", "'", "/", "é", ":", ";", "(", ")", "overflow: scroll;", "9999999999px", "-5px", "%", "<canvas>", "<input", "0", "0.00001px", "url(full.png)", "1e30", "100%", "auto"];
    let strokes = [Stroke::Type('é'), Stroke::Type('4'), Stroke::Left, Stroke::Right, Stroke::Up, Stroke::Down, Stroke::Home, Stroke::End, Stroke::Back, Stroke::Delete, Stroke::Tab, Stroke::Enter, Stroke::Escape, Stroke::All, Stroke::Copy, Stroke::Cut];
    let mut seed = 11;
    let mut ui = bare();
    ui.values.rows("rows", 4);
    for _ in 0..4000 {
        let mut files = [layout.clone(), style.to_string()];
        for file in &mut files {
            for _ in 0..random(&mut seed, 5) {
                let edge = |f: &String, mut i: usize| {
                    while !f.is_char_boundary(i) {
                        i -= 1;
                    }
                    i
                };
                let from = edge(file, random(&mut seed, file.len()));
                let to = edge(file, (from + random(&mut seed, 20)).min(file.len()));
                let new = if random(&mut seed, 3) == 0 { "" } else { junk[random(&mut seed, junk.len())] };
                file.replace_range(from..to.max(from), new);
            }
        }
        if ui.load(&files[0], &files[1]).is_err() {
            continue;
        }
        for _ in 0..8 {
            let at = [random(&mut seed, 400) as f32, random(&mut seed, 300) as f32];
            ui.update([400.0, 300.0], 1.3, Some(at), false);
            ui.press(at, 1 + random(&mut seed, 2) as u8, random(&mut seed, 2) == 0);
            ui.drag([at[1], at[0]]);
            ui.wheel(at, [1.0, -3.0]);
            for _ in 0..3 {
                ui.stroke(strokes[random(&mut seed, strokes.len())], random(&mut seed, 2) == 0, random(&mut seed, 2) == 0);
            }
            ui.hit(at);
            while ui.said().is_some() {}
        }
        let mut out = Vec::new();
        ui.over_table(|p| (p[0] > 2.0).then_some([p[0], p[2]]), &mut out);
        assert!(ui.quads.iter().chain(&out).all(|q| q.low.iter().chain(&q.size).chain(&q.data).all(|v| v.is_finite())));
    }
}

#[test]
fn deep_scrolling_boxes_stay_quick() {
    let deep = 36;
    let layout = "<div>".repeat(deep) + &"<p>word</p>".repeat(200) + &"</div>".repeat(deep);
    let mut ui = new(&layout, "div { overflow: auto; }");
    let start = std::time::Instant::now();
    show(&mut ui);
    assert!(start.elapsed().as_secs_f32() < 2.0, "{:?}", start.elapsed());
}

#[test]
fn typing_in_a_box_with_no_room_is_safe() {
    let mut ui = new("<input name='x'/>", "input { width: 20px; height: 20px; padding: 0 10px; background: #fff; }");
    show(&mut ui);
    ui.press([10.0, 10.0], 1, false);
    assert!(ui.typing());
    show(&mut ui);
    ui.stroke(Stroke::Type('a'), false, false);
    show(&mut ui);
}

#[test]
fn a_huge_scrolling_panel_is_safe() {
    let mut ui = new("<div><b>hello</b></div>", "div { width: 999999px; height: 20px; padding: 0 900px; overflow: scroll; } div { min-width: 100vw; } b { padding: 0 9000px; }");
    show(&mut ui);
    let mut ui = new("<div><b>hello</b></div>", "div { width: 90000%; min-width: 999999%; height: 20px; overflow: scroll; }");
    show(&mut ui);
}

#[test]
fn huge_mistaken_files_stay_quick() {
    let start = std::time::Instant::now();
    let fill = |part: &str| part.repeat((500 << 10) / part.len());
    let styles = [
        format!("a {{ {} }}", fill("b:c;\n")),
        format!("a {{ {} }}", fill("width:1px;\n")),
        fill("a{}\n"),
        fill("a,"),
        fill("@font-face{}\n"),
        format!("x {} {{ color: red; }}", "* ".repeat(20)),
        format!("{{ {}", fill("(")),
        fill("/*"),
        fill("'\n"),
    ];
    let layouts = [fill("<br a='1'/>\n"), fill("<b>x</b>\n"), fill("<!---->"), fill("{a}"), "<div>".repeat(38) + &"</div>".repeat(38)];
    for (n, style) in styles.iter().enumerate() {
        let mut ui = bare();
        let _ = ui.load(&layouts[4], style);
        show(&mut ui);
        println!("style {n} {:?}", start.elapsed());
    }
    for (n, layout) in layouts.iter().enumerate() {
        let mut ui = bare();
        let _ = ui.load(layout, "div { color: red; }");
        show(&mut ui);
        println!("layout {n} {:?}", start.elapsed());
    }
    assert!(start.elapsed().as_secs_f32() < 20.0, "{:?}", start.elapsed());
}
