//! The per-lap debrief: after every completed lap, the last lap against the best one,
//! corner by corner, with one tip and the limits reached so far, as JSON for the dashboard.

use crate::analysis::{Analysis, Pass, Trace, smooth};
use crate::engineer;
use crate::frame::Frame;
use crate::laps::LapBuilder;
use crate::view::{num, string};
use std::fmt::Write as _;

/// A pass must lose at least this much to its fastest pass before it earns a tip.
const TIP_MIN_LOSS_S: f32 = 0.05;
const BRAKE_TIP_M: f32 = 10.0;
const SPEED_TIP_KMH: f32 = 3.0;
const THROTTLE_TIP_M: f32 = 10.0;
const BRAKE_PRESSURE_TIP: f32 = 0.25;
/// Limits ignore the top 1 % of smoothed samples, so a single bump does not set them.
const LIMIT_SHARE: f32 = 0.01;

#[derive(Default)]
pub struct Debrief {
    builder: LapBuilder,
    traces: Vec<Trace>,
    version: u64,
    json: String,
    pit: String,
    live: engineer::Live,
}

fn kmh(ms: f32) -> f32 {
    ms * 3.6
}

fn opt(out: &mut String, v: Option<f32>) {
    match v {
        Some(v) => num(out, v),
        None => out.push_str("null"),
    }
}

fn pass_json(out: &mut String, p: &Pass) {
    let _ = write!(out, "{{\"lap\":{},\"time\":", p.lap);
    num(out, p.time);
    out.push_str(",\"min_kmh\":");
    num(out, kmh(p.min_speed));
    out.push_str(",\"brake_m\":");
    opt(out, p.brake_before_m);
    let _ = write!(out, ",\"braked\":{},\"brake_max\":", p.brake_used);
    num(out, p.max_brake);
    out.push_str(",\"full_m\":");
    opt(out, p.throttle_after_m);
    out.push_str(",\"peak_g\":");
    num(out, p.peak_g);
    out.push_str(",\"exit_kmh\":");
    num(out, kmh(p.exit_speed));
    out.push('}');
}

/// One sentence on what to change in the corner where the last lap lost most.
fn tip(corner: usize, last: &Pass, fastest: &Pass) -> String {
    let lap = fastest.lap;
    let head = format!(
        "Corner {}: you lost {:.2} s to your pass on lap {lap}.",
        corner,
        last.time - fastest.time
    );
    let body = match (last.brake_before_m, fastest.brake_before_m) {
        (Some(a), Some(b)) if a - b > BRAKE_TIP_M => format!(
            "Brake later. You started {a:.0} m before the corner; on lap {lap}, {b:.0} m before."
        ),
        _ if last.max_brake - fastest.max_brake > BRAKE_PRESSURE_TIP => format!(
            "Brake less hard. You used {:.0} % brake; on lap {lap}, {:.0} %.",
            100.0 * last.max_brake,
            100.0 * fastest.max_brake
        ),
        _ if kmh(fastest.min_speed - last.min_speed) > SPEED_TIP_KMH => format!(
            "Keep more speed. Your slowest speed was {:.0} km/h; on lap {lap}, {:.0} km/h.",
            kmh(last.min_speed),
            kmh(fastest.min_speed)
        ),
        _ => match (last.throttle_after_m, fastest.throttle_after_m) {
            (Some(a), Some(b)) if a - b > THROTTLE_TIP_M => format!(
                "Go to full throttle sooner. You did it {a:.0} m after the slowest point; on lap {lap}, {b:.0} m after."
            ),
            (None, Some(b)) => format!(
                "Go to full throttle sooner. You did not reach full throttle; on lap {lap}, {b:.0} m after the slowest point."
            ),
            _ if kmh(fastest.exit_speed - last.exit_speed) > SPEED_TIP_KMH => format!(
                "Leave the corner faster. You left at {:.0} km/h; on lap {lap}, {:.0} km/h. Stay at full throttle after the slowest point.",
                kmh(last.exit_speed),
                kmh(fastest.exit_speed)
            ),
            _ => format!("Drive it as on lap {lap}."),
        },
    };
    format!("{head} {body}")
}

/// The value below which `1 - share` of the samples fall.
fn high(mut v: Vec<f32>, share: f32) -> f32 {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    v[((v.len() - 1) as f32 * (1.0 - share)).round() as usize]
}

fn limits_json(out: &mut String, traces: &[Trace]) {
    let mut lat = Vec::new();
    let (mut braking, mut accel) = (Vec::new(), Vec::new());
    let mut top = 0.0f32;
    for t in traces {
        lat.extend(smooth(&t.lat_g, 2).into_iter().map(f32::abs));
        let lon = smooth(&t.lon_g, 2);
        braking.extend(lon.iter().map(|v| -v));
        accel.extend(lon);
        top = t
            .speed
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(top, f32::max);
    }
    out.push_str("{\"lateral_g\":");
    num(out, high(lat, LIMIT_SHARE));
    out.push_str(",\"braking_g\":");
    num(out, high(braking, LIMIT_SHARE));
    out.push_str(",\"accel_g\":");
    num(out, high(accel, LIMIT_SHARE));
    out.push_str(",\"top_kmh\":");
    num(out, kmh(top));
    out.push('}');
}

/// The debrief for `traces` in lap order; the newest lap is the one being debriefed.
pub fn json(traces: &[Trace], version: u64) -> String {
    let mut o = String::with_capacity(4096);
    let _ = write!(o, "{{\"version\":{version},\"laps\":{}", traces.len());
    let (Some(a), Some(last)) = (Analysis::new(traces), traces.len().checked_sub(1)) else {
        o.push('}');
        return o;
    };
    let lap = |o: &mut String, i: usize| {
        let _ = write!(o, "{{\"lap\":{},\"time\":", traces[i].number);
        num(o, traces[i].time);
        o.push('}');
    };
    o.push_str(",\"best\":");
    lap(&mut o, a.best);
    o.push_str(",\"last\":");
    lap(&mut o, last);
    o.push_str(",\"ideal\":");
    num(&mut o, traces[a.best].time - a.ideal_gain());
    o.push_str(",\"length_m\":");
    num(&mut o, traces[a.best].length_m);
    o.push_str(",\"corners\":[");
    let mut worst: Option<(usize, f32)> = None;
    for (k, (c, p)) in a.corners.iter().zip(&a.passes).enumerate() {
        let fastest = (0..p.len())
            .min_by(|&x, &y| p[x].time.total_cmp(&p[y].time))
            .unwrap_or(a.best);
        let loss = p[last].time - p[fastest].time;
        if loss >= TIP_MIN_LOSS_S && worst.is_none_or(|(_, w)| loss > w) {
            worst = Some((k, loss));
        }
        if k > 0 {
            o.push(',');
        }
        let _ = write!(o, "{{\"n\":{},\"at_m\":", c.number);
        num(&mut o, c.apex as f32 * a.metres_per_bin);
        o.push_str(",\"frac\":");
        num(&mut o, c.apex as f32 / (crate::analysis::BINS - 1) as f32);
        o.push_str(",\"vs_best\":");
        num(&mut o, p[last].time - p[a.best].time);
        o.push_str(",\"loss\":");
        num(&mut o, loss);
        o.push_str(",\"last\":");
        pass_json(&mut o, &p[last]);
        o.push_str(",\"best\":");
        pass_json(&mut o, &p[a.best]);
        o.push_str(",\"fastest\":");
        pass_json(&mut o, &p[fastest]);
        o.push('}');
    }
    o.push_str("],\"tip\":");
    match worst {
        Some((k, _)) => {
            let p = &a.passes[k];
            let fastest = p
                .iter()
                .min_by(|x, y| x.time.total_cmp(&y.time))
                .unwrap_or(&p[a.best]);
            let _ = write!(o, "{{\"corner\":{},\"text\":", a.corners[k].number);
            string(&mut o, &tip(a.corners[k].number, &p[last], fastest));
            o.push('}');
        }
        None => o.push_str("null"),
    }
    o.push_str(",\"limits\":");
    limits_json(&mut o, traces);
    o.push('}');
    o
}

impl Debrief {
    /// Adds one packet; when it completes a lap, the debrief is rebuilt and its version goes up.
    pub fn push(&mut self, frame: &Frame) {
        let lap = self.builder.push(frame);
        if let Some(t) = lap.as_ref().and_then(Trace::from_lap) {
            self.traces.push(t);
            self.version += 1;
            self.json = json(&self.traces, self.version);
            let pit = engineer::report(&self.traces, self.version);
            self.pit = pit.json;
            self.live.rearm(pit.live);
        }
        if let Some(m) = &frame.motion {
            self.live.motion(m);
        }
        if let Some(d) = &frame.dash {
            self.live.update(d);
        }
    }

    /// The pit wall for the newest lap; see `engineer::report`.
    pub fn pit_json(&self) -> String {
        if self.pit.is_empty() {
            engineer::report(&self.traces, self.version).json
        } else {
            self.pit.clone()
        }
    }

    /// The live delta and microsector colours, as a JSON object.
    pub fn live_json(&self, out: &mut String) {
        self.live.json(out);
    }

    /// A pause starts a new session file, so the lap in progress no longer counts.
    pub fn pause(&mut self) {
        self.builder.reset();
        self.live.reset();
    }

    /// A new track: the old laps say nothing about it.
    pub fn clear(&mut self) {
        *self = Self {
            version: self.version + 1,
            ..Self::default()
        };
        self.json = json(&self.traces, self.version);
        self.pit = engineer::report(&self.traces, self.version).json;
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn json(&self) -> String {
        if self.json.is_empty() {
            json(&self.traces, self.version)
        } else {
            self.json.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{frame, laps, rawlog};

    fn fixture() -> Vec<rawlog::Packet> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/genk-2026-12-20-best-63.884.kkraw.gz");
        rawlog::read_all(&path).unwrap()
    }

    #[test]
    fn the_live_debrief_matches_the_report_on_a_real_session() {
        let packets = fixture();
        let mut d = Debrief::default();
        for p in &packets {
            if let Some(f) = frame::decode(&p.bytes) {
                d.push(&f);
            }
        }
        let j: serde_json::Value = serde_json::from_str(&d.json()).unwrap();
        assert_eq!(j["laps"], 7);
        assert_eq!(j["best"]["lap"], 7);
        assert!((j["best"]["time"].as_f64().unwrap() - 63.884).abs() < 0.001);

        let frames = packets.iter().filter_map(|p| frame::decode(&p.bytes));
        let traces: Vec<Trace> = laps::split(laps::samples(frames))
            .iter()
            .filter_map(Trace::from_lap)
            .collect();
        let a = Analysis::new(&traces).unwrap();
        let corners = j["corners"].as_array().unwrap();
        assert_eq!(corners.len(), a.corners.len());
        for (c, r) in corners.iter().zip(&a.corners) {
            let at = r.apex as f64 * a.metres_per_bin as f64;
            assert!((c["at_m"].as_f64().unwrap() - at).abs() < 0.01);
        }
        let ideal = (traces[a.best].time - a.ideal_gain()) as f64;
        assert!((j["ideal"].as_f64().unwrap() - ideal).abs() < 0.001);
        let lateral = j["limits"]["lateral_g"].as_f64().unwrap();
        assert!((1.4..2.5).contains(&lateral), "{lateral}");
    }

    #[test]
    fn a_pause_drops_the_lap_in_progress_but_keeps_the_laps() {
        let packets = fixture();
        let mut d = Debrief::default();
        let half = packets.len() / 2;
        for (i, p) in packets.iter().enumerate() {
            if i == half {
                d.pause();
            }
            if let Some(f) = frame::decode(&p.bytes) {
                d.push(&f);
            }
        }
        let j: serde_json::Value = serde_json::from_str(&d.json()).unwrap();
        assert_eq!(j["laps"], 6, "the lap cut by the pause is gone");
    }

    #[test]
    fn no_laps_gives_a_small_valid_object() {
        let j: serde_json::Value = serde_json::from_str(&Debrief::default().json()).unwrap();
        assert_eq!(j["laps"], 0);
        assert!(j.get("corners").is_none());
    }
}
