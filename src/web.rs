//! Plain HTTP for the live page, the live data stream, Prometheus, the health probe and the
//! lap history.
//!
//! Each connection gets its own thread, so an open page never delays `/metrics` or
//! `/healthz`; the cluster restarts the pod when `/healthz` stops answering.

use crate::metrics::Metrics;
use crate::store;
use anyhow::{Context, Result};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PAGE: &str = include_str!("live.html");
const MAX_STREAMS: usize = 8;
const STREAM_PERIOD: Duration = Duration::from_millis(33);
const IDLE_PERIOD: Duration = Duration::from_millis(500);

static STREAMS: AtomicUsize = AtomicUsize::new(0);

/// Decrements the open-stream count when a stream ends, even on a write error.
struct StreamSlot;

impl Drop for StreamSlot {
    fn drop(&mut self) {
        STREAMS.fetch_sub(1, Ordering::SeqCst);
    }
}

fn reply(stream: &mut TcpStream, status: &str, kind: &str, body: &str) -> Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    Ok(())
}

/// Sends the newest values as Server-Sent Events, about 30 a second while driving.
fn live(mut stream: TcpStream, metrics: &Mutex<Metrics>) -> Result<()> {
    if STREAMS.fetch_add(1, Ordering::SeqCst) >= MAX_STREAMS {
        STREAMS.fetch_sub(1, Ordering::SeqCst);
        return reply(
            &mut stream,
            "503 Service Unavailable",
            "text/plain",
            "too many viewers\n",
        );
    }
    let _slot = StreamSlot;
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nX-Accel-Buffering: no\r\nConnection: keep-alive\r\n\r\n"
    )?;
    loop {
        let (json, driving) = {
            let m = metrics.lock().unwrap_or_else(|e| e.into_inner());
            (m.live_json(), m.is_live())
        };
        write!(stream, "data: {json}\n\n")?;
        stream.flush()?;
        std::thread::sleep(if driving { STREAM_PERIOD } else { IDLE_PERIOD });
    }
}

fn respond(mut stream: TcpStream, metrics: &Mutex<Metrics>, db: Option<&str>) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line)?;
    let target = line.split_whitespace().nth(1).unwrap_or("");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if path == "/live" {
        return live(stream, metrics);
    }
    if let Some(route) = path.strip_prefix("/history/") {
        let (status, body) = store::http(db, route, query);
        return reply(&mut stream, status, "application/json", &body);
    }
    let (status, kind, body) = {
        let m = metrics.lock().unwrap_or_else(|e| e.into_inner());
        match path {
            "/" => ("200 OK", "text/html; charset=utf-8", PAGE.to_string()),
            "/live/map" => ("200 OK", "application/json", m.map_json()),
            "/live/debrief" => ("200 OK", "application/json", m.debrief_json()),
            "/live/engineer" => ("200 OK", "application/json", m.pit_json()),
            "/metrics" => ("200 OK", "text/plain; version=0.0.4", m.render()),
            "/healthz" if m.healthy(crate::unix_now()) => ("200 OK", "text/plain", "ok\n".into()),
            "/healthz" => (
                "503 Service Unavailable",
                "text/plain",
                "receive loop stalled\n".into(),
            ),
            _ => ("404 Not Found", "text/plain", "not found\n".into()),
        }
    };
    reply(&mut stream, status, kind, &body)
}

fn run(listener: TcpListener, metrics: Arc<Mutex<Metrics>>, db: Option<Arc<str>>) {
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (metrics, db) = (metrics.clone(), db.clone());
            std::thread::spawn(move || {
                let _ = respond(stream, &metrics, db.as_deref());
            });
        }
    });
}

/// Serves `/`, `/live`, `/live/map`, `/live/debrief`, `/live/engineer`, `/metrics`, `/healthz` and `/history/*` on `bind` from
/// background threads. `db` is the database URL for the history; `None` answers 503.
pub fn serve(bind: &str, metrics: Arc<Mutex<Metrics>>, db: Option<&str>) -> Result<()> {
    let listener = TcpListener::bind(bind).with_context(|| format!("web server on {bind}"))?;
    run(listener, metrics, db.map(Arc::from));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn get(port: u16, path: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn metrics_answer_while_a_page_streams() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        run(listener, Arc::new(Mutex::new(Metrics::default())), None);

        let mut viewer = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(viewer, "GET /live HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        viewer
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut first = String::new();
        let mut reader = BufReader::new(&viewer);
        while !first.contains("data: ") {
            reader.read_line(&mut first).unwrap();
        }
        assert!(first.contains("text/event-stream"), "{first}");
        let json = first.split("data: ").nth(1).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(json.trim()).unwrap();
        assert_eq!(parsed["live"], false);

        assert!(get(port, "/metrics").contains("kartkraft_packets_received_total"));
        assert!(get(port, "/").contains("<canvas"));
        assert!(get(port, "/live/map").contains("\"last\":[]"));
        assert!(get(port, "/live/debrief").ends_with(r#"{"version":0,"laps":0}"#));
        let history = get(port, "/history/tracks");
        assert!(history.starts_with("HTTP/1.1 503"), "{history}");
        assert!(history.ends_with(r#"{"error":"no database"}"#), "{history}");
    }
}
