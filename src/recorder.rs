//! Writes packets to session files, and starts a new file after a pause in driving.
//!
//! A recorder that runs for weeks must not put every session in one file: the report
//! finds corners on one track and would apply them to laps from another.

use crate::{frame, rawlog};
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

struct Session {
    log: rawlog::Writer,
    path: PathBuf,
    last_packet: Instant,
    last_flush: Instant,
    packets: u64,
    lap: Option<u16>,
}

pub struct Recorder {
    dir: PathBuf,
    idle: Duration,
    session: Option<Session>,
}

/// A path in `dir` named after the local time; a taken name gets `_2`, which sorts after it.
fn new_path(dir: &Path) -> PathBuf {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let mut path = dir.join(format!("session-{stamp}.kkraw"));
    let mut n = 1;
    while path.exists() {
        n += 1;
        path = dir.join(format!("session-{stamp}_{n}.kkraw"));
    }
    path
}

impl Recorder {
    /// `idle` is the pause without packets after which the current file is closed.
    pub fn new(dir: &Path, idle: Duration) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        Ok(Self {
            dir: dir.to_path_buf(),
            idle,
            session: None,
        })
    }

    /// Saves one packet that carries the KartKraft identifier and returns lines to print.
    pub fn packet(&mut self, now: Instant, recv_micros: u64, bytes: &[u8]) -> Result<Vec<String>> {
        let mut lines = Vec::new();
        if self.session.is_none() {
            let path = new_path(&self.dir);
            lines.push(format!("session started: {}", path.display()));
            self.session = Some(Session {
                log: rawlog::Writer::create(&path)?,
                path,
                last_packet: now,
                last_flush: now,
                packets: 0,
                lap: None,
            });
        }
        let s = self.session.as_mut().expect("session opened above");
        s.log.append(recv_micros, bytes)?;
        s.last_packet = now;
        s.packets += 1;
        if let Some(d) = frame::decode(bytes).and_then(|f| f.dash) {
            if let Some(done) = s
                .lap
                .filter(|&l| l >= 1 && l != d.lap_count && d.last_lap > 0.0)
            {
                lines.push(format!(
                    "lap {done} done: {:.3} s (best {:.3} s)",
                    d.last_lap, d.best_lap
                ));
            }
            s.lap = Some(d.lap_count);
        }
        Ok(lines)
    }

    /// Flushes once a second, and closes the session after `idle` without packets.
    /// Returns a line to print and the closed file.
    pub fn tick(&mut self, now: Instant) -> Result<Option<(String, PathBuf)>> {
        let Some(s) = self.session.as_mut() else {
            return Ok(None);
        };
        if now.duration_since(s.last_packet) >= self.idle {
            let mut s = self.session.take().expect("checked above");
            s.log.flush()?;
            let line = format!(
                "session ended: {} ({} packets)",
                s.path.display(),
                s.packets
            );
            return Ok(Some((line, s.path)));
        }
        if now.duration_since(s.last_flush) >= Duration::from_secs(1) {
            s.log.flush()?;
            s.last_flush = now;
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulate;

    #[test]
    fn a_pause_starts_a_new_file() {
        let dir = std::env::temp_dir().join(format!("kk-rec-{}", std::process::id()));
        let mut rec = Recorder::new(&dir, Duration::from_secs(60)).unwrap();
        let packets = simulate::session(1);
        let t0 = Instant::now();
        rec.packet(t0, 1, &packets[0]).unwrap();
        rec.packet(t0 + Duration::from_secs(1), 2, &packets[1])
            .unwrap();
        assert_eq!(rec.tick(t0 + Duration::from_secs(30)).unwrap(), None);
        assert!(
            rec.tick(t0 + Duration::from_secs(61))
                .unwrap()
                .unwrap()
                .0
                .contains("2 packets")
        );
        rec.packet(t0 + Duration::from_secs(62), 3, &packets[2])
            .unwrap();
        rec.tick(t0 + Duration::from_secs(200)).unwrap();
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        let counts: Vec<usize> = files
            .iter()
            .map(|f| rawlog::read_all(f).unwrap().len())
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(counts, vec![2, 1]);
    }
}
