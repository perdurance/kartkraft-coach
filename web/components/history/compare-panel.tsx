"use client";

import { useMemo, useState } from "react";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { C } from "@/lib/colours";
import { compareLaps, worst, type Comparison, type Segment } from "@/lib/compare";
import { dateTime, useHistory, type LapDetail, type LapSummary } from "@/lib/history";
import { lapTime, signed } from "@/lib/telemetry";
import { CompareCharts } from "./compare-charts";
import { CompareMap } from "./compare-map";
import { Notice } from "./notice";

function LapChip({ slot, lap }: { slot: "A" | "B"; lap: LapSummary | undefined }) {
  return (
    <div className="flex min-w-0 items-center gap-3 rounded-lg bg-raised px-3 py-2">
      <span
        className={`grid size-7 shrink-0 place-items-center rounded-md text-xs font-bold text-background ${slot === "A" ? "bg-foreground" : "bg-limit"}`}
      >
        {slot}
      </span>
      <div className="flex min-w-0 flex-col">
        <span className="font-wide text-lg leading-tight font-semibold tabular-nums">{lapTime(lap?.time_s)}</span>
        <span className="truncate text-xs text-muted-foreground">
          {lap ? `${dateTime(lap.session_started)} · lap ${lap.number}` : "–"}
        </span>
      </div>
    </div>
  );
}

function Verdict({ total, same }: { total: number | null; same: boolean }) {
  if (same) return <p className="text-sm text-muted-foreground">A and B are the same lap. Choose a different lap B in the table.</p>;
  if (total == null) return null;
  const slower = total > 0.0005;
  const faster = total < -0.0005;
  return (
    <p className="text-base">
      Lap B is{" "}
      <span className={`font-semibold tabular-nums ${slower ? "text-brake" : faster ? "text-throttle" : ""}`}>
        {slower || faster ? `${signed(Math.abs(total))} s ${slower ? "slower" : "faster"}` : "as fast as"}
      </span>
      {slower || faster ? " than lap A." : " lap A."}
    </p>
  );
}

function Stretches({ title, items, unit, colour }: { title: string; items: Segment[]; unit: string; colour: string }) {
  if (!items.length) return null;
  return (
    <div className="flex flex-col gap-1.5">
      <span className="text-xs text-muted-foreground">{title}</span>
      <ol className="flex flex-col gap-1 text-sm tabular-nums">
        {items.map((s, i) => (
          <li key={i} className="flex items-center justify-between gap-3">
            <span className="flex items-center gap-2">
              <span className="grid size-5 place-items-center rounded-full border-2 text-[11px] font-bold" style={{ borderColor: colour }}>
                {i + 1}
              </span>
              {Math.round(s.from)}–{Math.round(s.to)} {unit}
            </span>
            <span className="font-semibold" style={{ color: colour }}>
              {signed(s.lost, 2)} s
            </span>
          </li>
        ))}
      </ol>
    </div>
  );
}

function Body({ cmp, same }: { cmp: Comparison; same: boolean }) {
  const [hover, setHover] = useState<number | null>(null);
  const losses = useMemo(() => worst(cmp.segments, 1), [cmp]);
  const gains = useMemo(() => worst(cmp.segments, -1), [cmp]);

  return (
    <>
      <div className="grid gap-5 md:grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)] md:items-start">
        <CompareMap rows={cmp.rows} segments={cmp.segments} marks={losses} hover={hover} />
        <div className="flex flex-col gap-5">
          <Verdict total={cmp.total} same={same} />
          <div className="flex flex-col gap-2 text-xs text-muted-foreground">
            <div className="flex items-center gap-2">
              <span className="h-1.5 w-16 rounded-full" style={{ background: `linear-gradient(90deg, ${C.throttle}, ${C.axis}, ${C.brake})` }} aria-hidden />
              <span>green: B gains time · red: B loses time</span>
            </div>
            <div className="flex items-center gap-2">
              <span className="size-2.5 rounded-full bg-foreground" aria-hidden />
              <span>start and finish line</span>
            </div>
          </div>
          {!same && <Stretches title="Where lap B loses the most" items={losses} unit={cmp.unit} colour={C.brake} />}
          {!same && <Stretches title="Where lap B gains the most" items={gains} unit={cmp.unit} colour={C.throttle} />}
        </div>
      </div>
      <CompareCharts rows={cmp.rows} unit={cmp.unit} onHover={setHover} />
    </>
  );
}

/** Lap A against lap B: where on the track B loses or gains time, and how the driving differs. */
export function ComparePanel({ a, b, laps }: { a: number; b: number; laps: LapSummary[] }) {
  const lapA = useHistory<LapDetail>(`/api/history/lap/${a}`);
  const lapB = useHistory<LapDetail>(`/api/history/lap/${b}`);
  const cmp = useMemo(
    () => (lapA.state === "ok" && lapB.state === "ok" ? compareLaps(lapA.data, lapB.data) : null),
    [lapA, lapB],
  );
  const pending = lapA.state !== "ok" ? lapA : lapB.state !== "ok" ? lapB : null;

  return (
    <Card className="min-w-0">
      <CardHeader>
        <CardTitle className="font-wide text-lg font-semibold tracking-tight">Compare two laps</CardTitle>
        <CardDescription>Both laps are lined up by place on the track, so each chart compares the same corner.</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-5">
        <div className="grid gap-2 sm:grid-cols-2">
          <LapChip slot="A" lap={laps.find((l) => l.id === a)} />
          <LapChip slot="B" lap={laps.find((l) => l.id === b)} />
        </div>
        {cmp ? (
          <Body key={`${a}-${b}`} cmp={cmp} same={a === b} />
        ) : (
          pending && <Notice state={pending.state} className="min-h-96" />
        )}
      </CardContent>
    </Card>
  );
}
