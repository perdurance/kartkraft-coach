"use client";

import { cn } from "cn";
import { useTelemetry } from "@/components/dashboard/telemetry-context";
import { finite, lapTime, signed } from "@/lib/telemetry";
import { PW } from "@/lib/pitwall";
import { useEngineer } from "./engineer-context";
import { FIG, Label } from "./frame";
import { MicroStrip } from "./micro-strip";

const DELTA_RANGE_S = 1;

/**
 * The delta to the best lap as a centred bar: it grows left in green when faster, right in red when slower.
 * It saturates at one second, because a bigger gap needs no finer reading between laps.
 */
function DeltaBar({ delta }: { delta: number | null }) {
  const has = finite(delta);
  const share = has ? Math.min(1, Math.abs(delta) / DELTA_RANGE_S) : 0;
  const faster = has && delta < 0;
  const colour = !has ? PW.faint : Math.abs(delta) < 0.0005 ? PW.ink : faster ? PW.green : PW.red;
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <div className="flex items-baseline justify-between gap-3">
        <Label>Delta to best</Label>
        <span className={cn(FIG, "text-6xl leading-none xl:text-7xl")} style={{ color: colour }}>
          {has ? signed(delta) : "–"}
          <span className="ml-1 text-2xl text-(--pw-dim)">s</span>
        </span>
      </div>
      <div className="relative h-5 border border-(--pw-rule) bg-black" aria-hidden>
        <span
          className="absolute inset-y-0"
          style={{
            background: colour,
            width: `${share * 50}%`,
            [faster ? "right" : "left"]: "50%",
          }}
        />
        <span className="absolute inset-y-[-4px] left-1/2 w-0.5 -translate-x-1/2 bg-(--pw-ink)" />
      </div>
      <div className="flex justify-between text-xs font-semibold tracking-[0.12em] text-(--pw-dim) uppercase">
        <span>−1 s faster</span>
        <span>slower +1 s</span>
      </div>
    </div>
  );
}

/** One reference time in the header, always with its label, so no number stands alone. */
function Stat({ label, value, colour, sub }: { label: string; value: string; colour?: string; sub?: string }) {
  return (
    <div className="flex min-w-0 flex-col gap-1 border-l border-(--pw-rule) pl-3">
      <Label>{label}</Label>
      <span className={cn(FIG, "text-3xl leading-none xl:text-4xl")} style={{ color: value === "–" ? PW.faint : (colour ?? PW.ink) }}>
        {value}
      </span>
      {sub && <span className="text-xs text-(--pw-dim)">{sub}</span>}
    </div>
  );
}

/** The top band: lap, running lap time, the delta to the best lap, the predicted time and the reference times. */
export function TimingHeader() {
  const { event, status } = useTelemetry();
  const { report } = useEngineer();
  const live = status === "live";
  const pit = event?.pit;
  const n = pit?.n || (report?.layout ? report.layout.micro.length - 1 : 0);
  const done = report?.laps ?? 0;

  return (
    <section className="flex flex-col gap-5 border border-(--pw-rule) bg-(--pw-panel) p-4 xl:p-5" aria-label="Live timing">
      <div className="grid gap-5 md:grid-cols-[auto_minmax(0,1fr)] xl:grid-cols-[auto_auto_minmax(0,1fr)_auto] xl:gap-8">
        <div className="flex flex-col gap-1">
          <Label>Lap</Label>
          <span className={cn(FIG, "text-6xl leading-none xl:text-7xl", !finite(event?.lap) && "text-(--pw-faint)")}>{finite(event?.lap) ? event.lap : "–"}</span>
          <span className="text-xs text-(--pw-dim)">{done} timed {done === 1 ? "lap" : "laps"}</span>
        </div>
        <div className="flex flex-col gap-1">
          <Label>Current lap time</Label>
          <span className={cn(FIG, "text-7xl leading-none sm:text-8xl xl:text-9xl", !(live && finite(event?.current)) && "text-(--pw-faint)")}>
            {live && finite(event?.current) ? lapTime(event.current) : "–"}
          </span>
        </div>
        <div className="self-end md:col-span-2 xl:col-span-1">
          <DeltaBar delta={live ? (pit?.delta ?? null) : null} />
        </div>
        <div className="grid grid-cols-2 gap-x-4 gap-y-4 md:col-span-2 md:grid-cols-4 xl:col-span-1 xl:grid-cols-2">
          <Stat label="Predicted" value={live ? lapTime(pit?.predicted) : "–"} />
          <Stat label="Last lap" value={lapTime(report?.last?.time ?? event?.last)} sub={report?.last ? `lap ${report.last.lap}` : undefined} />
          <Stat
            label="Best lap"
            value={lapTime(report?.best?.time ?? event?.best)}
            colour={PW.purple}
            sub={report?.best ? `lap ${report.best.lap}` : undefined}
          />
          <Stat label="Theoretical" value={lapTime(report?.theoretical)} sub="best sectors added" />
        </div>
      </div>
      {n > 0 && (
        <MicroStrip n={n} marks={live ? (pit?.micro ?? "") : ""} sectorOf={report?.layout?.micro_sector} labels className="h-10 xl:h-12" />
      )}
    </section>
  );
}
