"use client";

import { TriangleAlert } from "lucide-react";
import { cn } from "cn";
import { finite } from "@/lib/telemetry";
import { gainColour, hasReference, PW, secs, type Corner, type CornerPass } from "@/lib/pitwall";
import { useEngineer } from "./engineer-context";
import { Empty, FIG, Label, Panel } from "./frame";
import { LinePlot } from "./line-plot";

const MIN_SCALE_S = 0.25;

const sentence = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/**
 * One diverging bar: time won grows left in green, time lost grows right in red, from a centre line.
 * All corners share `scale`, so a long bar in one card means the same as in the next.
 */
function SplitBar({ name, v, scale }: { name: string; v: number; scale: number }) {
  const share = Math.min(1, Math.abs(v) / scale);
  const colour = gainColour(v);
  return (
    <div className="grid grid-cols-[3.25rem_minmax(0,1fr)_5.5rem] items-center gap-3">
      <Label>{name}</Label>
      <div className="relative h-4 bg-black" aria-hidden>
        <span className="absolute inset-y-0" style={{ background: colour, width: `${share * 50}%`, [v < 0 ? "right" : "left"]: "50%" }} />
        <span className="absolute inset-y-[-3px] left-1/2 w-px bg-(--pw-dim)" />
      </div>
      <span className={cn(FIG, "text-right text-xl")} style={{ color: colour }}>
        {secs(v)}
      </span>
    </div>
  );
}

type Metric = { name: string; unit: string; get: (p: CornerPass) => number | null; say: (d: number) => string; better?: (d: number) => boolean };

const METRICS: Metric[] = [
  { name: "Brake point", unit: "m before apex", get: (p) => p.brake_m, say: (d) => (d > 0 ? "earlier" : "later") },
  { name: "Brake", unit: "% pedal", get: (p) => p.brake_max * 100, say: (d) => (d > 0 ? "harder" : "softer") },
  { name: "Turn-in", unit: "m before apex", get: (p) => p.turn_in_m, say: (d) => (d > 0 ? "earlier" : "later") },
  { name: "Apex speed", unit: "km/h", get: (p) => p.min_kmh, say: (d) => (d > 0 ? "faster" : "slower"), better: (d) => d > 0 },
  { name: "Full throttle", unit: "m after apex", get: (p) => p.full_m, say: (d) => (d > 0 ? "later" : "sooner"), better: (d) => d < 0 },
  { name: "Exit speed", unit: "km/h", get: (p) => p.exit_kmh, say: (d) => (d > 0 ? "faster" : "slower"), better: (d) => d > 0 },
];

/** The corner's key numbers in two rows of a table, last lap over the reference, and the difference in words. */
function Numbers({ c }: { c: Corner }) {
  return (
    <table className="w-full border-collapse text-left">
      <thead>
        <tr className="text-[11px] font-semibold tracking-[0.12em] text-(--pw-dim) uppercase">
          <th className="py-1 align-bottom font-semibold">Corner</th>
          <th className="px-2 py-1 text-right font-semibold">
            Last
            <span className="block text-(--pw-dim)">lap {c.last.lap}</span>
          </th>
          <th className="px-2 py-1 text-right font-semibold text-(--pw-reference)">
            Ref
            <span className="block text-(--pw-dim)">lap {c.reference.lap}</span>
          </th>
          <th className="py-1 text-right align-bottom font-semibold">Change</th>
        </tr>
      </thead>
      <tbody>
        {METRICS.map((m) => {
          const [a, b] = [m.get(c.last), m.get(c.reference)];
          const d = finite(a) && finite(b) ? a - b : null;
          const small = d == null || Math.abs(d) < (m.unit === "km/h" ? 1 : 2);
          const colour = small || !m.better ? PW.dim : m.better(d) ? PW.green : PW.red;
          const unit = m.unit.split(" ")[0];
          return (
            <tr key={m.name} className="border-t border-(--pw-rule)">
              <th scope="row" className="py-1 pr-2 align-baseline font-normal">
                <span className="block text-sm text-(--pw-ink)">{m.name}</span>
                <span className="block text-[11px] text-(--pw-dim)">{m.unit}</span>
              </th>
              <td className={cn(FIG, "px-2 py-1 text-right align-baseline text-lg")}>{finite(a) ? Math.round(a) : "–"}</td>
              <td className={cn(FIG, "px-2 py-1 text-right align-baseline text-lg text-(--pw-reference)")}>{finite(b) ? Math.round(b) : "–"}</td>
              <td className="py-1 text-right align-baseline text-sm whitespace-nowrap" style={{ color: colour }}>
                {d == null ? "–" : small ? "same" : `${Math.abs(Math.round(d))} ${unit === "%" ? "%" : unit} ${m.say(d)}`}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

/** One corner: what it cost, where in the corner it cost it, the numbers and line behind that, and how the fastest pass drove it. */
function CornerCard({ c, scale, worst }: { c: Corner; scale: number; worst: boolean }) {
  const entry = c.last.entry - c.reference.entry;
  const exit = c.last.exit - c.reference.exit;
  return (
    <article className={cn("flex min-w-0 flex-col border border-(--pw-rule) bg-(--pw-panel)", worst && "border-(--pw-red)/70")}>
      <header className="flex items-end justify-between gap-3 border-b border-(--pw-rule) px-4 pt-3 pb-2">
        <div className="flex items-baseline gap-3">
          <span className={cn(FIG, "text-5xl leading-none")}>T{c.n}</span>
          <span className="flex flex-col">
            <Label>{c.dir === "left" ? "Left" : "Right"} hand</Label>
            {c.from != null && c.to != null && c.from < c.to && (
              <span className="text-xs text-(--pw-dim)">
                Time covers T{c.from} to T{c.to}
              </span>
            )}
            {worst && <span className="text-xs font-bold tracking-[0.12em] text-(--pw-red) uppercase">Biggest loss</span>}
          </span>
        </div>
        <div className="flex flex-col items-end">
          <Label>vs lap {c.reference.lap}</Label>
          <span className={cn(FIG, "text-5xl leading-none")} style={{ color: gainColour(c.gain) }}>
            {secs(c.gain)}
          </span>
        </div>
      </header>

      <div className="flex flex-col gap-2 px-4 py-3">
        <SplitBar name="In" v={entry} scale={scale} />
        <SplitBar name="Out" v={exit} scale={scale} />
        <div className="flex justify-between text-[11px] font-semibold tracking-[0.12em] text-(--pw-dim) uppercase">
          <span className="pl-[4rem]">gained</span>
          <span className="pr-[6.25rem]">lost</span>
        </div>
        {c.tradeoff && (
          <p className="flex gap-2 border border-(--pw-yellow)/60 bg-(--pw-yellow)/10 px-3 py-2 text-sm leading-snug text-(--pw-yellow)">
            <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden />
            <span>{c.tradeoff.text}</span>
          </p>
        )}
        {c.linked && <p className="text-sm leading-snug text-(--pw-dim)">{c.linked.text}</p>}
      </div>

      <div className="grid gap-4 border-t border-(--pw-rule) px-4 py-3 sm:grid-cols-[minmax(0,1.35fr)_minmax(0,1fr)]">
        <Numbers c={c} />
        {c.line && c.line.last.length > 1 ? (
          <LinePlot line={c.line} lastLap={c.last.lap} />
        ) : (
          <Empty className="min-h-24 text-sm">No racing line for this corner.</Empty>
        )}
      </div>

      <div className="mt-auto flex flex-col gap-2 border-t border-(--pw-rule) px-4 py-3">
        <Label>How to drive it, lap {c.fastest.lap}</Label>
        <p className="text-base leading-snug text-(--pw-ink)">{sentence(c.model.replace(/^Lap \d+:\s*/, ""))}</p>
        {c.advice.length > 0 && (
          <ul className="flex flex-col gap-1">
            {c.advice.map((a) => (
              <li key={a} className="flex gap-2 text-base leading-snug text-(--pw-dim)">
                <span className="mt-2 size-1.5 shrink-0 bg-(--pw-yellow)" aria-hidden />
                <span>
                  <span className="text-(--pw-ink)">{a.split(":")[0]}</span>
                  {a.includes(":") ? `: ${a.split(":").slice(1).join(":").trim()}` : ""}
                </span>
              </li>
            ))}
          </ul>
        )}
      </div>
    </article>
  );
}

/** Every corner of the newest lap, the biggest loss first, with one summary line above them. */
export function Corners() {
  const { report } = useEngineer();
  if (!hasReference(report) || !report.corners?.length) {
    return (
      <Panel title="Corners">
        <Empty>Drive two laps. Then each corner shows what you won or lost against your best lap.</Empty>
      </Panel>
    );
  }
  const corners = [...report.corners].sort((a, b) => b.gain - a.gain);
  const scale = Math.max(MIN_SCALE_S, ...corners.flatMap((c) => [Math.abs(c.last.entry - c.reference.entry), Math.abs(c.last.exit - c.reference.exit)]));
  const lost = corners.filter((c) => c.gain >= 0.02);
  const won = corners.filter((c) => c.gain <= -0.02);
  const sum = (cs: Corner[]) => cs.reduce((s, c) => s + c.gain, 0);

  return (
    <section className="flex flex-col gap-3" aria-labelledby="corners-title">
      <div className="flex flex-wrap items-baseline gap-x-6 gap-y-1">
        <h2 id="corners-title" className="text-sm font-bold tracking-[0.14em] uppercase">
          Corners, biggest loss first
        </h2>
        <span className="text-base text-(--pw-dim)">
          Lap {report.last?.lap} against lap {report.reference.lap}:{" "}
          {lost.length > 0 && (
            <span style={{ color: PW.red }}>
              lost {sum(lost).toFixed(2)} s in {lost.map((c) => `T${c.n}`).join(", ")}
            </span>
          )}
          {lost.length > 0 && won.length > 0 && ". "}
          {won.length > 0 && (
            <span style={{ color: PW.green }}>
              won {(-sum(won)).toFixed(2)} s in {won.map((c) => `T${c.n}`).join(", ")}
            </span>
          )}
          {!lost.length && !won.length && "the same in every corner"}.
        </span>
      </div>
      <div className="grid gap-3 lg:grid-cols-2 2xl:grid-cols-3">
        {corners.map((c, i) => (
          <CornerCard key={c.n} c={c} scale={scale} worst={i === 0 && c.gain >= 0.02} />
        ))}
      </div>
    </section>
  );
}
