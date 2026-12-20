"use client";

import { C, ramp } from "@/lib/colours";
import type { CompareRow, Segment } from "@/lib/compare";
import { finite } from "@/lib/telemetry";

const GAIN_LOSS = [C.throttle, C.axis, C.brake] as const;
const PAD = 14;

/**
 * Lap A's line, each stretch coloured by the time lap B lost (red) or gained (green) on it.
 * Numbers mark the stretches listed beside the map; the dot follows the cursor in the charts.
 */
export function CompareMap({
  rows,
  segments,
  marks,
  hover,
}: {
  rows: CompareRow[];
  segments: Segment[];
  marks: Segment[];
  hover: number | null;
}) {
  const pts = rows.flatMap((r): [number, number][] => (finite(r.x) && finite(r.y) ? [[r.x, r.y]] : []));
  if (pts.length < 2) {
    return (
      <div className="grid aspect-[4/3] place-items-center rounded-lg border border-dashed border-border p-6 text-center text-sm text-muted-foreground">
        This lap has no position data, so there is no map.
      </div>
    );
  }
  const xs = pts.map((p) => p[0]);
  const ys = pts.map((p) => p[1]);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const span = Math.max(x1 - x0, y1 - y0, 1);
  const pad = (PAD / 300) * span;
  const view = `${x0 - pad} ${y0 - pad} ${x1 - x0 + 2 * pad} ${y1 - y0 + 2 * pad}`;
  const line = (p: [number, number][]) => p.map(([x, y]) => `${x},${y}`).join(" ");
  const scale = Math.max(0.02, ...segments.map((s) => Math.abs(s.lost)));
  const h = hover != null ? rows[hover] : null;
  const label = 0.045 * span;

  return (
    <svg viewBox={view} className="aspect-[4/3] w-full" role="img" aria-label="Track map coloured by time gained and lost">
      <polyline points={line(pts)} fill="none" stroke={C.raised} strokeWidth={14} strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
      {segments.map((s, i) =>
        s.points.length >= 2 ? (
          <polyline
            key={i}
            points={line(s.points)}
            fill="none"
            stroke={ramp(GAIN_LOSS, 0.5 + 0.5 * Math.max(-1, Math.min(1, s.lost / scale)))}
            strokeWidth={6}
            strokeLinejoin="round"
            strokeLinecap="round"
            vectorEffect="non-scaling-stroke"
          />
        ) : null,
      )}
      <circle cx={pts[0][0]} cy={pts[0][1]} r={0.012 * span} fill={C.ink} />
      {marks.map((m, i) => {
        const mid = m.points[Math.floor(m.points.length / 2)];
        if (!mid) return null;
        return (
          <g key={i}>
            <circle cx={mid[0]} cy={mid[1]} r={label * 0.62} fill={C.card} stroke={C.brake} strokeWidth={2} vectorEffect="non-scaling-stroke" />
            <text x={mid[0]} y={mid[1]} textAnchor="middle" dominantBaseline="central" fontSize={label * 0.75} fontWeight={700} fill={C.ink}>
              {i + 1}
            </text>
          </g>
        );
      })}
      {h && finite(h.x) && finite(h.y) && (
        <circle cx={h.x} cy={h.y} r={0.018 * span} fill={C.ink} stroke={C.card} strokeWidth={3} vectorEffect="non-scaling-stroke" />
      )}
    </svg>
  );
}
