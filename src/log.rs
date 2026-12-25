use std::fs::{File, OpenOptions};
use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub const FOLDER: &str = "logs";
const NAME: &str = "plastic-battalion-log ";
const OLD: [&str; 2] = ["plastic-battalion-log.txt", "plastic-battalion-log-before.txt"];
const KEPT: usize = 30;
const END: &str = "Closed normally";
const MOST: usize = 1_000_000;
const STUCK: u64 = 5000;

struct Log {
    file: File,
    started: Instant,
    size: usize,
    last: String,
    private: Vec<String>,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);
static QUIET: AtomicBool = AtomicBool::new(false);
static OWN: Mutex<String> = Mutex::new(String::new());
static DOING: Mutex<&str> = Mutex::new("starting");
static BEAT: AtomicU64 = AtomicU64::new(0);

pub fn beside(name: &str) -> Option<PathBuf> {
    std::env::current_exe().ok().map(|p| p.with_file_name(name))
}

fn create(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 1);
    options.open(path)
}

fn ours(name: &str) -> bool {
    let date = name.strip_prefix(NAME).and_then(|n| n.strip_suffix(".txt")).unwrap_or_default();
    date.len() >= 19 && date.chars().all(|c| c.is_ascii_digit() || c == '-' || c == ' ')
}

fn running(path: &Path) -> bool {
    match OpenOptions::new().write(true).open(path) {
        Ok(file) => cfg!(unix) && file.try_lock().is_err(),
        Err(_) => true,
    }
}

struct Opened {
    file: File,
    name: String,
    broke: Option<String>,
}

fn open(place: &Path, date: &str) -> std::io::Result<Opened> {
    let folder = place.join(FOLDER);
    std::fs::create_dir_all(&folder)?;
    let mut names: Vec<String> = std::fs::read_dir(&folder)?.filter_map(|f| f.ok()?.file_name().into_string().ok()).filter(|n| ours(n)).collect();
    names.sort_by(|a, b| a.trim_end_matches(".txt").cmp(b.trim_end_matches(".txt")));
    let name = (1..100).map(|n| if n == 1 { format!("{NAME}{date}.txt") } else { format!("{NAME}{date} {n:02}.txt") }).find(|n| !names.contains(n)).ok_or(std::io::ErrorKind::AlreadyExists)?;
    let file = create(&folder.join(&name))?;
    #[cfg(unix)]
    let _ = file.try_lock();
    let last = names.last().filter(|n| !running(&folder.join(n)));
    let broke = last.filter(|n| std::fs::read(folder.join(n)).is_ok_and(|t| !String::from_utf8_lossy(&t).trim_end().ends_with(END))).cloned();
    for old in names.iter().rev().skip(KEPT - 1) {
        let _ = std::fs::remove_file(folder.join(old));
    }
    for old in OLD {
        let _ = std::fs::remove_file(place.join(old));
    }
    Ok(Opened { file, name, broke })
}

fn private() -> Vec<String> {
    let mut names: Vec<String> = ["USERNAME", "USER", "LOGNAME", "COMPUTERNAME", "HOSTNAME", "USERDOMAIN"].iter().filter_map(|n| std::env::var(n).ok()).collect();
    let homes = ["USERPROFILE", "HOME"].iter().filter_map(std::env::var_os).map(PathBuf::from);
    names.extend(homes.filter_map(|h| Some(h.file_name()?.to_string_lossy().into_owned())));
    #[cfg(unix)]
    names.extend(std::fs::read_to_string("/etc/hostname"));
    split(&names)
}

fn split(names: &[String]) -> Vec<String> {
    let mut words: Vec<String> = names.iter().flat_map(|n| n.split(|c: char| !c.is_alphanumeric())).filter(|w| w.chars().count() > 1).map(str::to_lowercase).collect();
    words.sort();
    words.dedup();
    words
}

fn hide(text: &str, private: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    for c in text.chars().map(Some).chain([None]) {
        if let Some(c) = c.filter(|c| c.is_alphanumeric()) {
            word.push(c);
            continue;
        }
        if private.contains(&word.to_lowercase()) {
            out.push_str("(hidden)");
        } else {
            out.push_str(&word);
        }
        word.clear();
        out.extend(c);
    }
    out
}

pub fn unquote(text: &str) -> String {
    let mark = ['`', '"', '\''];
    match (text.find(mark), text.rfind(mark)) {
        (Some(from), Some(to)) => format!("{}(text){}", &text[..from], &text[to + 1..]),
        _ => text.into(),
    }
}

fn clean(text: &str, private: &[String]) -> String {
    let flat: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let words = flat.split_whitespace().map(|word| {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric() && c != ':');
        let bare = bare.strip_suffix(':').unwrap_or(bare);
        if bare.parse::<IpAddr>().is_ok() || bare.parse::<SocketAddr>().is_ok() || word.trim_matches(|c| c != '[' && c != ']' && !char::is_alphanumeric(c)).parse::<SocketAddr>().is_ok() {
            "(address)"
        } else if word.contains('@') && word.contains('.') {
            "(hidden)"
        } else if word.contains('\\') || word.contains(":/") || word.trim_start_matches(['"', '\'', '(', '`']).starts_with(['/', '~']) {
            "(file)"
        } else {
            word
        }
    });
    hide(&words.collect::<Vec<_>>().join(" "), private)
}

fn write(log: &mut Log, text: &str) {
    let text = clean(text, &log.private);
    if text == log.last || log.size > MOST {
        return;
    }
    let mut line = format!("[{:9.3}] {text}\n", log.started.elapsed().as_secs_f32());
    log.size += line.len();
    if log.size > MOST {
        line += "The log is full\n";
    }
    let _ = log.file.write_all(line.as_bytes());
    log.last = text;
}

pub fn note(text: &str) {
    if let Ok(mut log) = LOG.lock()
        && let Some(log) = log.as_mut()
    {
        write(log, text);
    }
}

fn last(text: &str) {
    if let Ok(mut log) = LOG.try_lock()
        && let Some(log) = log.as_mut()
    {
        log.size = 0;
        write(log, text);
    }
}

pub fn end() {
    BEAT.store(u64::MAX, Ordering::Relaxed);
    last(END);
}

pub fn doing(what: &'static str) {
    if let Ok(mut doing) = DOING.lock() {
        *doing = what;
    }
}

fn clock() -> u64 {
    static FIRST: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    FIRST.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub fn beat() {
    BEAT.store(clock(), Ordering::Relaxed);
}

fn guard() {
    let mut since = None;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let beat = BEAT.load(Ordering::Relaxed);
        match since {
            None if clock().saturating_sub(beat) > STUCK => {
                let what = DOING.lock().map_or("something", |d| *d);
                note(&format!("NOT MOVING for {} seconds, while {what}", STUCK / 1000));
                since = Some(beat);
            }
            Some(from) if beat == u64::MAX => {
                let _ = from;
                since = None;
            }
            Some(from) if beat != from => {
                note(&format!("Moving again after {:.1} seconds", (beat - from) as f32 / 1000.0));
                since = None;
            }
            _ => {}
        }
    }
}

pub fn hush(quiet: bool) {
    QUIET.store(quiet, Ordering::Relaxed);
}

pub fn alert(message: &str) {
    BEAT.store(u64::MAX, Ordering::Relaxed);
    if !QUIET.load(Ordering::Relaxed) {
        crate::window::alert(&format!("{message}{}", hint()));
    }
}

fn hint() -> String {
    match OWN.try_lock() {
        Ok(name) if !name.is_empty() => format!("\n\nPlease send us this file, from {FOLDER} in the game's folder:\n{name}"),
        _ => String::new(),
    }
}

pub fn start(folder: Option<PathBuf>, spare: impl Fn() -> Option<PathBuf>, version: &str) -> Option<String> {
    let (date, zone) = crate::window::date();
    let beside = folder.clone().or_else(|| beside("")).and_then(|f| open(&f, &date).ok());
    let Opened { file, name, broke } = beside.or_else(|| if folder.is_none() { open(&spare()?, &date).ok() } else { None })?;
    *OWN.lock().unwrap() = name;
    *LOG.lock().unwrap() = Some(Log { file, started: Instant::now(), size: 0, last: String::new(), private: private() });
    note(&format!("Plastic Battalion {version}, started {date}, clock {zone}"));
    note("This file has no names, folders, chat or network addresses in it");
    if cfg!(feature = "official") {
        note("Official build, one copy at a time");
    }
    note(&system());
    note(&format!("Processor {}, {} threads, {}", processor(), std::thread::available_parallelism().map_or(0, |n| n.get()), crate::window::machine()));
    if broke.is_some() {
        note("The game didn't close properly the time before");
    }
    let options: Vec<String> = std::env::args_os().skip(1).filter_map(|a| a.into_string().ok()).filter(|a| a.starts_with("--") && a[2..].chars().all(|c| c.is_ascii_lowercase() || c == '-')).collect();
    if !options.is_empty() {
        note(&format!("Started with {}", options.join(" ")));
    }
    std::panic::set_hook(Box::new(|info| {
        let said = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let place = info.location().map(|l| format!("{} line {}", l.file().rsplit(['/', '\\']).next().unwrap_or_default(), l.line())).unwrap_or_default();
        eprintln!("{said} ({place})");
        let thread = std::thread::current().name().unwrap_or("another").to_string();
        let what = DOING.try_lock().map_or("something", |d| *d);
        last(&format!("CRASHED in {place}, {thread} thread, while {what}: {}", unquote(&said)));
        alert("Sorry, the game has crashed.");
    }));
    #[cfg(windows)]
    crash::watch();
    #[cfg(target_os = "linux")]
    if let Some(log) = LOG.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        crash::watch(&log.file);
    }
    beat();
    side("watchdog", guard);
    broke
}

#[cfg(target_arch = "x86_64")]
fn processor() -> String {
    use std::arch::x86_64::__cpuid;
    if __cpuid(0x8000_0000).eax < 0x8000_0004 {
        return "unknown".into();
    }
    let bytes: Vec<u8> = (0x8000_0002..=0x8000_0004u32).map(|n| __cpuid(n)).flat_map(|r| [r.eax, r.ebx, r.ecx, r.edx]).flat_map(u32::to_le_bytes).take_while(|b| *b != 0).collect();
    String::from_utf8_lossy(&bytes).trim().to_string()
}

#[cfg(not(target_arch = "x86_64"))]
fn processor() -> String {
    std::env::consts::ARCH.into()
}

#[cfg(windows)]
fn system() -> String {
    crash::system()
}

#[cfg(not(windows))]
fn system() -> String {
    let text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = text.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|n| n.trim_matches('"').to_string());
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let desk = ["XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"].map(|n| std::env::var(n).unwrap_or_else(|_| "unknown".into()));
    format!("{}, kernel {}, desktop {}, {}", name.unwrap_or_else(|| std::env::consts::OS.into()), kernel.trim(), desk[0], desk[1])
}

#[cfg(target_os = "linux")]
mod crash {
    use std::ffi::c_void;
    use std::fs::File;
    use std::os::fd::AsRawFd;
    use std::sync::atomic::{AtomicI32, Ordering};

    static PLACE: AtomicI32 = AtomicI32::new(-1);
    const FAULTS: [(i32, &[u8]); 4] = [
        (4, b"CRASHED with a bad instruction, outside the game's own code\n"),
        (7, b"CRASHED with a bus fault, outside the game's own code\n"),
        (8, b"CRASHED with a bad sum, outside the game's own code\n"),
        (11, b"CRASHED with a memory fault, outside the game's own code\n"),
    ];

    unsafe extern "C" {
        fn signal(number: i32, handler: usize) -> usize;
        fn raise(number: i32) -> i32;
        fn write(file: i32, data: *const c_void, size: usize) -> isize;
    }

    pub fn watch(file: &File) {
        PLACE.store(file.as_raw_fd(), Ordering::Relaxed);
        let handler: extern "C" fn(i32) = caught;
        FAULTS.iter().for_each(|f| unsafe {
            signal(f.0, handler as usize);
        });
    }

    extern "C" fn caught(number: i32) {
        unsafe {
            if let Some((_, says)) = FAULTS.iter().find(|f| f.0 == number) {
                write(PLACE.load(Ordering::Relaxed), says.as_ptr().cast(), says.len());
            }
            signal(number, 0);
            raise(number);
        }
    }
}

#[cfg(windows)]
mod crash {
    use super::{QUIET, hint, last};
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;

    #[repr(C)]
    struct Record {
        code: u32,
        flags: u32,
        next: *const Record,
        address: *const c_void,
    }

    #[repr(C)]
    struct Caught {
        record: *const Record,
        context: *const c_void,
    }

    #[repr(C)]
    struct Version {
        size: u32,
        numbers: [u32; 4],
        name: [u16; 128],
    }

    type Filter = unsafe extern "system" fn(*const Caught) -> i32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(filter: Option<Filter>) -> *const c_void;
        fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *const c_void) -> i32;
        fn GetModuleFileNameW(module: *const c_void, name: *mut u16, size: u32) -> u32;
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(version: *mut Version) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(window: *const c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }

    pub fn system() -> String {
        let mut v = Version { size: size_of::<Version>() as u32, numbers: [0; 4], name: [0; 128] };
        unsafe { RtlGetVersion(&mut v) };
        format!("Windows {}.{}.{}", v.numbers[0], v.numbers[1], v.numbers[2])
    }

    pub fn watch() {
        unsafe { SetUnhandledExceptionFilter(Some(caught)) };
    }

    unsafe extern "system" fn caught(what: *const Caught) -> i32 {
        unsafe {
            let record = &*(*what).record;
            let mut module = std::ptr::null();
            let mut name = [0u16; 512];
            let known = GetModuleHandleExW(6, record.address, &mut module) != 0;
            let length = if known { GetModuleFileNameW(module, name.as_mut_ptr(), 512) } else { 0 };
            let path = String::from_utf16_lossy(&name[..length as usize]);
            let file = path.rsplit('\\').next().filter(|f| !f.is_empty()).unwrap_or("an unknown place");
            last(&format!("CRASHED with code {:08x} in {file} at {:x}", record.code, record.address as usize - module as usize));
            if !QUIET.load(Ordering::Relaxed) {
                let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
                MessageBoxW(std::ptr::null(), wide(&format!("Sorry, the game has crashed.{}", hint())).as_ptr(), wide("Plastic Battalion").as_ptr(), 0x10010);
            }
            0
        }
    }
}

pub fn side<T: Send + 'static>(name: &str, work: impl FnOnce() -> T + Send + 'static) -> std::thread::JoinHandle<T> {
    std::thread::Builder::new().name(name.into()).spawn(work).expect("a thread can start")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_private_is_written() {
        let names = split(&["Jo Bloggs".into(), "DESKTOP-JOPC7".into()]);
        let said = |t: &str| clean(t, &names);
        assert_eq!(said(r"cannot open C:\Users\Jo Bloggs\Games\save.txt today"), "cannot open (file) (file) today");
        assert_eq!(said("cannot open \"/home/jo/x.txt\" or ~/x or C:/Users/jo"), "cannot open (file) or (file) or (file)");
        assert_eq!(said("hello JO, from bloggs on desktop-jopc7."), "hello (hidden), from (hidden) on (hidden)-(hidden).");
        assert_eq!(said("lost 192.168.1.20 and 10.0.0.4:24680, then [fe80::1]:24680 and fe80::2"), "lost (address) and (address) then (address) and (address)");
        assert_eq!(said("write to jo.b@example.com\nnow"), "write to (hidden) now");
        for fine in ["AMD Radeon R5/R7 Graphics", "Intel driver 101.9261", "Windows 10.0.26300", "CRASHED in main.rs line 20: index 3 of 2", "Making scene_vs"] {
            assert_eq!(said(fine), fine);
        }
    }

    #[test]
    fn a_crash_never_quotes_what_was_typed() {
        for (said, kept) in [
            ("byte index 3 is not a char boundary; it is inside 'é' (bytes 2..4) of `Rosé and co`", "byte index 3 is not a char boundary; it is inside (text)"),
            ("called `Result::unwrap()` on an `Err` value: \"secret words\"", "called (text)"),
            ("called `Option::unwrap()` on a `None` value", "called (text) value"),
            ("index out of bounds: the len is 3 but the index is 7", "index out of bounds: the len is 3 but the index is 7"),
        ] {
            assert_eq!(unquote(said), kept);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_fault_is_written_down() {
        let path = std::env::temp_dir().join("pb-fault-test.txt");
        if std::env::var_os("PB_FAULT").is_some() {
            let file = File::create(&path).unwrap();
            crash::watch(&file);
            unsafe { std::hint::black_box(64 as *mut u8).write_volatile(1) };
        }
        let own = std::env::current_exe().unwrap();
        let ended = std::process::Command::new(own).args(["a_fault_is_written_down"]).env("PB_FAULT", "1").status().unwrap();
        assert!(!ended.success());
        assert!(std::fs::read_to_string(&path).unwrap().contains("memory fault"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn logs_are_dated_and_thirty_are_kept() {
        let place = std::env::temp_dir().join(format!("pb-logs-{}", std::process::id()));
        std::fs::create_dir_all(place.join(FOLDER)).unwrap();
        std::fs::write(place.join(OLD[0]), "old").unwrap();
        std::fs::write(place.join(FOLDER).join("mine.txt"), "kept").unwrap();
        std::fs::write(place.join(FOLDER).join("plastic-battalion-log notes.txt"), "kept").unwrap();
        let mut names = Vec::new();
        for n in 0..40 {
            let mut opened = open(&place, &format!("2026-12-24 10-{:02}-00", n / 2)).unwrap();
            assert_eq!(opened.broke, None, "{n}");
            writeln!(opened.file, "{END}").unwrap();
            names.push(opened.name);
        }
        assert_eq!(names[..2], ["plastic-battalion-log 2026-12-24 10-00-00.txt", "plastic-battalion-log 2026-12-24 10-00-00 02.txt"]);
        let mut left: Vec<String> = std::fs::read_dir(place.join(FOLDER)).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        assert_eq!(left.len(), KEPT + 2);
        left.retain(|n| ours(n));
        assert!(names[10..].iter().all(|n| left.contains(n)));
        assert!(!place.join(OLD[0]).exists());
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn the_last_log_is_kept_and_a_crash_is_noticed() {
        let folder = std::env::temp_dir().join(format!("pb-log-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let begin = |f| Log { file: f, started: Instant::now(), size: 0, last: String::new(), private: Vec::new() };
        let first = open(&folder, "2026-12-24 10-00-00").unwrap();
        assert!(first.broke.is_none());
        let mut log = begin(first.file);
        for _ in 0..3 {
            write(&mut log, "Making cull");
        }
        let beside = open(&folder, "2026-12-24 10-00-01").unwrap();
        assert!(beside.broke.is_none(), "a game still running hasn't crashed");
        begin(beside.file).file.write_all(END.as_bytes()).unwrap();
        std::fs::remove_file(folder.join(FOLDER).join(beside.name)).unwrap();
        drop(log);
        let second = open(&folder, "2026-12-24 10-00-02").unwrap();
        assert_eq!(second.broke.as_ref(), Some(&first.name));
        assert_eq!(std::fs::read_to_string(folder.join(FOLDER).join(&first.name)).unwrap().lines().count(), 1);
        let mut log = begin(second.file);
        for n in 0..20_000 {
            write(&mut log, &format!("line number {n}"));
        }
        assert!(log.size < MOST + 100);
        log.size = 0;
        write(&mut log, END);
        drop(log);
        assert!(open(&folder, "2026-12-24 10-00-03").unwrap().broke.is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
