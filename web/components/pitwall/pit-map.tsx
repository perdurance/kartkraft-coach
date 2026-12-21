"use client";

import { canvasFont, useCanvas, type Draw } from "@/components/dashboard/use-canvas";
import { useTelemetry } from "@/components/dashboard/telemetry-context";
import { finite } from "@/lib/telemetry";
import { atFrac, markColour, PW, type EngineerReport } from "@/lib/pitwall";
import { useEngineer } from "./engineer-context";
import { Empty, Panel } from "./frame";

const PAD = 34;
const TAU = 2 * Math.PI;

type View = { X: (x: number) => number; Y: (y: number) => number };

function fit(xs: number[], ys: number[], w: number, h: number): View {
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const s = Math.min((w - 2 * PAD) / Math.max(1, x1 - x0), (h - 2 * PAD) / Math.max(1, y1 - y0));
  const ox = (w - (x1 - x0) * s) / 2;
  const oy = (h - (y1 - y0) * s) / 2;
  return { X: (x) => ox + (x - x0) * s, Y: (y) => oy + (y - y0) * s };
}

/** The screen point and unit travel direction at lap share `f`. */
function pointAt(r: EngineerReport, v: View, f: number) {
  const t = r.traces!;
  const px = (g: number) => v.X(atFrac(t.pos, t.reference.x, g));
  const py = (g: number) => v.Y(atFrac(t.pos, t.reference.y, g));
  const [x, y] = [px(f), py(f)];
  const [dx, dy] = [px(Math.min(1, f + 0.004)) - px(Math.max(0, f - 0.004)), py(Math.min(1, f + 0.004)) - py(Math.max(0, f - 0.004))];
  const len = Math.hypot(dx, dy) || 1;
  return { x, y, dx: dx / len, dy: dy / len };
}

function tick(c: CanvasRenderingContext2D, p: ReturnType<typeof pointAt>, half: number, colour: string, width: number) {
  c.strokeStyle = colour;
  c.lineWidth = width;
  c.beginPath();
  c.moveTo(p.x - p.dy * half, p.y + p.dx * half);
  c.lineTo(p.x + p.dy * half, p.y - p.dx * half);
  c.stroke();
}

/** Draws x right and y down, unflipped, the same frame as the live map, so the track keeps the game's handedness. */
function drawPitMap(report: EngineerReport | null): Draw {
  return (c, w, h, store) => {
    const t = report?.traces;
    if (!report || !t || t.reference.x.length < 2) return;
    const v = fit(t.reference.x, t.reference.y, w, h);
    const marks = report.history?.[0]?.micro_status ?? "";
    const micro = report.layout?.micro ?? [0, 1];

    c.lineCap = "round";
    c.lineJoin = "round";
    c.strokeStyle = PW.rule;
    c.lineWidth = 16;
    c.beginPath();
    t.pos.forEach((_, i) => (i ? c.lineTo(v.X(t.reference.x[i]), v.Y(t.reference.y[i])) : c.moveTo(v.X(t.reference.x[0]), v.Y(t.reference.y[0]))));
    c.closePath();
    c.stroke();

    c.lineWidth = 6;
    c.lineCap = "butt";
    let k = 0;
    for (let i = 1; i < t.pos.length; i++) {
      while (k < micro.length - 2 && t.pos[i - 1] >= micro[k + 1]) k++;
      c.strokeStyle = markColour(marks[k]);
      c.beginPath();
      c.moveTo(v.X(t.reference.x[i - 1]), v.Y(t.reference.y[i - 1]));
      c.lineTo(v.X(t.reference.x[i]), v.Y(t.reference.y[i]));
      c.stroke();
    }

    c.lineCap = "round";
    tick(c, pointAt(report, v, 0), 14, PW.ink, 4);
    c.font = canvasFont(13, 800);
    c.textAlign = "center";
    c.textBaseline = "middle";
    (report.layout?.sectors ?? []).slice(1, -1).forEach((f, i) => {
      const p = pointAt(report, v, f);
      tick(c, p, 13, PW.ink, 2);
      const [sx, sy] = [p.x - p.dy * 28, p.y + p.dx * 28];
      c.fillStyle = PW.black;
      c.fillRect(sx - 12, sy - 9, 24, 18);
      c.fillStyle = PW.ink;
      c.fillText(`S${i + 2}`, sx, sy + 0.5);
    });

    c.font = canvasFont(14, 800);
    for (const corner of report.turns?.length ? report.turns : (report.corners ?? [])) {
      const p = pointAt(report, v, corner.frac);
      const side = corner.dir === "right" ? 1 : -1;
      const [lx, ly] = [p.x + side * p.dy * 28, p.y - side * p.dx * 28];
      c.fillStyle = PW.black;
      c.strokeStyle = PW.ink;
      c.lineWidth = 1.5;
      c.beginPath();
      c.roundRect(lx - 17, ly - 12, 34, 24, 3);
      c.fill();
      c.stroke();
      c.fillStyle = PW.ink;
      c.fillText(`T${corner.n}`, lx, ly + 0.5);
    }

    const [kx, ky] = store.latest?.pos ?? [null, null];
    if (store.status === "live" && finite(kx) && finite(ky)) {
      c.fillStyle = PW.black;
      c.beginPath();
      c.arc(v.X(kx), v.Y(ky), 11, 0, TAU);
      c.fill();
      c.fillStyle = PW.ink;
      c.beginPath();
      c.arc(v.X(kx), v.Y(ky), 8, 0, TAU);
      c.fill();
    }
  };
}

/** The circuit drawn from the reference lap, each microsector in the colour the newest lap earned there, with the kart live on it. */
export function PitMap() {
  const { report } = useEngineer();
  const { status } = useTelemetry();
  const ref = useCanvas(drawPitMap(report));
  const lap = report?.history?.[0]?.lap;
  const has = (report?.traces?.reference.x.length ?? 0) > 1;

  return (
    <Panel
      title="Track"
      aside={
        <span className="text-xs text-(--pw-dim)">
          {lap != null ? `Colours: lap ${lap} per microsector` : ""}
          {status === "live" ? ", white dot: you now" : ""}
        </span>
      }
    >
      <div className={`relative aspect-square w-full ${has ? "xl:aspect-auto xl:min-h-[34rem] xl:flex-1" : "xl:aspect-[4/3]"}`}>
        <canvas ref={ref} className="absolute inset-0 size-full" role="img" aria-label="Track map coloured by microsector" />
        {!has && <Empty className="absolute inset-0">The map appears after your first full lap.</Empty>}
      </div>
      {has && (
        <div className="flex flex-wrap gap-x-5 gap-y-2 border-t border-(--pw-rule) px-4 py-2 text-xs font-semibold tracking-[0.12em] uppercase">
          <Key colour={PW.purple} label="Session best" />
          <Key colour={PW.green} label="Faster than reference" />
          <Key colour={PW.yellow} label="Not faster" />
        </div>
      )}
    </Panel>
  );
}

/** One colour of the map legend. */
function Key({ colour, label }: { colour: string; label: string }) {
  return (
    <span className="flex items-center gap-2 text-(--pw-dim)">
      <span className="h-1.5 w-5" style={{ background: colour }} aria-hidden />
      {label}
    </span>
  );
}
