"use client";

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { C } from "@/lib/colours";
import { finite, TRAIL_SECS, type LiveEvent } from "@/lib/telemetry";
import { canvasFont, useCanvas, type Draw } from "./use-canvas";
import { useTelemetry } from "./telemetry-context";

const G_MAX = 2.5;
const RINGS = [0.5, 1, 1.5, 2, 2.5];
const MARGIN = 30;
const TAU = 2 * Math.PI;

const drawGrip: Draw = (c, w, h, store) => {
  const cx = w / 2;
  const cy = h / 2;
  const r = Math.min(w, h) / 2 - MARGIN;
  const k = r / G_MAX;
  const at = (x: number, y: number): [number, number] => [cx + x * k, cy - y * k];

  const disc = c.createRadialGradient(cx, cy, 0, cx, cy, r);
  disc.addColorStop(0, "#262a30");
  disc.addColorStop(1, "#1f2226");
  c.fillStyle = disc;
  c.beginPath();
  c.arc(cx, cy, r, 0, TAU);
  c.fill();

  c.lineWidth = 1;
  for (const g of RINGS) {
    c.strokeStyle = g === 1 ? C.axis : C.hairline;
    c.beginPath();
    c.arc(cx, cy, g * k, 0, TAU);
    c.stroke();
  }
  c.strokeStyle = C.hairline;
  c.beginPath();
  c.moveTo(cx - r, cy);
  c.lineTo(cx + r, cy);
  c.moveTo(cx, cy - r);
  c.lineTo(cx, cy + r);
  c.stroke();

  c.font = canvasFont(11, 500);
  c.fillStyle = C.dim;
  c.textAlign = "left";
  c.textBaseline = "middle";
  for (const g of RINGS) {
    const a = Math.PI / 4;
    c.fillText(`${g} g`, cx + Math.cos(a) * g * k + 4, cy + Math.sin(a) * g * k + 4);
  }

  const d = store.latest;
  const env = d?.envelope ?? [];
  const seen = env
    .map((g, i): [number, number] => [g ?? 0, ((i + 0.5) / env.length) * TAU])
    .filter(([g]) => g > 0.05);
  if (seen.length >= 3) {
    c.beginPath();
    seen.forEach(([g, a], i) => {
      const gc = Math.min(g, G_MAX);
      const [x, y] = at(Math.cos(a) * gc, Math.sin(a) * gc);
      if (i) c.lineTo(x, y);
      else c.moveTo(x, y);
    });
    c.closePath();
    c.fillStyle = "rgba(227, 163, 38, 0.08)";
    c.fill();
    c.strokeStyle = C.limit;
    c.lineWidth = 2;
    c.lineJoin = "round";
    c.stroke();
  }

  const now = performance.now() / 1000;
  const trail = store.trail;
  c.lineCap = "round";
  c.lineWidth = 2.5;
  for (let i = 1; i < trail.length; i++) {
    const age = now - trail[i].t;
    if (age > TRAIL_SECS) continue;
    c.strokeStyle = `rgba(236, 235, 231, ${0.55 * (1 - age / TRAIL_SECS)})`;
    c.beginPath();
    c.moveTo(...at(trail[i - 1].x, trail[i - 1].y));
    c.lineTo(...at(trail[i].x, trail[i].y));
    c.stroke();
  }

  const g = d?.live ? d.g : undefined;
  if (g && finite(g[0]) && finite(g[1])) {
    const total = Math.hypot(g[0], g[1]);
    const s = total > G_MAX * 1.08 ? (G_MAX * 1.08) / total : 1;
    const [x, y] = at(g[0] * s, g[1] * s);
    const halo = c.createRadialGradient(x, y, 0, x, y, 26);
    halo.addColorStop(0, "rgba(236, 235, 231, 0.28)");
    halo.addColorStop(1, "rgba(236, 235, 231, 0)");
    c.fillStyle = halo;
    c.beginPath();
    c.arc(x, y, 26, 0, TAU);
    c.fill();
    c.fillStyle = C.card;
    c.beginPath();
    c.arc(x, y, 11, 0, TAU);
    c.fill();
    c.fillStyle = C.ink;
    c.beginPath();
    c.arc(x, y, 9, 0, TAU);
    c.fill();
  }
};

/** Current total g and how much of the session's best in that direction it is. */
function readout(d: LiveEvent | null): { total: number; share: number | null } | null {
  const g = d?.live ? d.g : undefined;
  if (!g || !finite(g[0]) || !finite(g[1])) return null;
  const total = Math.hypot(g[0], g[1]);
  const env = d?.envelope ?? [];
  if (total <= 0.15 || !env.length) return { total, share: null };
  const a = (Math.atan2(g[1], g[0]) + TAU) % TAU;
  const best = env[Math.min(env.length - 1, Math.floor((a / TAU) * env.length))];
  return { total, share: best && best > 0 ? Math.round((100 * total) / best) : null };
}

function AxisLabel({ className, children }: { className: string; children: React.ReactNode }) {
  return <span className={`absolute text-xs font-medium text-muted-foreground ${className}`}>{children}</span>;
}

/** The g-g plot: where the force on the kart points now, against the most grip used this session. */
export function GripCircle() {
  const { event, status } = useTelemetry();
  const ref = useCanvas(drawGrip);
  const r = readout(event);

  return (
    <Card className="h-full">
      <CardHeader>
        <CardTitle className="font-wide text-lg font-semibold tracking-tight">Grip</CardTitle>
        <CardDescription>How hard the kart is pushed, and in which direction.</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-5">
        <div className="relative mx-auto aspect-square w-full max-w-[34rem]">
          <canvas ref={ref} className="absolute inset-0 size-full" aria-hidden />
          <AxisLabel className="top-1 left-1/2 -translate-x-1/2">accelerating ↑</AxisLabel>
          <AxisLabel className="bottom-1 left-1/2 -translate-x-1/2">braking ↓</AxisLabel>
          <AxisLabel className="top-1/2 left-1 -translate-y-1/2 rotate-180 [writing-mode:vertical-rl]">
            turning left
          </AxisLabel>
          <AxisLabel className="top-1/2 right-1 -translate-y-1/2 [writing-mode:vertical-rl]">turning right</AxisLabel>
        </div>
        <p className="min-h-9 text-center text-base tabular-nums" aria-live="off">
          {r ? (
            <>
              <span className="font-wide text-2xl font-bold">{r.total.toFixed(2)} g</span>
              {r.share != null && (
                <span className="text-muted-foreground"> — {r.share} % of your best in this direction</span>
              )}
            </>
          ) : (
            <span className="text-muted-foreground">
              {status === "paused"
                ? "Paused. The outline is your grip so far; the dot comes back when you drive."
                : "The dot appears when you drive."}
            </span>
          )}
        </p>
        <dl className="grid gap-3 text-sm text-muted-foreground sm:grid-cols-2">
          <div className="flex gap-3">
            <dt className="mt-1.5 size-3 shrink-0 rounded-full bg-foreground" aria-label="White dot" />
            <dd>
              The force on the kart now. Up is accelerating, down is braking, the sides are cornering. Further out
              means more grip used.
            </dd>
          </div>
          <div className="flex gap-3">
            <dt className="mt-2 h-0.5 w-3 shrink-0 rounded bg-limit" aria-label="Yellow outline" />
            <dd>
              The most grip you used in each direction this session: your limit so far. Space between the dot and the
              line is grip you did not use.
            </dd>
          </div>
        </dl>
      </CardContent>
    </Card>
  );
}
