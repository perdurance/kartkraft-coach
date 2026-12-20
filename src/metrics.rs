//! Live Prometheus metrics for `record`, and the state behind the live web page.
//!
//! Live gauges exist only while a session is open, so Prometheus marks them stale when
//! driving stops instead of showing the last speed forever.

use crate::debrief::Debrief;
use crate::frame::{Dash, Frame, Motion};
use crate::view::View;
use std::fmt::Write as _;

const G: f32 = 9.81;
const WHEELS: [&str; 4] = ["rear_left", "front_left", "front_right", "rear_right"];
const STALE_LOOP_SECS: f64 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LapStats {
    pub top_speed: f32,
    pub min_speed: f32,
    pub peak_g: f32,
}

impl LapStats {
    fn add(&mut self, dash: &Dash, motion: &Motion, first: bool) {
        let g = motion.accel_x.hypot(motion.accel_y) / G;
        if first {
            *self = Self {
                top_speed: dash.speed,
                min_speed: dash.speed,
                peak_g: g,
            };
        } else {
            self.top_speed = self.top_speed.max(dash.speed);
            self.min_speed = self.min_speed.min(dash.speed);
            self.peak_g = self.peak_g.max(g);
        }
    }
}

#[derive(Default)]
pub struct Metrics {
    packets: u64,
    dropped: u64,
    laps: u64,
    off_track_secs: f64,
    last_packet_unix: Option<f64>,
    loop_unix: f64,
    track: String,
    dash: Option<Dash>,
    motion: Option<Motion>,
    live: bool,
    running: Option<LapStats>,
    last_lap: Option<LapStats>,
    view: View,
    debrief: Debrief,
}

fn esc(v: &str) -> String {
    v.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

impl Metrics {
    /// Records one packet with the KartKraft identifier, received at `unix` seconds.
    pub fn packet(&mut self, frame: Option<&Frame>, unix: f64) {
        self.packets += 1;
        let gap = self
            .last_packet_unix
            .map_or(0.0, |t| (unix - t).clamp(0.0, 0.1));
        self.last_packet_unix = Some(unix);
        self.live = true;
        let Some(frame) = frame else { return };
        if let Some(name) = frame.track.as_ref().and_then(|t| t.name.clone()) {
            if !self.track.is_empty() && self.track != name {
                self.view.clear();
                self.debrief.clear();
            }
            self.track = name;
        }
        self.debrief.push(frame);
        if let Some(m) = &frame.motion {
            self.motion = Some(m.clone());
        }
        if let Some(d) = &frame.dash {
            let previous = self.dash.as_ref().map(|p| p.lap_count);
            if previous.is_some_and(|l| l >= 1 && l != d.lap_count) {
                self.laps += 1;
                self.last_lap = self.running.take();
            }
            if previous != Some(d.lap_count) {
                self.running = None;
            }
            self.dash = Some(d.clone());
        }
        self.view.update(
            self.dash.as_ref(),
            self.motion.as_ref(),
            frame.motion.as_ref(),
            gap as f32,
        );
        if let (Some(d), Some(m)) = (&self.dash, &self.motion) {
            let first = self.running.is_none();
            self.running
                .get_or_insert_with(LapStats::default)
                .add(d, m, first);
            if m.wheels.iter().filter(|w| w.surface.is_off_track()).count() >= 2 {
                self.off_track_secs += gap;
            }
        }
    }

    pub fn dropped(&mut self) {
        self.dropped += 1;
    }

    /// The session closed after a pause: hide the live gauges and forget the partial lap,
    /// but keep the lap times and maps so the page still shows the last driving.
    pub fn idle(&mut self) {
        self.live = false;
        self.dash = None;
        self.motion = None;
        self.running = None;
        self.view.pause();
        self.debrief.pause();
    }

    /// The newest values for the live page, as one JSON object.
    /// `debrief` is a version number; the page fetches `/live/debrief` when it changes.
    pub fn live_json(&self) -> String {
        let mut o = self.view.json(
            &self.track,
            self.live,
            self.dash.as_ref(),
            self.motion.as_ref(),
        );
        o.pop();
        let _ = write!(o, ",\"debrief\":{},\"pit\":", self.debrief.version());
        self.debrief.live_json(&mut o);
        o.push('}');
        o
    }

    pub fn debrief_json(&self) -> String {
        self.debrief.json()
    }

    pub fn pit_json(&self) -> String {
        self.debrief.pit_json()
    }

    pub fn is_live(&self) -> bool {
        self.live
    }

    pub fn map_json(&self) -> String {
        self.view.map_json()
    }

    /// Called on every pass of the receive loop, which wakes at least once a second.
    pub fn heartbeat(&mut self, unix: f64) {
        self.loop_unix = unix;
    }

    pub fn healthy(&self, unix: f64) -> bool {
        unix - self.loop_unix < STALE_LOOP_SECS
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        let track = format!("track=\"{}\"", esc(&self.track));
        let mut metric = |name: &str, kind: &str, help: &str, samples: &[(String, f64)]| {
            if samples.is_empty() {
                return;
            }
            let _ = writeln!(
                out,
                "# HELP kartkraft_{name} {help}\n# TYPE kartkraft_{name} {kind}"
            );
            for (labels, v) in samples {
                match labels.is_empty() {
                    true => writeln!(out, "kartkraft_{name} {v}"),
                    false => writeln!(out, "kartkraft_{name}{{{labels}}} {v}"),
                }
                .ok();
            }
        };
        let one = |v: f64| vec![(track.clone(), v)];
        metric(
            "packets_received_total",
            "counter",
            "Packets with the KartKraft identifier.",
            &[(String::new(), self.packets as f64)],
        );
        metric(
            "packets_dropped_total",
            "counter",
            "Packets without the KartKraft identifier.",
            &[(String::new(), self.dropped as f64)],
        );
        metric(
            "laps_completed_total",
            "counter",
            "Laps driven from line to line.",
            &[(String::new(), self.laps as f64)],
        );
        metric(
            "off_track_seconds_total",
            "counter",
            "Seconds with two or more wheels off the track.",
            &[(String::new(), self.off_track_secs)],
        );
        if let Some(t) = self.last_packet_unix {
            metric(
                "last_packet_timestamp_seconds",
                "gauge",
                "Unix time of the newest packet.",
                &[(String::new(), t)],
            );
        }
        if let Some(s) = self.last_lap {
            metric(
                "lap_top_speed_kmh",
                "gauge",
                "Top speed in the last completed lap.",
                &one(s.top_speed as f64 * 3.6),
            );
            metric(
                "lap_min_speed_kmh",
                "gauge",
                "Lowest speed in the last completed lap.",
                &one(s.min_speed as f64 * 3.6),
            );
            metric(
                "lap_peak_g",
                "gauge",
                "Highest combined g in the last completed lap.",
                &one(s.peak_g as f64),
            );
        }
        let (Some(d), Some(m), true) = (&self.dash, &self.motion, self.live) else {
            return out;
        };
        if d.last_lap > 0.0 {
            metric(
                "last_lap_seconds",
                "gauge",
                "Time of the last completed lap.",
                &one(d.last_lap as f64),
            );
        }
        if d.best_lap > 0.0 {
            metric(
                "best_lap_seconds",
                "gauge",
                "Best lap time in the session.",
                &one(d.best_lap as f64),
            );
        }
        metric(
            "speed_kmh",
            "gauge",
            "Speed of the followed kart.",
            &one(d.speed as f64 * 3.6),
        );
        metric("rpm", "gauge", "Engine speed.", &one(d.rpm as f64));
        metric(
            "throttle_ratio",
            "gauge",
            "Throttle from 0 to 1.",
            &one(d.throttle as f64),
        );
        metric(
            "brake_ratio",
            "gauge",
            "Brake from 0 to 1.",
            &one(d.brake as f64),
        );
        metric(
            "steer_degrees",
            "gauge",
            "Steering angle.",
            &one(d.steer as f64),
        );
        metric("gear", "gauge", "Gear, 0 is neutral.", &one(d.gear as f64));
        metric(
            "position",
            "gauge",
            "Position in the session.",
            &one(d.pos as f64),
        );
        metric(
            "lap",
            "gauge",
            "Current lap number, 0 before the first line.",
            &one(d.lap_count as f64),
        );
        metric("sector", "gauge", "Current sector.", &one(d.sector as f64));
        metric(
            "current_lap_seconds",
            "gauge",
            "Time in the current lap.",
            &one(d.current_lap as f64),
        );
        let axes = [
            ("lateral", m.accel_y),
            ("longitudinal", m.accel_x),
            ("vertical", m.accel_z),
        ];
        let g: Vec<_> = axes
            .iter()
            .map(|(a, v)| (format!("{track},axis=\"{a}\""), (*v / G) as f64))
            .collect();
        metric(
            "g_force",
            "gauge",
            "Acceleration in g, in the kart's own frame.",
            &g,
        );
        let slip: Vec<_> = m
            .wheels
            .iter()
            .zip(WHEELS)
            .map(|(w, name)| (format!("{track},wheel=\"{name}\""), w.slip_angle as f64))
            .collect();
        metric(
            "slip_angle_degrees",
            "gauge",
            "Tyre slip angle; 0 is no slip.",
            &slip,
        );
        let off = m.wheels.iter().filter(|w| w.surface.is_off_track()).count();
        metric(
            "wheels_off_track",
            "gauge",
            "Wheels on grass, gravel, sand or tyres.",
            &one(off as f64),
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{frame, simulate};

    fn fed(laps: u16) -> Metrics {
        let mut m = Metrics::default();
        for (i, p) in simulate::session(laps).iter().enumerate() {
            m.packet(frame::decode(p).as_ref(), i as f64 / 60.0);
        }
        m
    }

    fn value(text: &str, series: &str) -> f64 {
        text.lines()
            .find(|l| l.starts_with(series))
            .and_then(|l| l.rsplit(' ').next())
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| panic!("{series} missing in\n{text}"))
    }

    #[test]
    fn exports_live_values_and_lap_results() {
        let text = fed(3).render();
        assert_eq!(value(&text, "kartkraft_laps_completed_total"), 2.0);
        assert!(value(&text, r#"kartkraft_speed_kmh{track="Synthetic Ring"}"#) > 0.0);
        assert!(
            value(
                &text,
                r#"kartkraft_lap_top_speed_kmh{track="Synthetic Ring"}"#
            ) > 100.0
        );
        assert!(text.contains(r#"kartkraft_g_force{track="Synthetic Ring",axis="lateral"}"#));
        assert!(text.contains(
            r#"kartkraft_slip_angle_degrees{track="Synthetic Ring",wheel="front_left"}"#
        ));
        assert!(
            value(
                &text,
                r#"kartkraft_best_lap_seconds{track="Synthetic Ring"}"#
            ) > 30.0
        );
    }

    #[test]
    fn live_gauges_vanish_when_the_session_ends() {
        let mut m = fed(2);
        m.idle();
        let text = m.render();
        assert!(!text.contains("kartkraft_speed_kmh"), "{text}");
        assert!(text.contains("kartkraft_lap_top_speed_kmh"));
        assert!(text.contains("kartkraft_last_packet_timestamp_seconds"));
    }

    fn json(m: &Metrics) -> serde_json::Value {
        let text = m.live_json();
        serde_json::from_str(&text).expect(&text)
    }

    #[test]
    fn a_pause_keeps_laps_grip_and_map() {
        let mut m = fed(3);
        let before = json(&m);
        assert_eq!(before["paused"], false);
        m.idle();
        let paused = json(&m);
        assert_eq!(paused["live"], false);
        assert_eq!(paused["paused"], true);
        assert_eq!(paused["track"], "Synthetic Ring");
        assert_eq!(paused["laps"], before["laps"]);
        assert_eq!(paused["laps"].as_array().unwrap().len(), 2);
        assert_eq!(paused["envelope"], before["envelope"]);
        assert_eq!(paused["map"], before["map"]);
        assert_eq!(
            paused["last"],
            *paused["laps"].as_array().unwrap().last().unwrap()
        );
        assert!(paused.get("speed").is_none());
        assert!(m.map_json().len() > 1000);
    }

    #[test]
    fn resuming_on_the_same_track_adds_no_bogus_lap() {
        let mut m = fed(3);
        m.idle();
        let resumed = |lap, current_lap| simulate::State {
            lap,
            current_lap,
            last_lap: 99.0,
            best_lap: 99.0,
            speed: 10.0,
            throttle: 1.0,
            brake: 0.0,
            accel_x: 0.0,
            accel_y: 0.0,
            world_vx: 10.0,
            world_vy: 0.0,
            track_pos: 0.0,
            slip: 0.0,
            off_track: false,
        };
        for (i, (lap, t)) in [(0, 0.0), (1, 0.0), (1, 0.5)].into_iter().enumerate() {
            let p = simulate::encode(&resumed(lap, t), true);
            m.packet(frame::decode(&p).as_ref(), 1000.0 + i as f64);
        }
        let live = json(&m);
        assert_eq!(live["paused"], false);
        assert_eq!(live["laps"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_new_track_forgets_the_old_one() {
        let mut m = fed(3);
        m.idle();
        let mut f = frame::decode(&simulate::session(1)[0]).unwrap();
        f.track.as_mut().unwrap().name = Some("Other".into());
        m.packet(Some(&f), 1000.0);
        let j = json(&m);
        assert_eq!(j["track"], "Other");
        assert!(j["laps"].as_array().unwrap().is_empty());
    }

    #[test]
    fn health_follows_the_receive_loop() {
        let mut m = Metrics::default();
        m.heartbeat(100.0);
        assert!(m.healthy(105.0));
        assert!(!m.healthy(111.0));
    }
}
