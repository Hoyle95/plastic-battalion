use meet::{LONGEST_VERSION, PORT};
use meet::seal::{Key, hex};
use meet::tally::Tally;
use meet::server::{Limits, Server, numbered};
use std::io::{ErrorKind, Write};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SWEEP: Duration = Duration::from_secs(5);
const WRITE: Duration = Duration::from_secs(1);
const REPORT: Duration = Duration::from_secs(600);

fn today() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400)
}

fn save(path: &Path, text: &str) -> bool {
    let fresh = path.with_extension("new");
    std::fs::write(&fresh, text).and_then(|()| std::fs::rename(&fresh, path)).is_ok()
}

fn newest(path: &Path) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default().trim().to_string();
    if text.len() <= LONGEST_VERSION && numbered(&text) { text } else { String::new() }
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
    let text = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Tally::default()),
        text => text?,
    };
    Ok(Tally::read(&text).unwrap_or_else(|| {
        eprintln!("The count of finished battles could not be read. Kept as .bad, starting again");
        let _ = std::fs::rename(path, path.with_extension("bad"));
        Tally::default()
    }))
}

fn main() -> std::io::Result<()> {
    let (mut port, mut limits, mut board, mut games, mut latest, mut lock) = (PORT, Limits::default(), None::<PathBuf>, None::<PathBuf>, None::<PathBuf>, None::<PathBuf>);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => port = args.next().and_then(|v| v.parse().ok()).unwrap_or(PORT),
            "--no-relay" => limits.relay = false,
            "--board" => board = args.next().map(PathBuf::from),
            "--key" => lock = args.next().map(PathBuf::from),
            "--newest" => latest = args.next().map(PathBuf::from),
            "--games" => games = args.next().map(PathBuf::from),
            _ => {
                println!("Usage: meeting-server [--port {PORT}] [--no-relay] [--key FILE] [--board FILE] [--games FILE] [--newest FILE]");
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
    server.newest = latest.as_deref().map(newest).unwrap_or_default();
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
    let (mut written, mut shown) = (Instant::now(), String::new());
    let (mut data, mut out) = ([0; 2048], Vec::new());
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
        if now - swept > SWEEP {
            swept = now;
            server.sweep(now);
            server.newest = latest.as_deref().map(newest).unwrap_or_default();
        }
        if let Some(path) = board.as_ref().filter(|_| shown.is_empty() || now - written > WRITE) {
            written = now;
            let new = server.board(tally.sums(today()));
            if new != shown && save(path, &new) {
                shown = new;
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
