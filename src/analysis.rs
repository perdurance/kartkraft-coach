//! Compares laps by position on track and writes a coaching report in Markdown.

use crate::laps::Lap;
use crate::turns;
use std::fmt::Write;

pub const BINS: usize = 500;
const G: f32 = 9.81;
const BRAKE_ON: f32 = 0.1;
const LIFT_BELOW: f32 = 0.5;
const THROTTLE_FULL: f32 = 0.9;
const MIN_CORNER_DROP: f32 = 2.0;
const G_SMOOTH_BINS: usize = 2;

/// A lap resampled onto `BINS` equal steps of track position.
#[derive(Clone, Debug)]
pub struct Trace {
    pub number: u16,
    pub time: f32,
    pub length_m: f32,
    pub t: Vec<f32>,
    pub speed: Vec<f32>,
    pub throttle: Vec<f32>,
    pub brake: Vec<f32>,
    /// Degrees, as the game sends it.
    pub steer: Vec<f32>,
    pub lat_g: Vec<f32>,
    pub lon_g: Vec<f32>,
    pub slip_front: Vec<f32>,
    pub slip_rear: Vec<f32>,
    pub off_track: Vec<bool>,
    /// Share of the lap, 0 to 1, where the game's sector number goes up: the sector lines.
    pub sectors: Vec<f32>,
    /// Metres from the start line, integrated from the game's world velocity.
    pub x: Vec<f32>,
    pub y: Vec<f32>,
}

/// Fraction of lap for each sample: the game's track position if present, else distance.
fn positions(lap: &Lap) -> (Vec<f32>, f32) {
    let mut dist = vec![0.0f32; lap.samples.len()];
    for i in 1..lap.samples.len() {
        let (a, b) = (&lap.samples[i - 1].dash, &lap.samples[i].dash);
        let dt = (b.current_lap - a.current_lap).max(0.0);
        dist[i] = dist[i - 1] + 0.5 * (a.speed + b.speed) * dt;
    }
    let length = dist.last().copied().unwrap_or(0.0).max(1.0);
    let from_game: Option<Vec<f32>> = lap.samples.iter().map(|s| s.track_pos).collect();
    let mut pos = match from_game {
        Some(p) => {
            let early = p.len() / 10;
            // The first packets of a lap can still report ~0.99 from before the line.
            p.iter()
                .enumerate()
                .map(|(i, &x)| if i < early && x > 0.5 { x - 1.0 } else { x })
                .collect()
        }
        None => dist.iter().map(|d| d / length).collect::<Vec<_>>(),
    };
    for i in 1..pos.len() {
        pos[i] = pos[i].max(pos[i - 1]);
    }
    (pos, length)
}

/// Position of each sample in metres from the lap's first sample, from world velocity.
fn path(lap: &Lap) -> (Vec<f32>, Vec<f32>) {
    let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
    let (mut x, mut y) = (
        vec![0.0f32; lap.samples.len()],
        vec![0.0f32; lap.samples.len()],
    );
    for i in 1..lap.samples.len() {
        let (a, b) = (&lap.samples[i - 1], &lap.samples[i]);
        let dt = (b.dash.current_lap - a.dash.current_lap).max(0.0);
        x[i] = x[i - 1] + 0.5 * (finite(a.motion.world_vx) + finite(b.motion.world_vx)) * dt;
        y[i] = y[i - 1] + 0.5 * (finite(a.motion.world_vy) + finite(b.motion.world_vy)) * dt;
    }
    (x, y)
}

fn resample(x: &[f32], y: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(BINS);
    let mut j = 0;
    for k in 0..BINS {
        let target = k as f32 / (BINS - 1) as f32;
        while j + 1 < x.len() && x[j + 1] < target {
            j += 1;
        }
        let v = if j + 1 >= x.len() || target <= x[j] {
            y[j.min(y.len() - 1)]
        } else {
            let span = x[j + 1] - x[j];
            let w = if span > 0.0 {
                (target - x[j]) / span
            } else {
                0.0
            };
            y[j] + w * (y[j + 1] - y[j])
        };
        out.push(v);
    }
    out
}

fn mean_abs_slip(wheels: &[crate::frame::Wheel], idx: [usize; 2]) -> f32 {
    let vals: Vec<f32> = idx
        .iter()
        .filter_map(|&i| wheels.get(i))
        .map(|w| w.slip_angle.abs())
        .collect();
    if vals.is_empty() {
        0.0
    } else {
        vals.iter().sum::<f32>() / vals.len() as f32
    }
}

impl Trace {
    pub fn from_lap(lap: &Lap) -> Option<Self> {
        if lap.samples.len() < 20 {
            return None;
        }
        let (x, length_m) = positions(lap);
        let (px, py) = path(lap);
        let col = |f: &dyn Fn(&crate::laps::Sample) -> f32| {
            resample(&x, &lap.samples.iter().map(f).collect::<Vec<_>>())
        };
        Some(Self {
            number: lap.number,
            time: lap.time,
            length_m,
            t: col(&|s| s.dash.current_lap),
            speed: col(&|s| s.dash.speed),
            throttle: col(&|s| s.dash.throttle),
            brake: col(&|s| s.dash.brake),
            steer: col(&|s| s.dash.steer),
            lat_g: col(&|s| s.motion.accel_y / G),
            lon_g: col(&|s| s.motion.accel_x / G),
            // Wheels run clockwise from rear left, so 1 and 2 are the fronts.
            slip_front: col(&|s| mean_abs_slip(&s.motion.wheels, [1, 2])),
            slip_rear: col(&|s| mean_abs_slip(&s.motion.wheels, [0, 3])),
            off_track: col(&|s| {
                if s.motion
                    .wheels
                    .iter()
                    .filter(|w| w.surface.is_off_track())
                    .count()
                    >= 2
                {
                    1.0
                } else {
                    0.0
                }
            })
            .into_iter()
            .map(|v| v > 0.5)
            .collect(),
            sectors: lap
                .samples
                .windows(2)
                .zip(&x[1..])
                .filter(|(w, _)| w[1].dash.sector > w[0].dash.sector && w[0].dash.sector > 0)
                .map(|(_, &f)| f)
                .collect(),
            x: resample(&x, &px),
            y: resample(&x, &py),
        })
    }

    /// This lap resampled at the places on track of `reference`'s bins, matched by the nearest
    /// point of `reference`'s path. Lap distance differs by up to 2 % between laps, because each
    /// lap takes its own line, so equal shares of two laps are not the same place on track.
    /// `x` and `y` are shifted onto `reference`'s path, so lines compare directly.
    pub fn on(&self, reference: &Trace) -> Trace {
        let (dx, dy) = align(reference, self);
        let last = (BINS - 1) as f32;
        let mut map = vec![0.0f32; BINS];
        let mut prev = 0.0f32;
        for i in 1..BINS {
            let j = nearest_from(reference, self.x[i] + dx, self.y[i] + dy, prev as usize);
            prev = prev.max(refine(reference, self.x[i] + dx, self.y[i] + dy, j));
            map[i] = prev;
        }
        map[BINS - 1] = last;
        let mut cols: [Vec<f32>; 11] = Default::default();
        let src: [&[f32]; 11] = [
            &self.t,
            &self.speed,
            &self.throttle,
            &self.brake,
            &self.steer,
            &self.lat_g,
            &self.lon_g,
            &self.slip_front,
            &self.slip_rear,
            &self.x,
            &self.y,
        ];
        let off: Vec<f32> = self.off_track.iter().map(|&o| o as u8 as f32).collect();
        let mut off_out = Vec::with_capacity(BINS);
        let mut i = 0;
        for k in 0..BINS {
            let target = k as f32;
            while i + 2 < BINS && map[i + 1] < target {
                i += 1;
            }
            let span = map[i + 1] - map[i];
            let w = if span > 0.0 {
                ((target - map[i]) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            for (out, v) in cols.iter_mut().zip(src) {
                out.push(v[i] + w * (v[i + 1] - v[i]));
            }
            off_out.push(off[i].max(off[i + 1]) > 0.5);
        }
        let [
            t,
            speed,
            throttle,
            brake,
            steer,
            lat_g,
            lon_g,
            slip_front,
            slip_rear,
            x,
            y,
        ] = cols;
        let at = |f: f32| {
            let b = f * last;
            let i = (b.floor() as usize).min(BINS - 2);
            (map[i] + (b - i as f32) * (map[i + 1] - map[i])) / last
        };
        Trace {
            number: self.number,
            time: self.time,
            length_m: self.length_m,
            t,
            speed,
            throttle,
            brake,
            steer,
            lat_g,
            lon_g,
            slip_front,
            slip_rear,
            off_track: off_out,
            sectors: self.sectors.iter().map(|&f| at(f)).collect(),
            x: x.into_iter().map(|v| v + dx).collect(),
            y: y.into_iter().map(|v| v + dy).collect(),
        }
    }

    /// Combined g averaged over 5 bins (about 12 m), so one-frame kerb spikes do not count as grip.
    pub fn smooth_g(&self) -> Vec<f32> {
        let g: Vec<f32> = (0..self.lat_g.len())
            .map(|i| self.lat_g[i].hypot(self.lon_g[i]))
            .collect();
        smooth(&g, G_SMOOTH_BINS)
    }
}

/// Shift that lays `other`'s path over `reference`'s, by nearest points: the paths start at
/// slightly different places on the line, and the shift removes that and most of the drift.
fn align(reference: &Trace, other: &Trace) -> (f32, f32) {
    let (mut dx, mut dy) = (0.0, 0.0);
    for _ in 0..3 {
        let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
        let mut j = 0;
        for i in (0..BINS).step_by(4) {
            let (px, py) = (other.x[i] + dx, other.y[i] + dy);
            j = nearest_from(reference, px, py, j);
            sx += reference.x[j] - px;
            sy += reference.y[j] - py;
            n += 1.0;
        }
        dx += sx / n;
        dy += sy / n;
    }
    (dx, dy)
}

/// The reference bin nearest to a point, searched a little back and further ahead of `from`.
pub fn nearest_from(r: &Trace, px: f32, py: f32, from: usize) -> usize {
    let (a, b) = (from.saturating_sub(8), (from + 41).min(BINS));
    (a..b)
        .min_by(|&i, &j| {
            let di = (r.x[i] - px).hypot(r.y[i] - py);
            let dj = (r.x[j] - px).hypot(r.y[j] - py);
            di.total_cmp(&dj)
        })
        .unwrap_or(from.min(BINS - 1))
}

/// Bin `j` plus the share of the way to the next bin where the point projects.
pub fn refine(r: &Trace, px: f32, py: f32, j: usize) -> f32 {
    let j = j.min(BINS - 2);
    let (sx, sy) = (r.x[j + 1] - r.x[j], r.y[j + 1] - r.y[j]);
    let len2 = sx * sx + sy * sy;
    if len2 <= 0.0 {
        return j as f32;
    }
    j as f32 + (((px - r.x[j]) * sx + (py - r.y[j]) * sy) / len2).clamp(0.0, 1.0)
}

pub fn smooth(v: &[f32], half: usize) -> Vec<f32> {
    (0..v.len())
        .map(|i| {
            let (a, b) = (i.saturating_sub(half), (i + half + 1).min(v.len()));
            v[a..b].iter().sum::<f32>() / (b - a) as f32
        })
        .collect()
}

fn argmax(v: &[f32], a: usize, b: usize) -> usize {
    (a..b).max_by(|&i, &j| v[i].total_cmp(&v[j])).unwrap_or(a)
}

fn argmin(v: &[f32], a: usize, b: usize) -> usize {
    (a..b).min_by(|&i, &j| v[i].total_cmp(&v[j])).unwrap_or(a)
}

/// A corner on the reference lap: its slowest point and the track span it owns.
///
/// Spans run from one speed peak to the next, so the spans cover the whole lap.
#[derive(Clone, Debug)]
pub struct Corner {
    /// The circuit's turn number at the apex, or a plain count on an unknown circuit.
    pub number: usize,
    /// First and last turn in the span, which also holds flat-out turns with no speed minimum.
    pub first: usize,
    pub last: usize,
    pub apex: usize,
    pub start: usize,
    pub end: usize,
}

/// Finds corners as speed minima at least `MIN_CORNER_DROP` m/s below the peaks on both sides.
pub fn corners(reference: &Trace) -> Vec<Corner> {
    let v = smooth(&reference.speed, 3);
    let window = BINS / 25;
    let mut apexes: Vec<usize> = Vec::new();
    for i in 1..BINS - 1 {
        let (a, b) = (i.saturating_sub(window), (i + window + 1).min(BINS));
        if argmin(&v, a, b) != i {
            continue;
        }
        let before = v[..i].iter().copied().fold(f32::MIN, f32::max);
        let after = v[i + 1..].iter().copied().fold(f32::MIN, f32::max);
        if before - v[i] >= MIN_CORNER_DROP && after - v[i] >= MIN_CORNER_DROP {
            apexes.push(i);
        }
    }
    let mut merged: Vec<usize> = Vec::new();
    for a in apexes {
        match merged.last() {
            Some(&p) if v[argmax(&v, p, a + 1)] - v[p].max(v[a]) < MIN_CORNER_DROP => {
                if v[a] < v[p] {
                    *merged.last_mut().unwrap() = a;
                }
            }
            _ => merged.push(a),
        }
    }
    let mut bounds = vec![0];
    for w in merged.windows(2) {
        bounds.push(argmax(&v, w[0], w[1]));
    }
    bounds.push(BINS - 1);
    merged
        .iter()
        .enumerate()
        .map(|(k, &apex)| Corner {
            number: k + 1,
            first: k + 1,
            last: k + 1,
            apex,
            start: bounds[k],
            end: bounds[k + 1],
        })
        .collect()
}

/// What one lap did in one corner.
#[derive(Clone, Debug)]
pub struct Pass {
    pub lap: u16,
    /// Bin of the slowest point.
    pub apex: usize,
    pub time: f32,
    pub min_speed: f32,
    /// Metres before the apex where the brake (or a lift) started; `None` = flat out.
    pub brake_before_m: Option<f32>,
    pub brake_used: bool,
    /// Highest brake pedal from 0 to 1 between the corner start and the apex.
    pub max_brake: f32,
    /// Metres after the apex to full throttle.
    pub throttle_after_m: Option<f32>,
    pub peak_g: f32,
    /// m/s at the end of the corner span, where the next straight starts.
    pub exit_speed: f32,
    pub slip_front: f32,
    pub slip_rear: f32,
    pub off_track: bool,
}

fn pass(trace: &Trace, smooth_g: &[f32], c: &Corner, metres_per_bin: f32) -> Pass {
    let apex = argmin(&trace.speed, c.start, c.end + 1);
    let brake = (c.start..=apex).find(|&i| trace.brake[i] > BRAKE_ON);
    let lift = (c.start..=apex).find(|&i| trace.throttle[i] < LIFT_BELOW);
    let entry = brake.or(lift);
    let exit = (apex..=c.end).find(|&i| trace.throttle[i] >= THROTTLE_FULL);
    let near = |v: &[f32]| {
        let (a, b) = (
            apex.saturating_sub(5).max(c.start),
            (apex + 6).min(c.end + 1),
        );
        v[a..b].iter().sum::<f32>() / (b - a) as f32
    };
    Pass {
        lap: trace.number,
        apex,
        time: trace.t[c.end] - trace.t[c.start],
        min_speed: trace.speed[apex],
        brake_before_m: entry.map(|i| (apex - i) as f32 * metres_per_bin),
        brake_used: brake.is_some(),
        max_brake: trace.brake[c.start..=apex]
            .iter()
            .copied()
            .fold(0.0, f32::max),
        throttle_after_m: exit.map(|i| (i - apex) as f32 * metres_per_bin),
        peak_g: smooth_g[c.start..=c.end]
            .iter()
            .copied()
            .fold(0.0, f32::max),
        exit_speed: trace.speed[c.end],
        slip_front: near(&trace.slip_front),
        slip_rear: near(&trace.slip_rear),
        off_track: trace.off_track[c.start..=c.end].iter().any(|&o| o),
    }
}

fn kmh(ms: f32) -> f32 {
    ms * 3.6
}

fn fmt_m(v: Option<f32>) -> String {
    v.map_or("—".into(), |m| format!("{m:.0} m"))
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    if v.is_empty() { 0.0 } else { v[v.len() / 2] }
}

/// The corners of the best lap and every lap's pass through each of them.
///
/// `passes[corner][lap]` follows the order of `traces`; laps are found by index, not by
/// number, because the game can restart its lap counter inside one session.
pub struct Analysis {
    pub best: usize,
    /// Every lap resampled at the best lap's places on track; see `Trace::on`.
    pub aligned: Vec<Trace>,
    pub metres_per_bin: f32,
    pub corners: Vec<Corner>,
    pub passes: Vec<Vec<Pass>>,
}

impl Analysis {
    /// `None` when there is no lap to compare.
    pub fn new(traces: &[Trace]) -> Option<Self> {
        let best = (0..traces.len()).min_by(|&a, &b| traces[a].time.total_cmp(&traces[b].time))?;
        let metres_per_bin = traces[best].length_m / (BINS - 1) as f32;
        let mut corners = corners(&traces[best]);
        turns::number(&traces[best], &mut corners);
        let aligned: Vec<Trace> = traces
            .iter()
            .enumerate()
            .map(|(i, t)| {
                if i == best {
                    t.clone()
                } else {
                    t.on(&traces[best])
                }
            })
            .collect();
        let g: Vec<Vec<f32>> = aligned.iter().map(Trace::smooth_g).collect();
        let passes = corners
            .iter()
            .map(|c| {
                aligned
                    .iter()
                    .zip(&g)
                    .map(|(t, g)| pass(t, g, c, metres_per_bin))
                    .collect()
            })
            .collect();
        Some(Self {
            best,
            aligned,
            metres_per_bin,
            corners,
            passes,
        })
    }

    /// Best lap time minus the sum of the fastest pass through each corner.
    pub fn ideal_gain(&self) -> f32 {
        self.passes
            .iter()
            .map(|p| p[self.best].time - p.iter().map(|x| x.time).fold(f32::MAX, f32::min))
            .sum()
    }
}

/// Builds the Markdown coaching report for one session.
pub fn report(laps: &[Lap], track: Option<&str>) -> String {
    let mut out = String::new();
    let traces: Vec<Trace> = laps.iter().filter_map(Trace::from_lap).collect();
    let _ = writeln!(out, "# KartKraft session report\n");
    if let Some(name) = track {
        let _ = writeln!(out, "Session: **{name}**\n");
    }
    let Some(a) = Analysis::new(&traces) else {
        let _ = writeln!(
            out,
            "No complete laps found. Drive at least two full laps after the first line."
        );
        return out;
    };
    let best = &traces[a.best];
    let (metres_per_bin, corners, passes) = (a.metres_per_bin, &a.corners, &a.passes);

    let _ = writeln!(
        out,
        "## Laps\n\n| Lap | Time | Gap to best | Off track |\n|---:|---:|---:|:---|"
    );
    for t in &traces {
        let off = t.off_track.iter().any(|&o| o);
        let _ = writeln!(
            out,
            "| {} | {:.3} s | +{:.3} s | {} |",
            t.number,
            t.time,
            t.time - best.time,
            if off { "yes" } else { "" }
        );
    }

    let gain = a.ideal_gain();
    let ideal_sum_ok = !passes.is_empty() && traces.len() > 1;
    let _ = writeln!(
        out,
        "\nBest lap: **{:.3} s** (lap {}). Lap length: about {:.0} m.",
        best.time, best.number, best.length_m
    );
    if ideal_sum_ok {
        let _ = writeln!(
            out,
            "Ideal lap (your best time in each corner, added together): **{:.3} s**, {:.3} s faster than your best lap.",
            best.time - gain,
            gain
        );
    }

    let _ = writeln!(
        out,
        "\n## Corners on your best lap\n\nA corner runs from one speed peak to the next. \"Brake point\" is where you braked or lifted, in metres before the slowest point.\n\n| # | At | Min speed | Brake point | Full throttle | Peak g |\n|---:|---:|---:|---:|---:|---:|"
    );
    for (c, p) in corners.iter().zip(passes) {
        let b = &p[a.best];
        let brake = match (b.brake_before_m, b.brake_used) {
            (Some(m), true) => format!("brake {m:.0} m"),
            (Some(m), false) => format!("lift {m:.0} m"),
            (None, _) => "flat".into(),
        };
        let _ = writeln!(
            out,
            "| {} | {:.0} m | {:.0} km/h | {} | {} after | {:.2} |",
            c.number,
            c.apex as f32 * metres_per_bin,
            kmh(b.min_speed),
            brake,
            fmt_m(b.throttle_after_m),
            b.peak_g
        );
    }

    if traces.len() > 1 {
        coaching(&mut out, &a);
        limits(&mut out, &a);
    } else {
        let _ = writeln!(out, "\nDrive more laps to compare corners between laps.");
    }
    out
}

fn mean(v: &[f32]) -> f32 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f32>() / v.len() as f32
    }
}

fn coaching(out: &mut String, a: &Analysis) {
    let passes = &a.passes;
    let mut losses: Vec<(usize, f32)> = passes
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let times: Vec<f32> = p.iter().map(|x| x.time).collect();
            (
                k,
                mean(&times) - times.iter().copied().fold(f32::MAX, f32::min),
            )
        })
        .collect();
    losses.sort_by(|a, b| b.1.total_cmp(&a.1));
    let _ = writeln!(
        out,
        "\n## Where you lose time\n\nFor each corner: your average time against your fastest time there. The three corners with the biggest gap, with your fastest and slowest pass side by side:\n"
    );
    for &(k, loss) in losses.iter().take(3) {
        let p = &passes[k];
        let fastest = p.iter().min_by(|a, b| a.time.total_cmp(&b.time)).unwrap();
        let slowest = p.iter().max_by(|a, b| a.time.total_cmp(&b.time)).unwrap();
        let _ = writeln!(
            out,
            "### Corner {} — {:.3} s per lap to gain on average\n\n| | Fastest pass (lap {}) | Slowest pass (lap {}) |\n|---|---:|---:|",
            a.corners[k].number, loss, fastest.lap, slowest.lap
        );
        let _ = writeln!(
            out,
            "| Time in corner | {:.3} s | {:.3} s |",
            fastest.time, slowest.time
        );
        let _ = writeln!(
            out,
            "| Minimum speed | {:.0} km/h | {:.0} km/h |",
            kmh(fastest.min_speed),
            kmh(slowest.min_speed)
        );
        let _ = writeln!(
            out,
            "| Brake or lift, before apex | {} | {} |",
            fmt_m(fastest.brake_before_m),
            fmt_m(slowest.brake_before_m)
        );
        let _ = writeln!(
            out,
            "| Full throttle, after apex | {} | {} |\n",
            fmt_m(fastest.throttle_after_m),
            fmt_m(slowest.throttle_after_m)
        );
    }
}

fn limits(out: &mut String, a: &Analysis) {
    let passes = &a.passes;
    let _ = writeln!(
        out,
        "## How close to the limit\n\nGrip used: your median peak g in the corner, averaged over about 12 m so that kerb bumps do not count, as a percentage of the highest peak g you reached there in any lap. Under about 90 % means grip is left unused. Slip angles are in degrees, front and rear axle, near the apex. Rear much higher than front means oversteer; front higher means understeer.\n\n| # | Grip used | Best peak g | Slip front | Slip rear | Laps off track |\n|---:|---:|---:|---:|---:|---:|"
    );
    for (k, p) in passes.iter().enumerate() {
        let best_g = p.iter().map(|x| x.peak_g).fold(0.0, f32::max);
        let typical_g = median(p.iter().map(|x| x.peak_g).collect());
        let used = if best_g > 0.0 {
            100.0 * typical_g / best_g
        } else {
            0.0
        };
        let _ = writeln!(
            out,
            "| {} | {:.0} % | {:.2} | {:.1}° | {:.1}° | {} |",
            a.corners[k].number,
            used,
            best_g,
            median(p.iter().map(|x| x.slip_front).collect()),
            median(p.iter().map(|x| x.slip_rear).collect()),
            p.iter().filter(|x| x.off_track).count()
        );
    }
    let _ = writeln!(
        out,
        "\nThe limit here is the best you did in this session, not the true limit of the kart. A corner where you are at 100 % on every lap and never go off track is the place to try a little more speed."
    );
}

/// Writes the resampled laps as CSV, one row per lap and track position.
pub fn csv(laps: &[Lap]) -> String {
    let mut out = String::from(
        "lap,pos,t,speed_kmh,throttle,brake,lat_g,lon_g,slip_front,slip_rear,off_track\n",
    );
    for t in laps.iter().filter_map(Trace::from_lap) {
        for i in 0..BINS {
            let _ = writeln!(
                out,
                "{},{:.4},{:.3},{:.1},{:.2},{:.2},{:.3},{:.3},{:.2},{:.2},{}",
                t.number,
                i as f32 / (BINS - 1) as f32,
                t.t[i],
                kmh(t.speed[i]),
                t.throttle[i],
                t.brake[i],
                t.lat_g[i],
                t.lon_g[i],
                t.slip_front[i],
                t.slip_rear[i],
                t.off_track[i] as u8
            );
        }
    }
    out
}
