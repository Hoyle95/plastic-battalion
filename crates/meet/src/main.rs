use meet::{LONGEST_VERSION, PORT};
use meet::seal::{Key, hex};
use meet::tally::Tally;
use meet::server::{BEAT, Limits, Server, numbered};
use std::io::{ErrorKind, Write};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SWEEP: Duration = Duration::from_secs(5);
const WRITE: Duration = Duration::from_secs(1);
const FRESH: Duration = Duration::from_secs(60);
const REPORT: Duration = Duration::from_secs(600);

fn today() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400)
}

fn save(path: &Path, text: &str) -> bool {
    let fresh = path.with_extension("new");
    std::fs::write(&fresh, text).and_then(|()| std::fs::rename(&fresh, path)).is_ok()
}

fn clock() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

fn hold(path: &Path, text: &str) -> std::io::Result<()> {
    let fresh = path.with_extension("new");
    let mut how = std::fs::OpenOptions::new();
    how.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    how.open(&fresh)?.write_all(format!("{}\n{text}", clock().as_millis()).as_bytes())?;
    std::fs::rename(&fresh, path)
}

fn held(path: &Path) -> Option<(Duration, String)> {
    let text = std::fs::read_to_string(path).ok()?;
    let (when, rest) = text.split_once('\n')?;
    let away = clock().saturating_sub(Duration::from_millis(when.parse().ok()?));
    (away < FRESH).then(|| (away, rest.to_string()))
}

fn newest(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?.trim().to_string();
    (text.len() <= LONGEST_VERSION && numbered(&text)).then_some(text)
}

fn unlock(path: &Path) -> std::io::Result<Key> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let key = Key::fresh();
            let mut how = std::fs::OpenOptions::new();
            how.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
            how.open(path)?.write_all(key.write().as_bytes())?;
            Ok(key)
        }
        text => Key::read(&text?).ok_or_else(|| std::io::Error::new(ErrorKind::InvalidData, "the key file is damaged")),
    }
}

fn recall(path: &Path) -> std::io::Result<Tally> {
    let data = match std::fs::read(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Tally::default()),
        data => data?,
    };
    Ok(Tally::read(&String::from_utf8_lossy(&data)).unwrap_or_else(|| {
        eprintln!("The count of finished battles could not be read. Kept as .bad, starting again");
        let _ = std::fs::rename(path, path.with_extension("bad"));
        Tally::default()
    }))
}

fn main() -> std::io::Result<()> {
    let (mut port, mut limits, mut board, mut games, mut latest, mut lock, mut state) = (PORT, Limits::default(), None::<PathBuf>, None::<PathBuf>, None::<PathBuf>, None::<PathBuf>, None::<PathBuf>);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => port = args.next().and_then(|v| v.parse().ok()).unwrap_or(PORT),
            "--no-relay" => limits.relay = false,
            "--only-relay" => limits.direct = false,
            "--state" => state = args.next().map(PathBuf::from),
            "--board" => board = args.next().map(PathBuf::from),
            "--key" => lock = args.next().map(PathBuf::from),
            "--newest" => latest = args.next().map(PathBuf::from),
            "--games" => games = args.next().map(PathBuf::from),
            _ => {
                println!("Usage: meeting-server [--port {PORT}] [--no-relay] [--only-relay] [--state FILE] [--key FILE] [--board FILE] [--games FILE] [--newest FILE]");
                return Ok(());
            }
        }
    }
    let key = lock.as_deref().map_or_else(|| Ok(Key::fresh()), unlock)?;
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
    socket.set_read_timeout(Some(Duration::from_secs(1)))?;
    println!("Listening on UDP port {}, relay {}", socket.local_addr()?.port(), if limits.relay { "on" } else { "off" });
    println!("Key: {}", hex(&key.public));
    let mut server = Server::new(limits, key, Instant::now());
    if let Some(path) = &latest {
        server.newest = newest(path).ok_or_else(|| std::io::Error::new(ErrorKind::InvalidData, "the file with the newest version can't be read"))?;
        println!("Only {} can play online", server.newest);
    }
    if let Some((away, text)) = state.as_deref().and_then(held) {
        server.recall(Instant::now(), away, &text);
        println!("Carrying on after {:.1} seconds away, {} lobbies open", away.as_secs_f32(), server.count().lobbies);
    }
    let mut holding = Instant::now();
    let (mut swept, mut told, mut last) = (Instant::now(), Instant::now(), server.count());
    let mut tally = Tally::default();
    if let Some(path) = &games {
        match recall(path) {
            Ok(kept) => tally = kept,
            Err(e) => {
                eprintln!("The count of finished battles could not be opened, so nothing is counted: {}", e.kind());
                games = None;
            }
        }
    }
    let (mut counted, mut unsaved) = (0, false);
    let mut tried = Instant::now();
    let (mut written, mut beaten, mut shown) = (Instant::now(), Instant::now(), String::new());
    let (mut data, mut out) = (vec![0; 1 << 16], Vec::new());
    let mut failing = false;
    loop {
        match socket.recv_from(&mut data) {
            Ok((size, SocketAddr::V4(from))) => {
                server.hear(Instant::now(), from, &data[..size], &mut out);
                for (to, message) in out.drain(..) {
                    let _ = socket.send_to(&message, to);
                }
            }
            Err(e) if !matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted | ErrorKind::ConnectionReset | ErrorKind::ConnectionRefused) => {
                eprintln!("{}", e.kind());
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => {}
        }
        let now = Instant::now();
        let finished = server.count().finished;
        if finished > counted {
            tally.add(today(), finished - counted);
            (counted, unsaved) = (finished, games.is_some());
        }
        if unsaved && now - tried > WRITE {
            tried = now;
            unsaved = !games.as_ref().is_some_and(|path| save(path, &tally.write()));
        }
        if let Some(path) = state.as_ref().filter(|_| now - holding > WRITE) {
            holding = now;
            let failed = hold(path, &server.keep(now)).err();
            if let Some(e) = failed.as_ref().filter(|_| !failing) {
                eprintln!("The state could not be saved, so a restart now would end relayed battles. Still trying: {}", e.kind());
            } else if failing && failed.is_none() {
                println!("The state is being saved again");
            }
            failing = failed.is_some();
        }
        if now - swept > SWEEP {
            swept = now;
            server.sweep(now);
            if let Some(new) = latest.as_deref().and_then(newest).filter(|n| *n != server.newest) {
                println!("Only {new} can play online now");
                server.newest = new;
            }
        }
        if let Some(path) = board.as_ref().filter(|_| shown.is_empty() || now - written > WRITE) {
            written = now;
            let new = server.board(tally.sums(today()));
            if (new != shown || now - beaten > BEAT) && save(path, &new) {
                (shown, beaten) = (new, now);
            }
        }
        if now - told > REPORT {
            told = now;
            let count = server.count();
            if count != last {
                let [introduced, relayed, refused] = [count.introduced - last.introduced, count.relayed - last.relayed, count.refused - last.refused];
                println!("{} lobbies open. Last 10 minutes: {introduced} introductions, {} KB relayed, {refused} refused", count.lobbies, relayed / 1000);
                last = count;
            }
        }
    }
}
