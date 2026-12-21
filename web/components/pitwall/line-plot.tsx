import { cn } from "cn";
import { lineOffset, PW, type RacingLine } from "@/lib/pitwall";
import { FIG, Label } from "./frame";

const W = 240;
const H = 180;
const PAD = 12;

function path(points: [number, number][], X: (x: number) => number, Y: (y: number) => number): string {
  return points.map(([x, y], i) => `${i ? "L" : "M"}${X(x).toFixed(1)},${Y(y).toFixed(1)}`).join("");
}

/**
 * Both racing lines around the apex on one scale for x and y, so a metre wider looks a metre wider.
 * The reference is dashed, the last lap solid; the apex of the reference sits at the cross.
 */
export function LinePlot({ line, lastLap }: { line: RacingLine; lastLap: number | undefined }) {
  const all = [...line.reference, ...line.last];
  if (all.length < 2) return null;
  const xs = all.map((p) => p[0]);
  const ys = all.map((p) => p[1]);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const s = Math.min((W - 2 * PAD) / Math.max(1, x1 - x0), (H - 2 * PAD) / Math.max(1, y1 - y0));
  const ox = (W - (x1 - x0) * s) / 2;
  const oy = (H - (y1 - y0) * s) / 2;
  const X = (x: number) => ox + (x - x0) * s;
  const Y = (y: number) => oy + (y - y0) * s;

  return (
    <div className="flex min-w-0 flex-col gap-2">
      <svg viewBox={`0 0 ${W} ${H}`} className="max-h-64 w-full border border-(--pw-rule) bg-black" role="img" aria-label={`Racing line of lap ${lastLap ?? ""} against lap ${line.against}`}>
        <path d={path(line.reference, X, Y)} fill="none" stroke={PW.reference} strokeWidth={2} strokeDasharray="5 4" />
        <path d={path(line.last, X, Y)} fill="none" stroke={PW.ink} strokeWidth={2.5} strokeLinejoin="round" />
        <circle cx={X(0)} cy={Y(0)} r={4.5} fill="none" stroke={PW.yellow} strokeWidth={2} />
      </svg>
      <span className="text-xs text-(--pw-dim)">
        Solid: lap {lastLap}. Dashed: lap {line.against}. Ring: apex.
      </span>
      <div className="grid grid-cols-3 gap-2">
        {(
          [
            ["Turn-in", line.turn_in],
            ["Apex", line.apex],
            ["Exit", line.exit],
          ] as const
        ).map(([name, v]) => {
          const o = lineOffset(v);
          return (
            <div key={name} className="flex flex-col">
              <Label className="text-[11px]">{name}</Label>
              <span className={cn(FIG, "text-base leading-tight", o.same ? "text-(--pw-dim)" : "text-(--pw-ink)")}>{o.text}</span>
            </div>
          );
        })}
      </div>
    </div>
  );
}
