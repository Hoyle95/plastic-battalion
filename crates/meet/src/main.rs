use meet::PORT;
use meet::server::{Limits, Server};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

const SWEEP: Duration = Duration::from_secs(5);
const REPORT: Duration = Duration::from_secs(600);

fn main() -> std::io::Result<()> {
    let (mut port, mut limits) = (PORT, Limits::default());
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => port = args.next().and_then(|v| v.parse().ok()).unwrap_or(PORT),
            "--no-relay" => limits.relay = false,
            _ => {
                println!("Usage: meeting-server [--port {PORT}] [--no-relay]");
                return Ok(());
            }
        }
    }
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
    socket.set_read_timeout(Some(Duration::from_secs(1)))?;
    println!("Listening on UDP port {}, relay {}", socket.local_addr()?.port(), if limits.relay { "on" } else { "off" });
    let mut server = Server::new(limits, Instant::now());
    let (mut swept, mut told, mut last) = (Instant::now(), Instant::now(), server.count());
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
        if now - swept > SWEEP {
            swept = now;
            server.sweep(now);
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
