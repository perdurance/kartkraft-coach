mod analysis;
mod frame;
mod laps;
mod rawlog;
mod recorder;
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
        /// Seconds without packets after which the session file is closed.
        #[arg(long, default_value_t = 60)]
        idle_secs: u64,
    },
    /// List the session files in a folder, oldest first.
    List {
        #[arg(default_value = "sessions")]
        dir: PathBuf,
    },
    /// Write the coaching report for a recorded session.
    Report {
        /// A session file, or a folder to use its newest session.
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
        Command::Record {
            bind,
            out,
            idle_secs,
        } => record(&bind, &out, Duration::from_secs(idle_secs)),
        Command::List { dir } => {
            for path in sessions(&dir)? {
                let size = std::fs::metadata(&path)?.len();
                println!("{}  {:.1} MB", path.display(), size as f64 / 1e6);
            }
            Ok(())
        }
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
            for p in rawlog::read_all(&resolve(&session)?)?.iter().take(count) {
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

fn record(bind: &str, dir: &Path, idle: Duration) -> Result<()> {
    let mut rec = recorder::Recorder::new(dir, idle)?;
    let socket = UdpSocket::bind(bind).with_context(|| format!("listen on {bind}"))?;
    socket.set_read_timeout(Some(Duration::from_secs(1)))?;
    println!("listening on {bind}, saving sessions to {}", dir.display());
    let mut buf = [0u8; 65536];
    loop {
        match socket.recv_from(&mut buf) {
            Ok((n, _)) if frame::has_identifier(&buf[..n]) => {
                for line in rec.packet(Instant::now(), now_micros(), &buf[..n])? {
                    println!("{line}");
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
        if let Some(line) = rec.tick(Instant::now())? {
            println!("{line}");
        }
    }
}

/// Session files in `dir`, oldest first: the names start with the date and time.
fn sessions(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("read {}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "kkraw"))
        .collect();
    files.sort();
    Ok(files)
}

/// The file itself, or the newest session when `path` is a folder.
fn resolve(path: &Path) -> Result<PathBuf> {
    if !path.is_dir() {
        return Ok(path.to_path_buf());
    }
    let newest = sessions(path)?
        .pop()
        .with_context(|| format!("no sessions in {}", path.display()))?;
    eprintln!("using {}", newest.display());
    Ok(newest)
}

fn load(path: &Path) -> Result<(Vec<laps::Lap>, Option<String>)> {
    let packets = rawlog::read_all(&resolve(path)?)?;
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
