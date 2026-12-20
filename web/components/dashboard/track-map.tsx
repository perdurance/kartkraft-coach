"use client";

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { C, ramp, SPEED_GRADIENT, SPEED_STOPS } from "@/lib/colours";
import type { MapPoint } from "@/lib/telemetry";
import { canvasFont, useCanvas, type Draw } from "./use-canvas";
import { useTelemetry, useTelemetryStore } from "./telemetry-context";

const PAD = 18;
const TAU = 2 * Math.PI;

function speedRange(points: MapPoint[]): [number, number] {
  let lo = Infinity;
  let hi = -Infinity;
  for (const p of points) {
    lo = Math.min(lo, p[2]);
    hi = Math.max(hi, p[2]);
  }
  return [lo, hi];
}

/** The point at share `frac` of the path's length; the debrief places corners this way, not by x and y. */
function along(points: MapPoint[], frac: number): MapPoint {
  const cum = [0];
  for (let i = 1; i < points.length; i++) {
    cum.push(cum[i - 1] + Math.hypot(points[i][0] - points[i - 1][0], points[i][1] - points[i - 1][1]));
  }
  const target = Math.max(0, Math.min(1, frac)) * cum[cum.length - 1];
  const i = Math.max(1, cum.findIndex((d) => d >= target));
  return points[Math.min(i, points.length - 1)];
}

/** Draws x to the right and y down, unflipped, so the track keeps the game's handedness. */
const drawMap: Draw = (c, w, h, store) => {
  const last = store.lastLap;
  const cur = store.currentLap;
  if (last.length < 2 && cur.length < 2) return;

  let x0 = Infinity;
  let x1 = -Infinity;
  let y0 = Infinity;
  let y1 = -Infinity;
  for (const pts of [last, cur]) {
    for (const p of pts) {
      x0 = Math.min(x0, p[0]);
      x1 = Math.max(x1, p[0]);
      y0 = Math.min(y0, p[1]);
      y1 = Math.max(y1, p[1]);
    }
  }
  const s = Math.min((w - 2 * PAD) / Math.max(1, x1 - x0), (h - 2 * PAD) / Math.max(1, y1 - y0));
  const ox = PAD + (w - 2 * PAD - (x1 - x0) * s) / 2;
  const oy = PAD + (h - 2 * PAD - (y1 - y0) * s) / 2;
  const X = (x: number) => ox + (x - x0) * s;
  const Y = (y: number) => oy + (y - y0) * s;

  c.lineCap = "round";
  c.lineJoin = "round";
  if (last.length >= 2) {
    c.strokeStyle = C.raised;
    c.lineWidth = 16;
    c.beginPath();
    last.forEach((p, i) => (i ? c.lineTo(X(p[0]), Y(p[1])) : c.moveTo(X(p[0]), Y(p[1]))));
    c.stroke();

    const [lo, hi] = speedRange(last);
    c.lineWidth = 6;
    for (let i = 1; i < last.length; i++) {
      c.strokeStyle = ramp(SPEED_STOPS, (last[i][2] - lo) / Math.max(1, hi - lo));
      c.beginPath();
      c.moveTo(X(last[i - 1][0]), Y(last[i - 1][1]));
      c.lineTo(X(last[i][0]), Y(last[i][1]));
      c.stroke();
    }

    const [sx, sy] = [X(last[0][0]), Y(last[0][1])];
    c.save();
    c.translate(sx, sy);
    c.rotate(Math.atan2(Y(last[1][1]) - sy, X(last[1][0]) - sx));
    c.fillStyle = C.ink;
    c.fillRect(-2, -10, 4, 20);
    c.restore();
  }

  const corners = store.debrief?.corners ?? [];
  if (last.length >= 2 && corners.length) {
    c.font = canvasFont(11, 700);
    c.textAlign = "center";
    c.textBaseline = "middle";
    for (const k of corners) {
      const [px, py] = along(last, k.frac);
      c.fillStyle = C.card;
      c.beginPath();
      c.arc(X(px), Y(py), 10, 0, TAU);
      c.fill();
      c.strokeStyle = C.ink;
      c.lineWidth = 1.5;
      c.stroke();
      c.fillStyle = C.ink;
      c.fillText(String(k.n), X(px), Y(py) + 0.5);
    }
  }

  if (cur.length >= 2) {
    c.beginPath();
    cur.forEach((p, i) => (i ? c.lineTo(X(p[0]), Y(p[1])) : c.moveTo(X(p[0]), Y(p[1]))));
    c.strokeStyle = C.card;
    c.lineWidth = 5;
    c.stroke();
    c.strokeStyle = C.ink;
    c.lineWidth = 2;
    c.stroke();
  }
  const p = cur[cur.length - 1];
  if (p && store.latest?.live) {
    c.fillStyle = C.card;
    c.beginPath();
    c.arc(X(p[0]), Y(p[1]), 9, 0, TAU);
    c.fill();
    c.fillStyle = C.ink;
    c.beginPath();
    c.arc(X(p[0]), Y(p[1]), 7, 0, TAU);
    c.fill();
  }
};

/** The last full lap coloured by speed, with the lap you drive now drawn over it. */
export function TrackMap() {
  const ref = useCanvas(drawMap);
  const store = useTelemetryStore();
  const { status } = useTelemetry();
  const last = store.lastLap;
  const [lo, hi] = last.length ? speedRange(last) : [0, 0];

  return (
    <Card>
      <CardHeader>
        <CardTitle className="font-wide text-lg font-semibold tracking-tight">Track map</CardTitle>
        <CardDescription>
          {status === "paused"
            ? "Paused: your last full lap, coloured by speed."
            : "Your last full lap, coloured by speed. The white line is the lap you drive now."}
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <div className="relative aspect-[4/3] w-full">
          <canvas ref={ref} className="absolute inset-0 size-full" aria-label="Track map" role="img" />
          {last.length < 2 && store.currentLap.length < 2 && (
            <div className="absolute inset-0 grid place-items-center rounded-lg border border-dashed border-border p-6 text-center text-sm text-muted-foreground">
              The map appears after your first full lap.
            </div>
          )}
        </div>
        {last.length < 2 && store.currentLap.length >= 2 && (
          <p className="text-xs text-muted-foreground">
            The white line is the lap so far. The speed colours appear after your first full lap.
          </p>
        )}
        {last.length >= 2 && (
          <div className="flex flex-wrap items-center gap-x-6 gap-y-2 text-xs text-muted-foreground">
            <div className="flex items-center gap-2 tabular-nums">
              <span>{Math.round(lo)} km/h</span>
              <span className="h-1.5 w-28 rounded-full" style={{ background: SPEED_GRADIENT }} aria-hidden />
              <span>{Math.round(hi)} km/h</span>
            </div>
            <div className="flex items-center gap-2">
              <span className="h-0.5 w-4 rounded bg-foreground" aria-hidden />
              <span>this lap</span>
            </div>
            <div className="flex items-center gap-2">
              <span className="h-3 w-1 rounded-sm bg-foreground" aria-hidden />
              <span>start and finish</span>
            </div>
          </div>
        )}
      </CardContent>
    </Card>
  );
}
