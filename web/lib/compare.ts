import { finite } from "./telemetry";
import type { LapDetail } from "./history";

type Num = number | null;

/** One point along lap A, with lap B read at the same place on the track. Pedals are in %. */
export type CompareRow = {
  /** Distance from the line in metres, or % of the lap when the lap length is unknown. */
  d: number;
  gap: Num;
  speedA: Num;
  speedB: Num;
  throttleA: Num;
  throttleB: Num;
  brakeA: Num;
  brakeB: Num;
  steerA: Num;
  steerB: Num;
  x: Num;
  y: Num;
};

/** A stretch of track and the time lap B lost on it (negative: B gained). */
export type Segment = { from: number; to: number; lost: number; points: [number, number][] };

export type Comparison = {
  rows: CompareRow[];
  unit: "m" | "%";
  segments: Segment[];
  /** Total gap at the line, B − A, from the lap times. */
  total: Num;
};

const SEGMENTS = 50;

/** Reads `ys` at `x` by straight-line interpolation over the points where both `xs` and `ys` are known. */
function sampler(xs: Num[], ys: Num[]): (x: number) => Num {
  const px: number[] = [];
  const py: number[] = [];
  for (let i = 0; i < xs.length; i++) {
    const a = xs[i];
    const b = ys[i];
    if (finite(a) && finite(b) && (!px.length || a > px[px.length - 1])) {
      px.push(a);
      py.push(b);
    }
  }
  return (x) => {
    if (!px.length || x < px[0] - 1e-6 || x > px[px.length - 1] + 1e-6) return null;
    let lo = 0;
    let hi = px.length - 1;
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1;
      if (px[mid] <= x) lo = mid;
      else hi = mid;
    }
    if (lo === hi || px[hi] === px[lo]) return py[lo];
    const k = Math.max(0, Math.min(1, (x - px[lo]) / (px[hi] - px[lo])));
    return py[lo] + (py[hi] - py[lo]) * k;
  };
}

const pct = (v: Num) => (finite(v) ? Math.round(v * 1000) / 10 : null);
const round = (v: Num, digits: number) => (finite(v) ? Math.round(v * 10 ** digits) / 10 ** digits : null);

/**
 * Lines lap B up against lap A by place on the track (`pos`), not by time, so both laps are read
 * at the same corner. The gap is B's time to reach each place minus A's: positive means B is behind.
 */
export function compareLaps(a: LapDetail, b: LapDetail): Comparison {
  const unit = finite(a.length_m) && a.length_m > 0 ? "m" : "%";
  const scale = unit === "m" ? (a.length_m as number) : 100;
  const at = {
    t: sampler(b.pos, b.t),
    speed: sampler(b.pos, b.speed),
    throttle: sampler(b.pos, b.throttle),
    brake: sampler(b.pos, b.brake),
    steer: sampler(b.pos, b.steer),
  };
  const rows: CompareRow[] = [];
  a.pos.forEach((p, i) => {
    if (!finite(p)) return;
    const ta = a.t[i];
    const tb = at.t(p);
    rows.push({
      d: Math.round(p * scale * 10) / 10,
      gap: finite(ta) && finite(tb) ? Math.round((tb - ta) * 1000) / 1000 : null,
      speedA: round(a.speed[i], 1),
      speedB: round(at.speed(p), 1),
      throttleA: pct(a.throttle[i]),
      throttleB: pct(at.throttle(p)),
      brakeA: pct(a.brake[i]),
      brakeB: pct(at.brake(p)),
      steerA: round(a.steer[i], 1),
      steerB: round(at.steer(p), 1),
      x: a.x[i],
      y: a.y[i],
    });
  });
  const total = finite(a.time_s) && finite(b.time_s) ? b.time_s - a.time_s : null;
  return { rows, unit, segments: segmentsOf(rows), total };
}

/** Cuts the lap into about 50 stretches; one point to the next is too noisy to colour on its own. */
function segmentsOf(rows: CompareRow[]): Segment[] {
  const out: Segment[] = [];
  const size = Math.max(2, Math.ceil(rows.length / SEGMENTS));
  for (let start = 0; start < rows.length - 1; start += size) {
    const part = rows.slice(start, Math.min(rows.length, start + size + 1));
    const gaps = part.filter((r) => finite(r.gap));
    const points = part.flatMap((r): [number, number][] => (finite(r.x) && finite(r.y) ? [[r.x, r.y]] : []));
    const lost = gaps.length >= 2 ? (gaps[gaps.length - 1].gap as number) - (gaps[0].gap as number) : 0;
    out.push({ from: part[0].d, to: part[part.length - 1].d, lost, points });
  }
  return out;
}

/**
 * The stretches where lap B lost (or, with `sign` −1, gained) the most time, biggest first.
 * Neighbours join only when both are large, so one corner shows once but a slow lap does not become one stretch.
 */
export function worst(segments: Segment[], sign: 1 | -1, count = 3): Segment[] {
  const peak = Math.max(0, ...segments.map((s) => s.lost * sign));
  const big = (s: Segment) => s.lost * sign >= 0.3 * peak;
  const merged: Segment[] = [];
  let joining = false;
  for (const s of segments) {
    const prev = merged[merged.length - 1];
    const join = joining && big(s);
    joining = big(s);
    if (prev && join) {
      merged[merged.length - 1] = { ...prev, to: s.to, lost: prev.lost + s.lost, points: prev.points.concat(s.points) };
    } else merged.push(s);
  }
  return merged
    .filter((s) => s.lost * sign > 0.005)
    .sort((x, y) => y.lost * sign - x.lost * sign)
    .slice(0, count);
}
