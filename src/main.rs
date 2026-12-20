mod analysis;
mod frame;
mod laps;
mod rawlog;
mod simulate;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Records KartKraft UDP telemetry and turns it into a lap-by-lap coaching report.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Listen for packets and save every one to a raw session file. Stop with Ctrl-C.
    Record {
        /// Address and port to listen on; must match OutputEndpoints in the game.
        #[arg(long, default_value = "0.0.0.0:5000")]
        bind: String,
        /// Folder for session files.
        #[arg(long, default_value = "sessions")]
        out: PathBuf,
    },
    /// Write the coaching report for a recorded session.
    Report {
        session: PathBuf,
        /// Write to this file instead of the terminal.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Write every complete lap, resampled by track position, as CSV.
    Csv {
        session: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Print the first decoded packets of a session, to check what the game sends.
    Dump {
        session: PathBuf,
        #[arg(long, default_value_t = 3)]
        count: usize,
    },
    /// Send synthetic packets, to test the chain without the game.
    Simulate {
        #[arg(long, default_value = "127.0.0.1:5000")]
        to: String,
        #[arg(long, default_value_t = 5)]
        laps: u16,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Record { bind, out } => record(&bind, &out),
        Command::Report { session, out } => {
            let (laps, track) = load(&session)?;
            let text = analysis::report(&laps, track.as_deref());
            match out {
                Some(path) => {
                    std::fs::write(&path, text).with_context(|| format!("write {}", path.display()))
                }
                None => {
                    print!("{text}");
                    Ok(())
                }
            }
        }
        Command::Csv { session, out } => {
            let (laps, _) = load(&session)?;
            std::fs::write(&out, analysis::csv(&laps))
                .with_context(|| format!("write {}", out.display()))
        }
        Command::Dump { session, count } => {
            for p in rawlog::read_all(&session)?.iter().take(count) {
                println!("{} bytes: {:#?}", p.bytes.len(), frame::decode(&p.bytes));
            }
            Ok(())
        }
        Command::Simulate { to, laps } => {
            let socket = UdpSocket::bind("0.0.0.0:0")?;
            let packets = simulate::session(laps);
            for p in &packets {
                socket.send_to(p, &to)?;
                std::thread::sleep(Duration::from_micros(200));
            }
            println!("sent {} packets to {to}", packets.len());
            Ok(())
        }
    }
}

fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_micros() as u64)
}

fn record(bind: &str, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!(
        "session-{}.kkraw",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ));
    let mut log = rawlog::Writer::create(&path)?;
    let socket = UdpSocket::bind(bind).with_context(|| format!("listen on {bind}"))?;
    socket.set_read_timeout(Some(Duration::from_secs(1)))?;
    println!("listening on {bind}, saving to {}", path.display());
    let mut buf = [0u8; 65536];
    let (mut count, mut last_flush, mut lap) = (0u64, Instant::now(), None::<u16>);
    loop {
        match socket.recv_from(&mut buf) {
            Ok((n, _)) if frame::has_identifier(&buf[..n]) => {
                log.append(now_micros(), &buf[..n])?;
                count += 1;
                if count == 1 {
                    println!("first packet received");
                }
                if let Some(d) = frame::decode(&buf[..n]).and_then(|f| f.dash) {
                    if let Some(done) =
                        lap.filter(|&l| l >= 1 && l != d.lap_count && d.last_lap > 0.0)
                    {
                        println!(
                            "lap {done} done: {:.3} s (best {:.3} s)",
                            d.last_lap, d.best_lap
                        );
                    }
                    lap = Some(d.lap_count);
                }
            }
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e.into()),
        }
        if last_flush.elapsed() >= Duration::from_secs(1) {
            log.flush()?;
            last_flush = Instant::now();
        }
    }
}

/// Decodes a session file into complete laps and a title (track name and start time).
fn load(path: &Path) -> Result<(Vec<laps::Lap>, Option<String>)> {
    let packets = rawlog::read_all(path)?;
    let started = packets
        .first()
        .and_then(|p| chrono::DateTime::from_timestamp_micros(p.recv_micros as i64));
    let frames: Vec<frame::Frame> = packets
        .iter()
        .filter_map(|p| frame::decode(&p.bytes))
        .collect();
    let track = frames
        .iter()
        .find_map(|f| f.track.as_ref().and_then(|t| t.name.clone()));
    let title = match (track, started) {
        (Some(t), Some(s)) => Some(format!(
            "{t}, {}",
            s.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M")
        )),
        (t, _) => t,
    };
    Ok((laps::split(laps::samples(frames)), title))
}
