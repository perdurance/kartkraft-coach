//! State behind the live web page: the lap's path for the track map, the session's grip
//! outline, and the lap times, all rebuilt from the packet stream.

use crate::frame::{Dash, Motion};
use std::fmt::Write as _;

const G: f32 = 9.81;
/// The grip outline keeps the highest g seen in each of this many directions.
pub const SECTORS: usize = 32;
const PATH_STEP_SECS: f32 = 0.1;
/// Time constant of the filter on g before it enters the grip outline; one-frame kerb spikes reach 3 g.
const G_SMOOTH_SECS: f32 = 0.1;
const PATH_MAX_POINTS: usize = 20_000;

#[derive(Default)]
pub struct View {
    lap: Option<u16>,
    x: f32,
    y: f32,
    since_point: f32,
    path: Vec<[f32; 3]>,
    last_path: Vec<[f32; 3]>,
    map_version: u64,
    envelope: [f32; SECTORS],
    smooth_g: Option<(f32, f32)>,
    laps: Vec<f32>,
}

/// Writes `v` rounded to 3 decimals, or `null` when the game sends NaN or infinity.
pub(crate) fn num(out: &mut String, v: f32) {
    if v.is_finite() {
        let _ = write!(out, "{}", (v * 1000.0).round() / 1000.0);
    } else {
        out.push_str("null");
    }
}

pub(crate) fn string(out: &mut String, v: &str) {
    out.push('"');
    for c in v.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

pub(crate) fn nums(out: &mut String, values: impl IntoIterator<Item = f32>) {
    out.push('[');
    for (i, v) in values.into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        num(out, v);
    }
    out.push(']');
}

fn sector(lateral: f32, longitudinal: f32) -> usize {
    let turn = longitudinal
        .atan2(lateral)
        .rem_euclid(std::f32::consts::TAU);
    ((turn / std::f32::consts::TAU * SECTORS as f32) as usize).min(SECTORS - 1)
}

impl View {
    /// Advances the map by one packet.
    /// `dash` and `motion` are the newest values, carried forward when a packet leaves them out.
    /// `fresh` is the motion in this packet only; `dt` is the seconds since the last packet.
    pub fn update(
        &mut self,
        dash: Option<&Dash>,
        motion: Option<&Motion>,
        fresh: Option<&Motion>,
        dt: f32,
    ) {
        if let Some(d) = dash
            && self.lap != Some(d.lap_count)
        {
            self.new_lap(d);
        }
        if let Some(m) = fresh {
            let (lat, lon) = (m.accel_y / G, m.accel_x / G);
            if lat.is_finite() && lon.is_finite() {
                let k = 1.0 - (-dt.max(0.0) / G_SMOOTH_SECS).exp();
                let (slat, slon) = match self.smooth_g {
                    Some((a, b)) => (a + k * (lat - a), b + k * (lon - b)),
                    None => (lat, lon),
                };
                self.smooth_g = Some((slat, slon));
                let s = &mut self.envelope[sector(slat, slon)];
                *s = s.max(slat.hypot(slon));
            }
        }
        let Some(m) = motion else { return };
        if !(m.world_vx.is_finite() && m.world_vy.is_finite()) {
            return;
        }
        self.x += m.world_vx * dt;
        self.y += m.world_vy * dt;
        self.since_point += dt;
        if self.since_point >= PATH_STEP_SECS && self.path.len() < PATH_MAX_POINTS {
            self.since_point = 0.0;
            let speed = dash.map_or(0.0, |d| d.speed * 3.6);
            self.path.push([self.x, self.y, speed]);
        }
    }

    fn new_lap(&mut self, d: &Dash) {
        if self.lap.is_some_and(|l| l >= 1 && d.lap_count == l + 1) {
            if d.last_lap > 0.0 {
                self.laps.push(d.last_lap);
            }
            if self.path.len() > 10 {
                self.last_path = std::mem::take(&mut self.path);
                self.map_version += 1;
            }
        }
        self.lap = Some(d.lap_count);
        self.path.clear();
        (self.x, self.y, self.since_point) = (0.0, 0.0, 0.0);
    }

    /// Keeps laps, grip outline and paths after a pause, but forgets which lap was running,
    /// so the game's restarted lap counter does not add a lap time when driving resumes.
    pub fn pause(&mut self) {
        self.lap = None;
        self.smooth_g = None;
    }

    /// True when a lap, a path or the grip outline is kept from earlier driving.
    pub fn has_state(&self) -> bool {
        !self.laps.is_empty()
            || !self.path.is_empty()
            || !self.last_path.is_empty()
            || self.envelope.iter().any(|&g| g > 0.0)
    }

    /// Forgets everything, for a new track.
    pub fn clear(&mut self) {
        *self = Self {
            map_version: self.map_version + 1,
            ..Self::default()
        };
    }

    /// One JSON object with everything the page draws, except the map of the last lap.
    pub fn json(
        &self,
        track: &str,
        live: bool,
        dash: Option<&Dash>,
        motion: Option<&Motion>,
    ) -> String {
        let mut o = String::with_capacity(768);
        o.push_str("{\"live\":");
        o.push_str(if live { "true" } else { "false" });
        o.push_str(",\"paused\":");
        o.push_str(if !live && self.has_state() {
            "true"
        } else {
            "false"
        });
        o.push_str(",\"track\":");
        string(&mut o, track);
        if let (true, Some(d)) = (live, dash) {
            let fields = [
                ("speed", d.speed * 3.6),
                ("rpm", d.rpm),
                ("gear", d.gear as f32),
                ("throttle", d.throttle),
                ("brake", d.brake),
                ("steer", d.steer),
                ("lap", d.lap_count as f32),
                ("sector", d.sector as f32),
                ("current", d.current_lap),
                ("last", d.last_lap),
                ("best", d.best_lap),
            ];
            for (k, v) in fields {
                let _ = write!(o, ",\"{k}\":");
                num(&mut o, v);
            }
        }
        if let (true, Some(m)) = (live, motion) {
            o.push_str(",\"g\":");
            nums(&mut o, [m.accel_y / G, m.accel_x / G]);
            o.push_str(",\"slip\":");
            nums(&mut o, m.wheels.iter().map(|w| w.slip_angle));
            let off = m.wheels.iter().filter(|w| w.surface.is_off_track()).count();
            let _ = write!(o, ",\"off\":{off}");
            o.push_str(",\"pos\":");
            nums(&mut o, [self.x, self.y]);
        }
        o.push_str(",\"envelope\":");
        nums(&mut o, self.envelope);
        o.push_str(",\"laps\":");
        nums(&mut o, self.laps.iter().copied());
        if !live || dash.is_none() {
            o.push_str(",\"last\":");
            match self.laps.last() {
                Some(&t) => num(&mut o, t),
                None => o.push_str("null"),
            }
        }
        let _ = write!(o, ",\"map\":{}}}", self.map_version);
        o
    }

    /// The path of the last completed lap as `[x, y, km/h]` points, and the current lap so far.
    pub fn map_json(&self) -> String {
        let mut o = String::with_capacity(32 * (self.last_path.len() + self.path.len()));
        let _ = write!(o, "{{\"version\":{}", self.map_version);
        for (key, path) in [("last", &self.last_path), ("current", &self.path)] {
            let _ = write!(o, ",\"{key}\":[");
            for (i, p) in path.iter().enumerate() {
                if i > 0 {
                    o.push(',');
                }
                nums(&mut o, *p);
            }
            o.push(']');
        }
        o.push('}');
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_survives_nan_and_odd_track_names() {
        let mut v = View::default();
        let mut o = String::new();
        num(&mut o, f32::NAN);
        num(&mut o, f32::INFINITY);
        assert_eq!(o, "nullnull");
        v.envelope[0] = f32::NAN;
        let text = v.json("Quote \" and \\ and \n", false, None, None);
        let parsed: serde_json::Value = serde_json::from_str(&text).expect(&text);
        assert_eq!(parsed["track"], "Quote \" and \\ and \n");
        assert!(parsed["envelope"][0].is_null());
    }

    #[test]
    fn sectors_match_the_directions_the_page_draws() {
        for i in 0..SECTORS {
            let a = (i as f32 + 0.5) / SECTORS as f32 * std::f32::consts::TAU;
            assert_eq!(sector(a.cos(), a.sin()), i);
        }
    }
}
