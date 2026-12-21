mod analysis;
mod debrief;
mod engineer;
mod frame;
mod laps;
mod metrics;
mod rawlog;
mod recorder;
mod simulate;
mod store;
mod turns;
mod view;
mod web;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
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
        /// Serve the live page, Prometheus metrics and /healthz on this address, for example 0.0.0.0:9105.
        #[arg(long)]
        metrics: Option<String>,
        /// Postgres URL for the permanent lap store; unset keeps it off.
        #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
        database_url: Option<String>,
    },
    /// Store session files, or every session in a folder, in the permanent lap store.
    Import {
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
        database_url: String,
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
    /// Send a recorded session to a recorder with its original timing, to see its debrief again.
    Replay {
        /// A session file (`.kkraw` or `.kkraw.gz`), or a folder to use its newest session.
        session: PathBuf,
        #[arg(long, default_value = "127.0.0.1:5000")]
        to: String,
        /// How many times faster than real time to send.
        #[arg(long, default_value_t = 1.0)]
        speed: f64,
    },
    /// Send synthetic packets, to test the chain without the game.
    Simulate {
        #[arg(long, default_value = "127.0.0.1:5000")]
        to: String,
        #[arg(long, default_value_t = 5)]
        laps: u16,
        /// Send at 60 packets a second, like the game, instead of as fast as possible.
        #[arg(long)]
        realtime: bool,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Record {
            bind,
            out,
            idle_secs,
            metrics,
            database_url,
        } => record(
            &bind,
            &out,
            Duration::from_secs(idle_secs),
            metrics.as_deref(),
            database_url.as_deref().filter(|u| !u.is_empty()),
        ),
        Command::Import {
            paths,
            database_url,
        } => import(&paths, &database_url),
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
        Command::Replay { session, to, speed } => replay(&session, &to, speed),
        Command::Simulate { to, laps, realtime } => {
            let socket = UdpSocket::bind("0.0.0.0:0")?;
            let packets = simulate::session(laps);
            for p in &packets {
                socket.send_to(p, &to)?;
                std::thread::sleep(if realtime {
                    Duration::from_micros(16_667)
                } else {
                    Duration::from_micros(200)
                });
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

/// Seconds since the Unix epoch.
pub fn unix_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

fn record(
    bind: &str,
    dir: &Path,
    idle: Duration,
    metrics_bind: Option<&str>,
    db: Option<&str>,
) -> Result<()> {
    let mut rec = recorder::Recorder::new(dir, idle)?;
    let metrics = Arc::new(Mutex::new(metrics::Metrics::default()));
    let socket = UdpSocket::bind(bind).with_context(|| format!("listen on {bind}"))?;
    socket.set_read_timeout(Some(Duration::from_secs(1)))?;
    let importer = match db {
        Some(url) => Some(store::spawn(url.to_owned(), sessions(dir)?)),
        None => None,
    };
    if let Some(addr) = metrics_bind {
        web::serve(addr, metrics.clone(), db)?;
        println!("live page on http://{addr}/, metrics on http://{addr}/metrics");
    }
    println!("listening on {bind}, saving sessions to {}", dir.display());
    let mut buf = [0u8; 65536];
    loop {
        let received = socket.recv_from(&mut buf);
        let mut m = metrics.lock().unwrap_or_else(|e| e.into_inner());
        match received {
            Ok((n, _)) if frame::has_identifier(&buf[..n]) => {
                m.packet(frame::decode(&buf[..n]).as_ref(), unix_now());
                for line in rec.packet(Instant::now(), now_micros(), &buf[..n])? {
                    println!("{line}");
                }
            }
            Ok(_) => m.dropped(),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e.into()),
        }
        if let Some((line, path)) = rec.tick(Instant::now())? {
            m.idle();
            println!("{line}");
            if let Some(tx) = &importer {
                let _ = tx.send(path);
            }
        }
        m.heartbeat(unix_now());
    }
}

fn replay(session: &Path, to: &str, speed: f64) -> Result<()> {
    anyhow::ensure!(speed > 0.0, "--speed must be above 0");
    let packets = rawlog::read_all(&resolve(session)?)?;
    let first = packets
        .first()
        .context("the session has no packets")?
        .recv_micros;
    let last = packets.last().map_or(first, |p| p.recv_micros);
    println!(
        "sending {} packets ({:.0} s of driving) to {to} at {speed}x",
        packets.len(),
        (last - first) as f64 / 1e6
    );
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    let start = Instant::now();
    for p in &packets {
        let due = Duration::from_secs_f64((p.recv_micros - first) as f64 / 1e6 / speed);
        if let Some(wait) = due.checked_sub(start.elapsed()) {
            std::thread::sleep(wait);
        }
        socket.send_to(&p.bytes, to)?;
    }
    println!("done in {:.0} s", start.elapsed().as_secs_f64());
    Ok(())
}

fn import(paths: &[PathBuf], url: &str) -> Result<()> {
    let mut client = store::connect(url)?;
    for path in paths {
        let files = if path.is_dir() {
            sessions(path)?
        } else {
            vec![path.clone()]
        };
        for file in files {
            match store::import(&mut client, &file) {
                Ok(line) => println!("{line}"),
                Err(store::Fail::File(e)) => eprintln!("not stored: {e:#}"),
                Err(store::Fail::Db(e)) => return Err(e),
            }
        }
    }
    Ok(())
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
