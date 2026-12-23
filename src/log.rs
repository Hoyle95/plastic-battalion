use std::fs::{File, OpenOptions};
use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

pub const FILE: &str = "plastic-battalion-log.txt";
pub const BEFORE: &str = "plastic-battalion-log-before.txt";
const END: &str = "Closed normally";
const MOST: usize = 200_000;

struct Log {
    file: File,
    started: Instant,
    size: usize,
    last: String,
    private: Vec<String>,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);
static QUIET: AtomicBool = AtomicBool::new(false);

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

fn open(folder: &Path) -> std::io::Result<(File, bool)> {
    let (now, before) = (folder.join(FILE), folder.join(BEFORE));
    let broke = std::fs::read_to_string(&now).is_ok_and(|t| !t.trim_end().ends_with(END));
    if now.exists() {
        std::fs::rename(&now, &before)?;
    }
    Ok((create(&now)?, broke))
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
    let line = format!("[{:9.3}] {text}\n", log.started.elapsed().as_secs_f32());
    log.size += line.len();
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
    last(END);
}

pub fn hint() -> String {
    if LOG.try_lock().is_ok_and(|l| l.is_some()) { format!("\n\nPlease send us {FILE}. It is next to the game.") } else { String::new() }
}

pub fn start(folder: Option<PathBuf>, spare: impl Fn() -> Option<PathBuf>, quiet: bool, version: &str) -> bool {
    QUIET.store(quiet, Ordering::Relaxed);
    let beside = folder.clone().or_else(|| beside("")).and_then(|f| open(&f).ok());
    let Some((file, broke)) = beside.or_else(|| if folder.is_none() { open(&spare()?).ok() } else { None }) else { return false };
    *LOG.lock().unwrap() = Some(Log { file, started: Instant::now(), size: 0, last: String::new(), private: private() });
    note(&format!("Plastic Battalion {version}"));
    note("This file has no names, folders, chat or network addresses in it");
    note(&format!("{}, {} processor threads", system(), std::thread::available_parallelism().map_or(0, |n| n.get())));
    let options: Vec<String> = std::env::args().skip(1).filter(|a| a.starts_with("--") && a[2..].chars().all(|c| c.is_ascii_lowercase() || c == '-')).collect();
    if !options.is_empty() {
        note(&format!("Started with {}", options.join(" ")));
    }
    std::panic::set_hook(Box::new(|info| {
        let said = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let place = info.location().map(|l| format!("{} line {}", l.file().rsplit(['/', '\\']).next().unwrap_or_default(), l.line())).unwrap_or_default();
        eprintln!("{said} ({place})");
        last(&format!("CRASHED in {place}: {said}"));
        if !QUIET.load(Ordering::Relaxed) {
            crate::window::alert(&format!("Sorry, the game has crashed.{}", hint()));
        }
    }));
    #[cfg(windows)]
    crash::watch();
    broke
}

#[cfg(windows)]
fn system() -> String {
    crash::system()
}

#[cfg(not(windows))]
fn system() -> String {
    let text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = text.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|n| n.trim_matches('"').to_string());
    name.unwrap_or_else(|| std::env::consts::OS.into())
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
    fn the_last_log_is_kept_and_a_crash_is_noticed() {
        let folder = std::env::temp_dir().join(format!("pb-log-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let begin = |f| Log { file: f, started: Instant::now(), size: 0, last: String::new(), private: Vec::new() };
        let (file, broke) = open(&folder).unwrap();
        assert!(!broke);
        let mut log = begin(file);
        for _ in 0..3 {
            write(&mut log, "Making cull");
        }
        #[cfg(windows)]
        assert!(open(&folder).is_err());
        drop(log);
        let (file, broke) = open(&folder).unwrap();
        assert!(broke);
        assert_eq!(std::fs::read_to_string(folder.join(BEFORE)).unwrap().lines().count(), 1);
        let mut log = begin(file);
        for n in 0..20_000 {
            write(&mut log, &format!("line number {n}"));
        }
        assert!(log.size < MOST + 100);
        log.size = 0;
        write(&mut log, END);
        drop(log);
        assert!(!open(&folder).unwrap().1);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
