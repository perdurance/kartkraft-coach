//! The pit wall: after every lap, sector and microsector times, each corner against the best
//! lap and the fastest pass, the racing line, trade-offs between corner entry and exit, and a few
//! short radio messages written for text-to-speech. During a lap, the live delta and colours.

use crate::analysis::{Analysis, BINS, Corner, Pass, Trace, nearest_from, refine};
use crate::frame::{Dash, Motion};
use crate::turns;
use crate::view::{num, string};
use std::fmt::Write as _;

/// Target length of one microsector; each sector is split into equal parts near this length.
const MICRO_M: f32 = 30.0;
/// Time gaps smaller than this are noise, not a gain or a loss.
const NOISE_S: f32 = 0.03;
/// Line offsets smaller than this are inside the error of the integrated path (about 1 m a lap).
const LINE_M: f32 = 1.5;
/// A trade-off on one lap: entry and exit gaps of at least `TRADE_MIN_S`, an exit loss
/// under `TRADE_MAX_S` (more is a slide or a spin, not a choice), and an apex speed no more
/// than `TRADE_APEX_KMH` below the reference (much less means over-slowing, not over-driving).
const TRADE_MIN_S: f32 = 0.05;
const TRADE_MAX_S: f32 = 1.0;
const TRADE_APEX_KMH: f32 = 2.0;
const PATTERN_MIN_LAPS: usize = 5;
const PATTERN_R: f32 = -0.4;
/// Laps slower than the best by more than this share (a spin, a stop) stay out of patterns.
const CLEAN_LAP_SHARE: f32 = 1.05;
const TRACE_POINTS: usize = 250;
const LINE_POINTS: usize = 48;
const TURN_IN_SHARE: f32 = 0.3;
const MAX_MESSAGES: usize = 4;

/// Sector and microsector lines as shares of the lap, taken from the reference lap.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// Boundaries from 0 to 1, so sector `k` runs from `sectors[k]` to `sectors[k + 1]`.
    pub sectors: Vec<f32>,
    pub micro: Vec<f32>,
    /// The sector of each microsector.
    pub micro_sector: Vec<usize>,
}

impl Layout {
    pub fn new(reference: &Trace) -> Self {
        let mut sectors = vec![0.0];
        sectors.extend(
            reference
                .sectors
                .iter()
                .copied()
                .filter(|f| (0.02..0.98).contains(f)),
        );
        if sectors.len() == 1 {
            sectors.extend([1.0 / 3.0, 2.0 / 3.0]);
        }
        sectors.push(1.0);
        let (mut micro, mut micro_sector) = (vec![0.0], Vec::new());
        for (k, w) in sectors.windows(2).enumerate() {
            let n = ((w[1] - w[0]) * reference.length_m / MICRO_M)
                .round()
                .max(1.0) as usize;
            for i in 1..=n {
                micro.push(w[0] + (w[1] - w[0]) * i as f32 / n as f32);
                micro_sector.push(k);
            }
        }
        Self {
            sectors,
            micro,
            micro_sector,
        }
    }
}

/// Lap time at share `f` of the lap: 0 at the line, the lap time at the next line.
fn t_at(trace: &Trace, f: f32) -> f32 {
    if f <= 0.0 {
        return 0.0;
    }
    if f >= 1.0 {
        return trace.time;
    }
    let x = f * (BINS - 1) as f32;
    let i = (x.floor() as usize).min(BINS - 2);
    let w = x - i as f32;
    trace.t[i] + w * (trace.t[i + 1] - trace.t[i])
}

fn splits(trace: &Trace, bounds: &[f32]) -> Vec<f32> {
    bounds
        .windows(2)
        .map(|w| t_at(trace, w[1]) - t_at(trace, w[0]))
        .collect()
}

/// F1 colours: `p` fastest of the session, `g` faster than the reference lap, `y` not faster,
/// `n` nothing to compare with yet. A gain must pass `NOISE_S`, the matching error at a
/// microsector line.
fn status(v: f32, best_before: Option<f32>, reference: Option<f32>) -> char {
    match (best_before, reference) {
        (None, _) => 'n',
        (Some(b), _) if v < b - NOISE_S => 'p',
        (_, Some(r)) if v < r - NOISE_S => 'g',
        _ => 'y',
    }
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

fn nums(out: &mut String, v: impl IntoIterator<Item = f32>) {
    out.push('[');
    for (i, x) in v.into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        num(out, x);
    }
    out.push(']');
}

fn argmin(v: &[f32]) -> usize {
    (0..v.len())
        .min_by(|&a, &b| v[a].total_cmp(&v[b]))
        .unwrap_or(0)
}

fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len().max(1) as f32
}

fn correlation(a: &[f32], b: &[f32]) -> Option<f32> {
    let (ma, mb) = (mean(a), mean(b));
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma).powi(2);
        sbb += (y - mb).powi(2);
    }
    (saa > 0.0 && sbb > 0.0).then(|| sab / (saa * sbb).sqrt())
}

/// What one lap did in one corner, beyond the shared `Pass`.
#[derive(Clone, Copy, Debug)]
struct Phase {
    entry: f32,
    exit: f32,
    turn_in_m: Option<f32>,
    entry_kmh: f32,
}

/// Entry and exit split at the best lap's apex `c.apex`, the same place for every lap; a split
/// at each lap's own slowest point would make a later apex look like a slower entry.
fn phase(t: &Trace, c: &Corner, p: &Pass, mpb: f32) -> Phase {
    let apex = p.apex.clamp(c.start, c.end);
    let split = c.apex;
    let peak = t.steer[c.start..=c.end]
        .iter()
        .map(|v| v.abs())
        .fold(0.0, f32::max);
    let turn_in = (c.start..=apex).find(|&i| t.steer[i].abs() >= TURN_IN_SHARE * peak);
    Phase {
        entry: t.t[split] - t.t[c.start],
        exit: t.t[c.end] - t.t[split],
        turn_in_m: turn_in.map(|i| (apex - i) as f32 * mpb),
        entry_kmh: kmh(t.speed[c.start]),
    }
}

/// Metres from the reference path, positive towards the inside of the corner.
fn inside_offset(r: &Trace, px: f32, py: f32, around: usize, turn: f32) -> f32 {
    let j = nearest_from(r, px, py, around.saturating_sub(16)).clamp(1, BINS - 2);
    let (dx, dy) = (r.x[j + 1] - r.x[j - 1], r.y[j + 1] - r.y[j - 1]);
    let len = dx.hypot(dy).max(1e-3);
    turn * (dx * (py - r.y[j]) - dy * (px - r.x[j])) / len
}

/// +1 when the reference path turns towards positive offsets around `apex`, else -1.
fn turn_sign(r: &Trace, apex: usize) -> f32 {
    let (a, b) = (apex.saturating_sub(10), (apex + 10).min(BINS - 1));
    let (ux, uy) = (r.x[apex] - r.x[a], r.y[apex] - r.y[a]);
    let (vx, vy) = (r.x[b] - r.x[apex], r.y[b] - r.y[apex]);
    if ux * vy - uy * vx >= 0.0 { 1.0 } else { -1.0 }
}

struct Line {
    turn_in: Option<f32>,
    apex: f32,
    exit: f32,
    reference: Vec<[f32; 2]>,
    other: Vec<[f32; 2]>,
}

/// Where `other` drove through corner `c` against `reference`, both already aligned by
/// `Trace::on`, and shifted so the reference apex is at the origin.
fn line(
    reference: &Trace,
    rp: &Pass,
    other: &Trace,
    op: &Pass,
    c: &Corner,
    turn_in: Option<usize>,
) -> Line {
    let (dx, dy) = (0.0, 0.0);
    let turn = turn_sign(reference, rp.apex);
    let at = |i: usize| inside_offset(reference, other.x[i] + dx, other.y[i] + dy, i, turn);
    let exit = (op.apex + (c.end.saturating_sub(op.apex)) / 2).min(BINS - 1);
    let (a, b) = (
        c.start.max(rp.apex.saturating_sub(70)),
        c.end.min(rp.apex + 70),
    );
    let (ox, oy) = (reference.x[rp.apex], reference.y[rp.apex]);
    let pick = |t: &Trace, sx: f32, sy: f32| {
        (0..LINE_POINTS)
            .map(|k| {
                let i = a + (b - a) * k / (LINE_POINTS - 1);
                [t.x[i] + sx - ox, t.y[i] + sy - oy]
            })
            .collect::<Vec<_>>()
    };
    Line {
        turn_in: turn_in.map(at),
        apex: at(op.apex),
        exit: at(exit),
        reference: pick(reference, 0.0, 0.0),
        other: pick(other, dx, dy),
    }
}

fn turn_in_bin(t: &Trace, c: &Corner, p: &Pass) -> Option<usize> {
    let peak = t.steer[c.start..=c.end]
        .iter()
        .map(|v| v.abs())
        .fold(0.0, f32::max);
    (c.start..=p.apex.clamp(c.start, c.end)).find(|&i| t.steer[i].abs() >= TURN_IN_SHARE * peak)
}

/// Why pass `a` differs from pass `b`, largest effect first, in short imperative phrases.
fn reasons(a: &Pass, pa: &Phase, b: &Pass, pb: &Phase, lap: u16) -> Vec<String> {
    let mut out = Vec::new();
    if let (Some(x), Some(y)) = (a.brake_before_m, b.brake_before_m) {
        if x - y > 8.0 {
            out.push(format!(
                "brake later: {x:.0} m before the apex, lap {lap} {y:.0} m"
            ));
        } else if y - x > 8.0 {
            out.push(format!(
                "brake earlier: {x:.0} m before the apex, lap {lap} {y:.0} m"
            ));
        }
    }
    if a.max_brake - b.max_brake > 0.25 {
        out.push(format!(
            "brake less hard: {:.0} %, lap {lap} {:.0} %",
            100.0 * a.max_brake,
            100.0 * b.max_brake
        ));
    }
    let dv = kmh(b.min_speed - a.min_speed);
    if dv > 3.0 {
        out.push(format!(
            "carry more speed: {:.0} km/h at the apex, lap {lap} {:.0}",
            kmh(a.min_speed),
            kmh(b.min_speed)
        ));
    } else if dv < -3.0 && pa.exit > pb.exit + NOISE_S {
        out.push(format!(
            "slow in, fast out: {:.0} km/h at the apex cost the exit, lap {lap} {:.0}",
            kmh(a.min_speed),
            kmh(b.min_speed)
        ));
    }
    if let (Some(x), Some(y)) = (pa.turn_in_m, pb.turn_in_m)
        && (x - y).abs() > 8.0
    {
        let w = if x > y { "later" } else { "earlier" };
        out.push(format!(
            "turn in {w}: {x:.0} m before the apex, lap {lap} {y:.0} m"
        ));
    }
    match (a.throttle_after_m, b.throttle_after_m) {
        (Some(x), Some(y)) if x - y > 8.0 => out.push(format!(
            "full throttle sooner: {x:.0} m after the apex, lap {lap} {y:.0} m"
        )),
        (None, Some(y)) => out.push(format!(
            "get to full throttle: lap {lap} did it {y:.0} m after the apex"
        )),
        _ => {}
    }
    if kmh(b.exit_speed - a.exit_speed) > 3.0 && out.is_empty() {
        out.push(format!(
            "exit faster: {:.0} km/h, lap {lap} {:.0}",
            kmh(a.exit_speed),
            kmh(b.exit_speed)
        ));
    }
    out
}

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 6] = ["", "", "twenty", "thirty", "forty", "fifty"];

fn say_int(n: u32) -> String {
    match n {
        0..=19 => ONES[n as usize].into(),
        20..=59 if n.is_multiple_of(10) => TENS[(n / 10) as usize].into(),
        20..=59 => format!("{} {}", TENS[(n / 10) as usize], ONES[(n % 10) as usize]),
        _ => n.to_string(),
    }
}

/// A lap time the way an engineer says it: 64.236 is "one oh four point two".
fn say_time(t: f32) -> String {
    let tenths = (t * 10.0).round() as u32;
    let (m, s, d) = (tenths / 600, (tenths / 10) % 60, tenths % 10);
    let secs = if m > 0 && s < 10 {
        format!("oh {}", ONES[s as usize])
    } else {
        say_int(s)
    };
    let head = if m > 0 {
        format!("{} {secs}", say_int(m))
    } else {
        secs
    };
    format!("{head} point {}", ONES[d as usize])
}

/// A gap the way an engineer says it: 0.31 is "plus three tenths".
fn say_gap(d: f32) -> String {
    let sign = if d < 0.0 { "minus" } else { "plus" };
    let a = d.abs();
    if a < 0.095 {
        let h = (a * 100.0).round() as u32;
        format!("{sign} {} hundredths", say_int(h.max(1)))
    } else if a < 0.95 {
        let t = (a * 10.0).round() as u32;
        format!(
            "{sign} {} {}",
            say_int(t),
            if t == 1 { "tenth" } else { "tenths" }
        )
    } else {
        format!(
            "{sign} {} point {} seconds",
            say_int(a as u32),
            ONES[((a * 10.0) as u32 % 10) as usize]
        )
    }
}

fn lap_time(t: f32) -> String {
    let m = (t / 60.0).floor();
    let s = t - 60.0 * m;
    if m > 0.0 {
        format!("{m:.0}:{s:06.3}")
    } else {
        format!("{s:.3}")
    }
}

struct Message {
    kind: &'static str,
    corner: Option<usize>,
    text: String,
    speech: String,
}

/// Everything the pit wall needs after the newest lap of `traces`.
pub struct Report {
    pub json: String,
    pub live: LiveRef,
}

/// The parts of the report that the live delta needs while the next lap runs.
#[derive(Clone, Debug, Default)]
pub struct LiveRef {
    pub layout: Layout,
    /// The best lap: its path places the kart on track, its times give the delta.
    pub best: Option<Trace>,
    pub micro: Vec<f32>,
    pub session_micro: Vec<f32>,
}

/// Builds the pit wall for `traces` in lap order; the newest lap is the one being reported.
pub fn report(traces: &[Trace], version: u64) -> Report {
    let mut o = String::with_capacity(32 * 1024);
    let _ = write!(o, "{{\"version\":{version},\"laps\":{}", traces.len());
    let Some(a) = Analysis::new(traces) else {
        o.push('}');
        return Report {
            json: o,
            live: LiveRef::default(),
        };
    };
    let traces: &[Trace] = &a.aligned;
    let last = traces.len() - 1;
    let prior = (0..last).min_by(|&x, &y| traces[x].time.total_cmp(&traces[y].time));
    let best = &traces[a.best];
    let layout = Layout::new(best);
    let micro: Vec<Vec<f32>> = traces.iter().map(|t| splits(t, &layout.micro)).collect();
    let sector: Vec<Vec<f32>> = traces.iter().map(|t| splits(t, &layout.sectors)).collect();
    let session_min = |m: &[Vec<f32>], k: usize, upto: usize| {
        m[..upto].iter().map(|v| v[k]).fold(f32::INFINITY, f32::min)
    };
    let theoretical: f32 = (0..layout.sectors.len() - 1)
        .map(|k| session_min(&sector, k, traces.len()))
        .sum();

    let lap_obj = |o: &mut String, i: usize| {
        let _ = write!(o, "{{\"lap\":{},\"time\":", traces[i].number);
        num(o, traces[i].time);
        o.push('}');
    };
    o.push_str(",\"last\":");
    lap_obj(&mut o, last);
    o.push_str(",\"best\":");
    lap_obj(&mut o, a.best);
    o.push_str(",\"reference\":");
    match prior {
        Some(r) => lap_obj(&mut o, r),
        None => o.push_str("null"),
    }
    o.push_str(",\"theoretical\":");
    num(&mut o, theoretical);
    o.push_str(",\"length_m\":");
    num(&mut o, best.length_m);
    o.push_str(",\"layout\":{\"sectors\":");
    nums(&mut o, layout.sectors.iter().copied());
    o.push_str(",\"micro\":");
    nums(&mut o, layout.micro.iter().copied());
    o.push_str(",\"micro_sector\":");
    nums(&mut o, layout.micro_sector.iter().map(|&s| s as f32));
    o.push('}');

    let colours = |m: &[Vec<f32>], i: usize| -> String {
        (0..m[i].len())
            .map(|k| {
                let earlier = (i > 0).then(|| session_min(m, k, i));
                let reference = (0..i)
                    .min_by(|&x, &y| traces[x].time.total_cmp(&traces[y].time))
                    .map(|r| m[r][k]);
                status(m[i][k], earlier, reference)
            })
            .collect()
    };
    o.push_str(",\"history\":[");
    let shown = traces.len().saturating_sub(12);
    for i in (shown..traces.len()).rev() {
        if i + 1 < traces.len() {
            o.push(',');
        }
        let _ = write!(o, "{{\"lap\":{},\"time\":", traces[i].number);
        num(&mut o, traces[i].time);
        o.push_str(",\"sectors\":");
        nums(&mut o, sector[i].iter().copied());
        let _ = write!(
            o,
            ",\"sector_status\":\"{}\",\"micro_status\":\"{}\"",
            colours(&sector, i),
            colours(&micro, i)
        );
        o.push_str(",\"micro\":");
        nums(&mut o, micro[i].iter().copied());
        o.push('}');
    }
    o.push_str("],\"session_micro\":");
    nums(
        &mut o,
        (0..layout.micro.len() - 1).map(|k| session_min(&micro, k, traces.len())),
    );
    o.push_str(",\"session_sectors\":");
    nums(
        &mut o,
        (0..layout.sectors.len() - 1).map(|k| session_min(&sector, k, traces.len())),
    );

    let r = prior.unwrap_or(last);
    o.push_str(",\"traces\":{\"pos\":");
    let step = |k: usize| k * (BINS - 1) / (TRACE_POINTS - 1);
    nums(
        &mut o,
        (0..TRACE_POINTS).map(|k| step(k) as f32 / (BINS - 1) as f32),
    );
    for (name, i) in [("last", last), ("reference", r)] {
        let t = &traces[i];
        let _ = write!(o, ",\"{name}\":{{\"speed\":");
        nums(&mut o, (0..TRACE_POINTS).map(|k| kmh(t.speed[step(k)])));
        o.push_str(",\"throttle\":");
        nums(&mut o, (0..TRACE_POINTS).map(|k| t.throttle[step(k)]));
        o.push_str(",\"brake\":");
        nums(&mut o, (0..TRACE_POINTS).map(|k| t.brake[step(k)]));
        o.push_str(",\"steer\":");
        nums(&mut o, (0..TRACE_POINTS).map(|k| t.steer[step(k)]));
        o.push_str(",\"x\":");
        nums(&mut o, (0..TRACE_POINTS).map(|k| t.x[step(k)]));
        o.push_str(",\"y\":");
        nums(&mut o, (0..TRACE_POINTS).map(|k| t.y[step(k)]));
        o.push('}');
    }
    o.push_str(",\"delta\":");
    nums(
        &mut o,
        (0..TRACE_POINTS).map(|k| traces[last].t[step(k)] - traces[r].t[step(k)]),
    );
    o.push('}');

    let mut messages: Vec<Message> = Vec::new();
    let gap = traces[last].time - traces[prior.unwrap_or(last)].time;
    let lapno = traces[last].number;
    if prior.is_some() && gap < 0.0 {
        messages.push(Message {
            kind: "best",
            corner: None,
            text: format!(
                "Lap {lapno}: {}. New best, {:+.3}.",
                lap_time(traces[last].time),
                gap
            ),
            speech: format!(
                "Lap {}. New best lap. {}. {}.",
                say_int(lapno as u32),
                capital(&say_time(traces[last].time)),
                capital(&say_gap(gap))
            ),
        });
    } else {
        messages.push(Message {
            kind: "lap",
            corner: None,
            text: format!(
                "Lap {lapno}: {}{}.",
                lap_time(traces[last].time),
                prior.map_or(String::new(), |_| format!(", {gap:+.3} to best"))
            ),
            speech: format!(
                "Lap {}. {}.{}",
                say_int(lapno as u32),
                capital(&say_time(traces[last].time)),
                prior.map_or(String::new(), |_| format!(
                    " {} to best.",
                    capital(&say_gap(gap))
                ))
            ),
        });
    }

    let clean: Vec<usize> = (0..traces.len())
        .filter(|&i| traces[i].time <= best.time * CLEAN_LAP_SHARE)
        .collect();
    let mpb = a.metres_per_bin;
    let linked: Vec<Option<f32>> = (0..a.corners.len())
        .map(|k| {
            let next = a.passes.get(k + 1)?;
            if clean.len() < PATTERN_MIN_LAPS {
                return None;
            }
            let here: Vec<f32> = clean.iter().map(|&i| a.passes[k][i].time).collect();
            let then: Vec<f32> = clean.iter().map(|&i| next[i].time).collect();
            correlation(&here, &then).filter(|&r| r < PATTERN_R)
        })
        .collect();
    let mut linked_note: Option<(usize, String, String)> = None;
    let mut corner_gaps: Vec<(usize, f32, Vec<String>)> = Vec::new();
    let mut tradeoffs: Vec<(usize, String, String)> = Vec::new();
    o.push_str(",\"turns\":[");
    for (i, u) in turns::of(best).iter().enumerate() {
        let sep = if i > 0 { "," } else { "" };
        let dir = if u.right { "right" } else { "left" };
        let _ = write!(
            o,
            "{sep}{{\"n\":{},\"dir\":\"{dir}\",\"frac\":{}}}",
            u.number, u.at
        );
    }
    o.push(']');
    o.push_str(",\"corners\":[");
    for (k, (c, p)) in a.corners.iter().zip(&a.passes).enumerate() {
        let f = argmin(&p.iter().map(|x| x.time).collect::<Vec<_>>());
        let ph: Vec<Phase> = (0..traces.len())
            .map(|i| phase(&traces[i], c, &p[i], mpb))
            .collect();
        let turn = if best.lat_g[c.apex] >= 0.0 {
            "right"
        } else {
            "left"
        };
        if k > 0 {
            o.push(',');
        }
        let _ = write!(
            o,
            "{{\"n\":{},\"from\":{},\"to\":{},\"dir\":\"{turn}\",\"frac\":",
            c.number, c.first, c.last
        );
        num(&mut o, c.apex as f32 / (BINS - 1) as f32);
        o.push_str(",\"start\":");
        num(&mut o, c.start as f32 / (BINS - 1) as f32);
        o.push_str(",\"end\":");
        num(&mut o, c.end as f32 / (BINS - 1) as f32);
        for (name, i) in [("last", last), ("reference", r), ("fastest", f)] {
            let (x, y) = (&p[i], &ph[i]);
            let _ = write!(o, ",\"{name}\":{{\"lap\":{},\"time\":", x.lap);
            num(&mut o, x.time);
            o.push_str(",\"entry\":");
            num(&mut o, y.entry);
            o.push_str(",\"exit\":");
            num(&mut o, y.exit);
            o.push_str(",\"entry_kmh\":");
            num(&mut o, y.entry_kmh);
            o.push_str(",\"min_kmh\":");
            num(&mut o, kmh(x.min_speed));
            o.push_str(",\"exit_kmh\":");
            num(&mut o, kmh(x.exit_speed));
            o.push_str(",\"brake_m\":");
            opt(&mut o, x.brake_before_m);
            o.push_str(",\"brake_max\":");
            num(&mut o, x.max_brake);
            o.push_str(",\"turn_in_m\":");
            opt(&mut o, y.turn_in_m);
            o.push_str(",\"full_m\":");
            opt(&mut o, x.throttle_after_m);
            o.push('}');
        }
        let gain = p[last].time - p[r].time;
        o.push_str(",\"gain\":");
        num(&mut o, gain);
        o.push_str(",\"to_fastest\":");
        num(&mut o, p[last].time - p[f].time);

        let why = if r != last {
            reasons(&p[last], &ph[last], &p[r], &ph[r], p[r].lap)
        } else {
            Vec::new()
        };
        corner_gaps.push((k, gain, why));

        let this_lap = r != last
            && ph[last].entry - ph[r].entry < -TRADE_MIN_S
            && (TRADE_MIN_S..TRADE_MAX_S).contains(&(ph[last].exit - ph[r].exit))
            && kmh(p[last].min_speed - p[r].min_speed) > -TRADE_APEX_KMH;
        let pattern = if clean.len() >= PATTERN_MIN_LAPS {
            let e: Vec<f32> = clean.iter().map(|&i| ph[i].entry).collect();
            let x: Vec<f32> = clean.iter().map(|&i| ph[i].exit).collect();
            correlation(&e, &x)
        } else {
            None
        };
        o.push_str(",\"linked\":");
        match linked[k] {
            Some(rv) => {
                let next = a.corners[k + 1].number;
                let text = format!(
                    "T{} and T{} are linked: time won in T{} has come back as a loss in T{} (r = {rv:.2}). Work on the pair, not T{} alone.",
                    c.number, next, c.number, next, c.number
                );
                let _ = write!(o, "{{\"next\":{next},\"r\":");
                num(&mut o, rv);
                o.push_str(",\"text\":");
                string(&mut o, &text);
                o.push('}');
                let speech = format!(
                    "Turns {} and {} are linked. Time you win in {} you give back in {}.",
                    say_int(c.number as u32),
                    say_int(next as u32),
                    say_int(c.number as u32),
                    say_int(next as u32)
                );
                if linked_note.is_none() {
                    linked_note = Some((k, text, speech));
                }
            }
            None => o.push_str("null"),
        }
        o.push_str(",\"tradeoff\":");
        if this_lap {
            let (de, dx) = (ph[last].entry - ph[r].entry, ph[last].exit - ph[r].exit);
            let text = format!(
                "T{}: you gained {:.2} s on entry but lost {:.2} s on exit. Slow in, fast out.",
                c.number, -de, dx
            );
            let speech = format!(
                "Turn {}. Faster in, but you lost it on the exit. Slow in, fast out.",
                say_int(c.number as u32)
            );
            let _ = write!(o, "{{\"kind\":\"this_lap\",\"entry\":");
            num(&mut o, de);
            o.push_str(",\"exit\":");
            num(&mut o, dx);
            o.push_str(",\"text\":");
            string(&mut o, &text);
            o.push('}');
            tradeoffs.push((k, text, speech));
        } else if let Some(rv) = pattern.filter(|&v| v < PATTERN_R) {
            let text = format!(
                "T{}: on your laps, a faster entry has meant a slower exit (r = {rv:.2}). Protect the exit.",
                c.number
            );
            let _ = write!(o, "{{\"kind\":\"pattern\",\"r\":");
            num(&mut o, rv);
            o.push_str(",\"text\":");
            string(&mut o, &text);
            o.push('}');
            let speech = format!(
                "Turn {}. A faster entry keeps costing you the exit. Protect the exit.",
                say_int(c.number as u32)
            );
            tradeoffs.push((k, text, speech));
        } else {
            o.push_str("null");
        }

        let model = &p[f];
        let mph = &ph[f];
        let how = format!(
            "Lap {}: brake {}, turn in {}, {:.0} km/h at the apex, full throttle {}, exit {:.0} km/h.",
            model.lap,
            match (model.brake_before_m, model.brake_used) {
                (Some(m), true) => format!(
                    "{m:.0} m before the apex at {:.0} %",
                    100.0 * model.max_brake
                ),
                (Some(m), false) => format!("lift {m:.0} m before the apex"),
                (None, _) => "none, flat out".into(),
            },
            mph.turn_in_m
                .map_or("–".into(), |m| format!("{m:.0} m before the apex")),
            kmh(model.min_speed),
            model
                .throttle_after_m
                .map_or("not reached".into(), |m| format!("{m:.0} m after it")),
            kmh(model.exit_speed)
        );
        o.push_str(",\"model\":");
        string(&mut o, &how);

        let vs = if f != last { f } else { r };
        let tin = turn_in_bin(&traces[last], c, &p[last]);
        let ln = line(&traces[vs], &p[vs], &traces[last], &p[last], c, tin);
        let _ = write!(
            o,
            ",\"line\":{{\"against\":{},\"turn_in\":",
            traces[vs].number
        );
        opt(&mut o, ln.turn_in);
        o.push_str(",\"apex\":");
        num(&mut o, ln.apex);
        o.push_str(",\"exit\":");
        num(&mut o, ln.exit);
        o.push_str(",\"reference\":[");
        for (i, q) in ln.reference.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            nums(&mut o, *q);
        }
        o.push_str("],\"last\":[");
        for (i, q) in ln.other.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            nums(&mut o, *q);
        }
        o.push_str("]}");

        let mut advice = if f != last {
            reasons(&p[last], &ph[last], &p[f], &ph[f], p[f].lap)
        } else {
            Vec::new()
        };
        if vs != last {
            let side = |v: f32, what: &str| {
                if v > LINE_M {
                    Some(format!(
                        "{what} {v:.1} m tighter than lap {}",
                        traces[vs].number
                    ))
                } else if v < -LINE_M {
                    Some(format!(
                        "{what} {:.1} m wider than lap {}",
                        -v, traces[vs].number
                    ))
                } else {
                    None
                }
            };
            advice.extend(ln.turn_in.and_then(|v| side(v, "turn-in")));
            advice.extend(side(ln.apex, "apex"));
            advice.extend(side(ln.exit, "exit"));
        }
        o.push_str(",\"advice\":[");
        for (i, s) in advice.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            string(&mut o, s);
        }
        o.push_str("]}");
    }
    o.push(']');

    if prior.is_some() {
        let worst = corner_gaps
            .iter()
            .filter(|g| g.1 > NOISE_S * 2.0)
            .max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((k, g, why)) = worst {
            let reason = why
                .first()
                .cloned()
                .unwrap_or_else(|| "same inputs, look at the line".into());
            messages.push(Message {
                kind: "loss",
                corner: Some(a.corners[*k].number),
                text: format!(
                    "T{}: lost {g:.2} s. {}.",
                    a.corners[*k].number,
                    capital(&reason)
                ),
                speech: format!(
                    "Turn {}. Lost {}. {}.",
                    say_int(a.corners[*k].number as u32),
                    say_gap(*g).trim_start_matches("plus "),
                    spoken(&reason)
                ),
            });
        }
        let bestc = corner_gaps
            .iter()
            .filter(|g| g.1 < -NOISE_S * 2.0)
            .min_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((k, g, _)) = bestc {
            let (c, p) = (&a.corners[*k], &a.passes[*k]);
            let worked = reasons(
                &p[r],
                &phase(&traces[r], c, &p[r], mpb),
                &p[last],
                &phase(&traces[last], c, &p[last], mpb),
                traces[last].number,
            )
            .first()
            .and_then(|s| past(s));
            let detail = worked.as_ref().map_or(String::new(), |w| {
                format!(": {w} than on lap {}", traces[r].number)
            });
            messages.push(Message {
                kind: "gain",
                corner: Some(a.corners[*k].number),
                text: format!("T{}: gained {:.2} s{detail}.", a.corners[*k].number, -g),
                speech: format!(
                    "Good turn {}. Gained {}.{}",
                    say_int(a.corners[*k].number as u32),
                    say_gap(-*g).trim_start_matches("plus "),
                    worked.map_or(String::new(), |w| format!(" {}.", capital(&w)))
                ),
            });
        }
    }
    if let Some((k, text, speech)) = tradeoffs.into_iter().next().or(linked_note) {
        messages.push(Message {
            kind: "tradeoff",
            corner: Some(a.corners[k].number),
            text,
            speech,
        });
    }
    if traces.len() >= 3 {
        let hand = best.time - theoretical;
        messages.push(Message {
            kind: "info",
            corner: None,
            text: format!(
                "Theoretical best {}: {hand:.2} s in hand.",
                lap_time(theoretical)
            ),
            speech: format!(
                "Theoretical {}. {} in hand.",
                say_time(theoretical),
                capital(say_gap(hand).trim_start_matches("plus "))
            ),
        });
    }
    o.push_str(",\"radio\":[");
    for (i, m) in messages.iter().take(MAX_MESSAGES).enumerate() {
        if i > 0 {
            o.push(',');
        }
        let _ = write!(o, "{{\"kind\":\"{}\",\"corner\":", m.kind);
        match m.corner {
            Some(c) => {
                let _ = write!(o, "{c}");
            }
            None => o.push_str("null"),
        }
        o.push_str(",\"text\":");
        string(&mut o, &m.text);
        o.push_str(",\"speech\":");
        string(&mut o, &m.speech);
        o.push('}');
    }
    o.push_str("]}");

    Report {
        json: o,
        live: LiveRef {
            layout: layout.clone(),
            best: Some(best.clone()),
            micro: micro[a.best].clone(),
            session_micro: (0..layout.micro.len() - 1)
                .map(|k| session_min(&micro, k, traces.len()))
                .collect(),
        },
    }
}

/// A phrase of `reasons` told as what the lap did: "brake later: ..." becomes "you braked later".
fn past(reason: &str) -> Option<String> {
    let head = reason.split(':').next()?;
    let done = [
        ("brake later", "you braked later"),
        ("brake earlier", "you braked earlier"),
        ("brake less hard", "you braked less hard"),
        ("carry more speed", "you carried more speed"),
        ("slow in, fast out", "you slowed more and left faster"),
        ("turn in later", "you turned in later"),
        ("turn in earlier", "you turned in earlier"),
        ("full throttle sooner", "you went to full throttle sooner"),
        ("get to full throttle", "you reached full throttle"),
        ("exit faster", "you left the corner faster"),
    ];
    done.iter()
        .find(|(k, _)| *k == head)
        .map(|(_, v)| (*v).to_string())
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The reason as speech: no unit symbols, no lap-number clutter after the colon.
fn spoken(reason: &str) -> String {
    capital(reason.split(':').next().unwrap_or(reason))
}

/// The live delta to the best lap and the microsector colours of the lap in progress.
#[derive(Default)]
pub struct Live {
    reference: LiveRef,
    lap: Option<u16>,
    x: f32,
    y: f32,
    bin: f32,
    world_v: (f32, f32),
    prev: Option<f32>,
    next: usize,
    started: f32,
    colours: String,
    delta: Option<f32>,
}

impl Live {
    /// A new reference after a completed lap; the lap in progress keeps its colours.
    pub fn rearm(&mut self, reference: LiveRef) {
        self.reference = reference;
    }

    pub fn reset(&mut self) {
        *self = Self {
            reference: std::mem::take(&mut self.reference),
            ..Self::default()
        };
    }

    /// Keeps the newest world velocity; packets can carry motion without a dashboard.
    pub fn motion(&mut self, m: &Motion) {
        if m.world_vx.is_finite() && m.world_vy.is_finite() {
            self.world_v = (m.world_vx, m.world_vy);
        }
    }

    pub fn update(&mut self, d: &Dash) {
        if self.lap != Some(d.lap_count) {
            *self = Self {
                reference: std::mem::take(&mut self.reference),
                world_v: self.world_v,
                lap: Some(d.lap_count),
                ..Self::default()
            };
        }
        if let Some(t) = self.prev {
            let dt = (d.current_lap - t).clamp(0.0, 0.5);
            self.x += self.world_v.0 * dt;
            self.y += self.world_v.1 * dt;
        }
        self.prev = Some(d.current_lap);
        let Some(best) = &self.reference.best else {
            return;
        };
        let j = nearest_from(best, self.x, self.y, self.bin as usize);
        self.bin = self.bin.max(refine(best, self.x, self.y, j));
        let last = (BINS - 1) as f32;
        let f = self.bin / last;
        let i = (self.bin.floor() as usize).min(BINS - 2);
        let at = best.t[i] + (self.bin - i as f32) * (best.t[i + 1] - best.t[i]);
        self.delta = Some(d.current_lap - at);
        let r = &self.reference;
        let bounds = &r.layout.micro;
        while self.next + 1 < bounds.len() - 1 && f >= bounds[self.next + 1] {
            let k = self.next;
            let v = d.current_lap - self.started;
            self.colours.push(status(
                v,
                r.session_micro.get(k).copied(),
                r.micro.get(k).copied(),
            ));
            self.started = d.current_lap;
            self.next += 1;
        }
    }

    /// `"pit":{...}` for the live stream: delta to the best lap, the lap time it predicts, the
    /// microsector colours so far and the number of microsectors.
    pub fn json(&self, out: &mut String) {
        out.push_str("{\"delta\":");
        opt(out, self.delta);
        out.push_str(",\"predicted\":");
        let best = self.reference.best.as_ref().map(|b| b.time);
        opt(out, self.delta.zip(best).map(|(d, b)| b + d));
        let _ = write!(
            out,
            ",\"micro\":\"{}\",\"n\":{}}}",
            self.colours,
            self.reference.layout.micro.len().saturating_sub(1)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{frame, laps, rawlog};

    fn traces() -> Vec<Trace> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/genk-2026-12-20-best-63.884.kkraw.gz");
        let frames = rawlog::read_all(&path)
            .unwrap()
            .iter()
            .filter_map(|p| frame::decode(&p.bytes))
            .collect::<Vec<_>>();
        laps::split(laps::samples(frames))
            .iter()
            .filter_map(Trace::from_lap)
            .collect()
    }

    #[test]
    fn the_pit_wall_on_a_real_session() {
        let t = traces();
        let r = report(&t, 1);
        let j: serde_json::Value = serde_json::from_str(&r.json).expect(&r.json);
        assert_eq!(
            j["layout"]["sectors"].as_array().unwrap().len(),
            4,
            "three game sectors"
        );
        let micro = j["layout"]["micro"].as_array().unwrap().len() - 1;
        assert!((35..50).contains(&micro), "{micro} microsectors");
        let theoretical = j["theoretical"].as_f64().unwrap();
        assert!(theoretical <= 63.884 && theoretical > 62.5, "{theoretical}");
        let h = &j["history"][0];
        assert_eq!(h["lap"], 7);
        assert_eq!(h["micro_status"].as_str().unwrap().len(), micro);
        let sectors: f64 = h["sectors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .sum();
        assert!((sectors - 63.884).abs() < 0.01, "{sectors}");
        let numbers = |key: &str| -> Vec<u64> {
            let c = j["corners"].as_array().unwrap();
            c.iter().map(|c| c[key].as_u64().unwrap()).collect()
        };
        assert_eq!(numbers("n"), [1, 5, 6, 10, 11, 13]);
        assert_eq!(numbers("from"), [1, 5, 6, 9, 11, 13]);
        assert_eq!(numbers("to"), [4, 5, 8, 10, 12, 13]);
        assert_eq!(j["turns"].as_array().unwrap().len(), 13);
        assert!(j["radio"].as_array().unwrap().len() >= 2);
        assert!(
            j["radio"][0]["speech"]
                .as_str()
                .unwrap()
                .contains("One oh three point nine")
        );
    }

    #[test]
    fn every_lap_at_genk_is_recognised() {
        for t in traces() {
            assert_eq!(turns::of(&t).len(), 13, "lap {}", t.number);
        }
    }

    #[test]
    fn the_line_of_a_lap_against_itself_is_zero() {
        let t = traces();
        let a = Analysis::new(&t).unwrap();
        let (c, p) = (&a.corners[0], &a.passes[0][a.best]);
        let tin = turn_in_bin(&t[a.best], c, p);
        let l = line(&t[a.best], p, &t[a.best], p, c, tin);
        assert!(
            l.apex.abs() < 0.01 && l.exit.abs() < 0.01,
            "{} {}",
            l.apex,
            l.exit
        );
    }

    #[test]
    fn the_live_delta_follows_the_lap_time_gap() {
        let t = traces();
        let r = report(&t, 1);
        let mut live = Live::default();
        live.rearm(r.live);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/genk-2026-12-20-best-63.884.kkraw.gz");
        let (mut on_best, mut end_of_6) = (0.0f32, None);
        for p in rawlog::read_all(&path).unwrap() {
            let Some(f) = frame::decode(&p.bytes) else {
                continue;
            };
            if let Some(m) = &f.motion {
                live.motion(m);
            }
            if let Some(d) = &f.dash {
                live.update(d);
                if d.lap_count == 7 && d.current_lap > 5.0 && d.current_lap < 60.0 {
                    on_best = on_best.max(live.delta.unwrap().abs());
                }
                if d.lap_count == 6 && d.current_lap > 62.0 {
                    end_of_6 = live.delta;
                }
            }
        }
        assert!(
            on_best < 0.2,
            "delta drifts {on_best} on the best lap itself"
        );
        let gap = 64.636 - 63.884;
        let d = end_of_6.unwrap();
        assert!(
            (d - gap).abs() < 0.3,
            "lap 6 ends {d} behind, its time says {gap}"
        );
    }

    #[test]
    fn engineers_say_times_and_gaps() {
        assert_eq!(say_time(64.236), "one oh four point two");
        assert_eq!(say_time(73.96), "one fourteen point zero");
        assert_eq!(say_gap(0.31), "plus three tenths");
        assert_eq!(say_gap(-0.04), "minus four hundredths");
        assert_eq!(say_gap(1.26), "plus one point two seconds");
    }
}
