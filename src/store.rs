//! Permanent lap store in Postgres, filled from the `.kkraw` session files.
//!
//! The files stay the source of truth: each one is imported once, in one transaction, so a
//! lost database can be rebuilt with `import`, and a crash never leaves a session without laps.

use crate::analysis::{BINS, Trace};
use crate::view::{num, nums, string};
use crate::{frame, laps, rawlog};
use anyhow::{Context, Result};
use chrono::{DateTime, Local, NaiveDateTime, SecondsFormat, Utc};
use postgres::{Client, Config, NoTls, Row};
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

const SCHEMA: &str = "
create table if not exists sessions(
    id bigserial primary key,
    file text unique not null,
    track text not null,
    started_at timestamptz not null,
    imported_at timestamptz not null default now());
create table if not exists laps(
    id bigserial primary key,
    session_id bigint not null references sessions on delete cascade,
    seq int not null,
    number int not null,
    time_s real not null,
    game_best_s real,
    length_m real not null,
    pos real[] not null, t real[] not null, speed real[] not null,
    throttle real[] not null, brake real[] not null, steer real[] not null,
    lat_g real[] not null, lon_g real[] not null, x real[] not null, y real[] not null,
    unique(session_id, seq));";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const RETRY: Duration = Duration::from_secs(60);

/// Opens a connection and creates the tables if they are missing.
pub fn connect(url: &str) -> Result<Client> {
    let mut client = Config::from_str(url)
        .context("parse DATABASE_URL")?
        .connect_timeout(CONNECT_TIMEOUT)
        .connect(NoTls)
        .context("connect to the database")?;
    client.batch_execute(SCHEMA).context("create tables")?;
    Ok(client)
}

/// One session file, decoded and resampled, ready to insert.
pub struct SessionRows {
    pub file: String,
    pub track: Option<String>,
    pub started_at: DateTime<Utc>,
    /// Each complete lap in file order, which is its `seq`, with the game's best lap time once it was done.
    pub laps: Vec<(Option<f32>, Trace)>,
}

/// The start time in a `session-YYYYMMDD-HHMMSS[_n].kkraw` name, which the recorder writes in local time.
pub fn stamp_time(file: &str) -> Option<DateTime<Utc>> {
    let stamp = file.strip_prefix("session-")?.get(..15)?;
    let naive = NaiveDateTime::parse_from_str(stamp, "%Y%m%d-%H%M%S").ok()?;
    Some(naive.and_local_timezone(Local).earliest()?.to_utc())
}

fn file_name(path: &Path) -> Result<String> {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(str::to_owned)
        .with_context(|| format!("no file name in {}", path.display()))
}

/// Reads a session file; the first packet's receive time is the start, else the file name.
pub fn read_session(path: &Path) -> Result<SessionRows> {
    let file = file_name(path)?;
    let packets = rawlog::read_all(path)?;
    let started_at = packets
        .first()
        .and_then(|p| DateTime::from_timestamp_micros(p.recv_micros as i64))
        .or_else(|| stamp_time(&file))
        .with_context(|| format!("no start time for {file}"))?;
    let frames: Vec<frame::Frame> = packets
        .iter()
        .filter_map(|p| frame::decode(&p.bytes))
        .collect();
    let track = frames
        .iter()
        .find_map(|f| f.track.as_ref().and_then(|t| t.name.clone()));
    let laps = laps::split(laps::samples(frames))
        .iter()
        .filter_map(|l| Trace::from_lap(l).map(|t| (l.game_best, t)))
        .collect();
    Ok(SessionRows {
        file,
        track,
        started_at,
        laps,
    })
}

/// Inserts a session and its laps in one transaction; returns the laps inserted.
fn insert(client: &mut Client, rows: &SessionRows, track: &str) -> Result<usize, postgres::Error> {
    let mut tx = client.transaction()?;
    let Some(row) = tx.query_opt(
        "insert into sessions(file, track, started_at) values ($1, $2, $3)
         on conflict (file) do nothing returning id",
        &[&rows.file, &track, &rows.started_at],
    )?
    else {
        return Ok(0);
    };
    let id: i64 = row.get(0);
    let pos: Vec<f32> = (0..BINS).map(|k| k as f32 / (BINS - 1) as f32).collect();
    let mut inserted = 0;
    for (seq, (game_best, t)) in rows.laps.iter().enumerate() {
        let speed: Vec<f32> = t.speed.iter().map(|v| v * 3.6).collect();
        inserted += tx.execute(
            "insert into laps(session_id, seq, number, time_s, game_best_s, length_m,
                 pos, t, speed, throttle, brake, steer, lat_g, lon_g, x, y)
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
             on conflict (session_id, seq) do nothing",
            &[
                &id,
                &(seq as i32),
                &(t.number as i32),
                &t.time,
                game_best,
                &t.length_m,
                &pos,
                &t.t,
                &speed,
                &t.throttle,
                &t.brake,
                &t.steer,
                &t.lat_g,
                &t.lon_g,
                &t.x,
                &t.y,
            ],
        )? as usize;
    }
    tx.commit()?;
    Ok(inserted)
}

/// Why one file was not imported: a bad file is dropped, a database error is retried.
pub enum Fail {
    File(anyhow::Error),
    Db(anyhow::Error),
}

impl From<postgres::Error> for Fail {
    fn from(e: postgres::Error) -> Self {
        Fail::Db(e.into())
    }
}

/// Imports one file unless it is already stored; returns a line to print.
pub fn import(client: &mut Client, path: &Path) -> Result<String, Fail> {
    let file = file_name(path).map_err(Fail::File)?;
    if client
        .query_opt("select 1 from sessions where file = $1", &[&file])?
        .is_some()
    {
        return Ok(format!("already stored: {file}"));
    }
    let rows = read_session(path).map_err(Fail::File)?;
    let Some(track) = &rows.track else {
        return Ok(format!("not stored, no track name: {file}"));
    };
    let n = insert(client, &rows, track)?;
    Ok(format!("stored {file}: {track}, {n} laps"))
}

/// Starts the background importer with `files` queued; send it each session file that closes.
///
/// It owns its own connection, so a slow or absent database never holds up UDP receive.
pub fn spawn(url: String, files: Vec<PathBuf>) -> Sender<PathBuf> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut pending: VecDeque<PathBuf> = files.into();
        let mut client: Option<Client> = None;
        let mut failing = false;
        loop {
            while let Some(path) = pending.front() {
                let result = match client.as_mut() {
                    Some(c) => import(c, path),
                    None => connect(&url)
                        .map_err(Fail::Db)
                        .and_then(|c| import(client.insert(c), path)),
                };
                match result {
                    Ok(line) => {
                        if !line.starts_with("already") {
                            println!("{line}");
                        }
                        failing = false;
                        pending.pop_front();
                    }
                    Err(Fail::File(e)) => {
                        eprintln!("not stored: {e:#}");
                        pending.pop_front();
                    }
                    Err(Fail::Db(e)) => {
                        if !failing {
                            eprintln!("database unavailable, will retry: {e:#}");
                        }
                        failing = true;
                        client = None;
                        break;
                    }
                }
            }
            let next = if pending.is_empty() {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                rx.recv_timeout(RETRY)
            };
            match next {
                Ok(path) => pending.push_back(path),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    tx
}

fn time(out: &mut String, t: DateTime<Utc>) {
    string(out, &t.to_rfc3339_opts(SecondsFormat::Secs, true));
}

fn opt_num(out: &mut String, v: Option<f32>) {
    match v {
        Some(v) => num(out, v),
        None => out.push_str("null"),
    }
}

/// Writes `rows` as a JSON array, one object per row.
fn array(rows: &[Row], mut object: impl FnMut(&mut String, &Row)) -> String {
    let mut o = String::from("[");
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        object(&mut o, row);
    }
    o.push(']');
    o
}

fn tracks(c: &mut Client) -> Result<String, postgres::Error> {
    let rows = c.query(
        "select s.track, count(l.id), count(distinct s.id), min(l.time_s),
                (array_agg(l.id order by l.time_s, l.id))[1], max(s.started_at)
         from sessions s join laps l on l.session_id = s.id
         group by s.track order by max(s.started_at) desc, s.track",
        &[],
    )?;
    Ok(array(&rows, |o, r| {
        o.push_str("{\"track\":");
        string(o, r.get(0));
        let _ = write!(
            o,
            ",\"laps\":{},\"sessions\":{},\"best_s\":",
            r.get::<_, i64>(1),
            r.get::<_, i64>(2)
        );
        num(o, r.get(3));
        let _ = write!(
            o,
            ",\"best_lap_id\":{},\"last_driven\":",
            r.get::<_, i64>(4)
        );
        time(o, r.get(5));
        o.push('}');
    }))
}

fn laps_of(c: &mut Client, track: &str) -> Result<String, postgres::Error> {
    let rows = c.query(
        "select l.id, l.session_id, s.started_at, l.number, l.time_s, l.game_best_s, l.length_m,
                l.seq
         from laps l join sessions s on s.id = l.session_id
         where s.track = $1 order by l.time_s, l.id",
        &[&track],
    )?;
    Ok(array(&rows, |o, r| {
        let _ = write!(
            o,
            "{{\"id\":{},\"session_id\":{},\"session_started\":",
            r.get::<_, i64>(0),
            r.get::<_, i64>(1)
        );
        time(o, r.get(2));
        let _ = write!(
            o,
            ",\"seq\":{},\"number\":{},\"time_s\":",
            r.get::<_, i32>(7),
            r.get::<_, i32>(3)
        );
        num(o, r.get(4));
        o.push_str(",\"game_best_s\":");
        opt_num(o, r.get(5));
        o.push_str(",\"length_m\":");
        num(o, r.get(6));
        o.push('}');
    }))
}

const SERIES: [&str; 10] = [
    "pos", "t", "speed", "throttle", "brake", "steer", "lat_g", "lon_g", "x", "y",
];

fn lap(c: &mut Client, id: i64) -> Result<Option<String>, postgres::Error> {
    let Some(r) = c.query_opt(
        "select l.id, s.track, l.session_id, s.started_at, l.number, l.time_s, l.game_best_s,
                l.length_m, l.pos, l.t, l.speed, l.throttle, l.brake, l.steer, l.lat_g, l.lon_g,
                l.x, l.y
         from laps l join sessions s on s.id = l.session_id where l.id = $1",
        &[&id],
    )?
    else {
        return Ok(None);
    };
    let mut o = format!("{{\"id\":{},\"track\":", r.get::<_, i64>(0));
    string(&mut o, r.get(1));
    let _ = write!(
        o,
        ",\"session_id\":{},\"session_started\":",
        r.get::<_, i64>(2)
    );
    time(&mut o, r.get(3));
    let _ = write!(o, ",\"number\":{},\"time_s\":", r.get::<_, i32>(4));
    num(&mut o, r.get(5));
    o.push_str(",\"game_best_s\":");
    opt_num(&mut o, r.get(6));
    o.push_str(",\"length_m\":");
    num(&mut o, r.get(7));
    for (k, name) in SERIES.iter().enumerate() {
        let _ = write!(o, ",\"{name}\":");
        nums(&mut o, r.get::<_, Vec<f32>>(8 + k));
    }
    o.push('}');
    Ok(Some(o))
}

fn progress(c: &mut Client, track: &str) -> Result<String, postgres::Error> {
    let rows = c.query(
        "select s.id, s.started_at, min(l.time_s), count(l.id)
         from sessions s join laps l on l.session_id = s.id
         where s.track = $1 group by s.id order by s.started_at, s.id",
        &[&track],
    )?;
    Ok(array(&rows, |o, r| {
        let _ = write!(o, "{{\"session_id\":{},\"started_at\":", r.get::<_, i64>(0));
        time(o, r.get(1));
        o.push_str(",\"best_s\":");
        num(o, r.get(2));
        let _ = write!(o, ",\"laps\":{}}}", r.get::<_, i64>(3));
    }))
}

/// Decodes `%XX` escapes and `+` as a space; `None` for a broken escape or invalid UTF-8.
fn url_decode(s: &str) -> Option<String> {
    let mut out = Vec::with_capacity(s.len());
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        match b {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = [bytes.next()?, bytes.next()?];
                if !hex.iter().all(u8::is_ascii_hexdigit) {
                    return None;
                }
                out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
            }
            b => out.push(b),
        }
    }
    String::from_utf8(out).ok()
}

fn param(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (url_decode(k)? == key).then(|| url_decode(v))?
    })
}

fn error(message: &str) -> String {
    format!("{{\"error\":\"{message}\"}}")
}

/// Answers `/history/<route>?<query>` with an HTTP status and a JSON body.
///
/// `url` is `None` when no database is configured. Each request opens its own connection.
pub fn http(url: Option<&str>, route: &str, query: &str) -> (&'static str, String) {
    let Some(url) = url else {
        return ("503 Service Unavailable", error("no database"));
    };
    let track = param(query, "track").unwrap_or_default();
    let run = |f: &dyn Fn(&mut Client) -> Result<Option<String>, postgres::Error>| {
        let result = connect(url).and_then(|mut c| f(&mut c).map_err(Into::into));
        match result {
            Ok(Some(body)) => ("200 OK", body),
            Ok(None) => ("404 Not Found", error("not found")),
            Err(e) => {
                eprintln!("history: {e:#}");
                ("503 Service Unavailable", error("database unavailable"))
            }
        }
    };
    match route {
        "tracks" => run(&|c| tracks(c).map(Some)),
        "laps" => run(&|c| laps_of(c, &track).map(Some)),
        "progress" => run(&|c| progress(c, &track).map(Some)),
        _ => match route.strip_prefix("lap/").map(str::parse::<i64>) {
            Some(Ok(id)) => run(&|c| lap(c, id)),
            Some(Err(_)) => ("400 Bad Request", error("bad id")),
            None => ("404 Not Found", error("not found")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn file_name_gives_the_local_start_time() {
        let want = Local
            .with_ymd_and_hms(2026, 12, 20, 14, 5, 9)
            .unwrap()
            .to_utc();
        assert_eq!(stamp_time("session-20261220-140509.kkraw"), Some(want));
        assert_eq!(stamp_time("session-20261220-140509_2.kkraw"), Some(want));
        assert_eq!(stamp_time("notes.kkraw"), None);
        assert_eq!(stamp_time("session-2026.kkraw"), None);
    }

    #[test]
    fn query_values_are_url_decoded() {
        let q = "x=1&track=Circuit+de%20la%20Sarthe%C3%A9&y";
        assert_eq!(
            param(q, "track").as_deref(),
            Some("Circuit de la Sarthe\u{e9}")
        );
        assert_eq!(param(q, "y").as_deref(), Some(""));
        assert_eq!(param(q, "z"), None);
        assert_eq!(url_decode("%zz"), None);
        assert_eq!(url_decode("%+1"), None);
        assert_eq!(url_decode("%e9"), None);
    }

    #[test]
    fn history_without_a_database_answers_503() {
        let (status, body) = http(None, "tracks", "");
        assert!(status.starts_with("503"));
        assert_eq!(body, r#"{"error":"no database"}"#);
    }

    #[test]
    fn a_restarted_lap_counter_keeps_both_runs() {
        let path = std::env::temp_dir().join(format!("kk-two-runs-{}.kkraw", std::process::id()));
        let mut w = rawlog::Writer::create(&path).unwrap();
        let run = crate::simulate::session(3);
        for (i, p) in run.iter().chain(&run).enumerate() {
            w.append(1_766_239_509_000_000 + i as u64 * 16_667, p)
                .unwrap();
        }
        w.flush().unwrap();
        drop(w);
        let rows = read_session(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let numbers: Vec<u16> = rows.laps.iter().map(|(_, t)| t.number).collect();
        assert_eq!(numbers, vec![1, 2, 1, 2]);
    }

    #[test]
    fn a_session_file_becomes_rows() {
        let path = std::env::temp_dir().join(format!(
            "session-20261220-140509_{}.kkraw",
            std::process::id()
        ));
        let mut w = rawlog::Writer::create(&path).unwrap();
        for (i, p) in crate::simulate::session(3).iter().enumerate() {
            w.append(1_766_239_509_000_000 + i as u64 * 16_667, p)
                .unwrap();
        }
        w.flush().unwrap();
        drop(w);
        let rows = read_session(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(rows.track.as_deref(), Some("Synthetic Ring"));
        assert_eq!(rows.started_at.timestamp(), 1_766_239_509);
        assert_eq!(rows.laps.len(), 2);
        let (best, t) = &rows.laps[0];
        assert!(best.is_some_and(|b| (b - t.time).abs() < 1e-3));
        for v in [&t.t, &t.speed, &t.steer, &t.x, &t.y, &t.lat_g] {
            assert_eq!(v.len(), BINS);
        }
    }
}
