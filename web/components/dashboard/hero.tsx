"use client";

import { Card, CardContent } from "@/components/ui/card";
import { finite, lapTime, lastLapTime, signed } from "@/lib/telemetry";
import { useTelemetry } from "./telemetry-context";

function Timer({ label, value, className = "" }: { label: string; value: string; className?: string }) {
  return (
    <div className="flex flex-col gap-1 rounded-lg bg-raised px-3 py-2.5">
      <span className="text-xs text-muted-foreground">{label}</span>
      <span className={`font-wide text-lg font-semibold tabular-nums @sm:text-xl ${className}`}>{value}</span>
    </div>
  );
}

/** Speed, gear, rpm and lap, then the four lap timers. */
export function Hero() {
  const { event: d, rpmMax, status } = useTelemetry();
  const paused = status === "paused" || (status === "reconnecting" && d?.paused === true);
  const live = !!d?.live && finite(d.speed);
  const speed = live ? Math.round(d.speed!) : null;
  const gear = live && finite(d.gear) ? (d.gear === 0 ? "N" : String(d.gear)) : "–";
  const rpm = live && finite(d.rpm) ? d.rpm : null;
  const rpmShare = rpm != null && rpmMax > 0 ? rpm / rpmMax : 0;
  const times = (d?.laps ?? []).filter((v): v is number => finite(v) && v > 0);
  const best = times.length ? Math.min(...times) : null;
  const last = lastLapTime(d);
  const delta = last != null && best != null ? last - best : null;

  return (
    <Card className="@container">
      <CardContent className="flex flex-col gap-6">
        <div className="flex items-start justify-between gap-4">
          {speed == null && paused ? (
            <div className="flex min-h-[6.4rem] flex-col justify-center gap-1.5 @sm:min-h-[7.7rem]">
              <span className="text-sm font-semibold text-best">Paused — showing your last lap</span>
              <span className="font-wide text-5xl leading-none font-extrabold tracking-tight tabular-nums @sm:text-6xl">
                {lapTime(last)}
              </span>
              <span className="text-sm text-muted-foreground">
                {last != null ? "last lap" : "No lap finished yet this session."}
              </span>
            </div>
          ) : speed == null ? (
            <div className="flex min-h-[6.4rem] flex-col justify-center gap-1 @sm:min-h-[7.7rem]">
              <span className="font-wide text-2xl font-bold text-muted-foreground">Not on track</span>
              <span className="text-sm text-muted-foreground">Speed shows here while you drive.</span>
            </div>
          ) : (
            <div className="flex flex-col">
              <span className="font-wide text-[5.5rem] leading-[0.85] font-extrabold tracking-tight tabular-nums @sm:text-[7rem]">
                {speed}
              </span>
              <span className="mt-2 text-sm text-muted-foreground">km/h</span>
            </div>
          )}
          <div className="flex flex-col items-center gap-2">
            <span className="grid size-20 place-items-center rounded-xl border-2 border-foreground/80 font-wide text-5xl font-bold tabular-nums">
              {gear}
            </span>
            <span className="text-sm text-muted-foreground">gear</span>
          </div>
        </div>

        <div className="flex items-end gap-5">
          <div className="flex min-w-0 flex-1 flex-col gap-2">
            <div className="flex items-baseline justify-between text-sm">
              <span className="text-muted-foreground">rpm</span>
              <span className="font-semibold tabular-nums">{rpm != null ? Math.round(rpm).toLocaleString("en") : "–"}</span>
            </div>
            <div className="h-1.5 overflow-hidden rounded-full bg-raised" aria-hidden>
              <div
                className="h-full rounded-full bg-foreground/80 transition-[width] duration-100 ease-linear"
                style={{ width: `${Math.round(100 * rpmShare)}%` }}
              />
            </div>
          </div>
          <div className="flex flex-col items-end">
            <span className="text-sm text-muted-foreground">{paused ? "laps done" : "lap"}</span>
            <span className="font-wide text-3xl leading-none font-bold tabular-nums">
              {live && finite(d.lap) ? d.lap : paused ? times.length : "–"}
            </span>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-2 @md:grid-cols-4">
          <Timer label="This lap" value={live ? lapTime(d.current) : "–"} />
          <Timer label="Last lap" value={lapTime(last)} />
          <Timer label="Best lap" value={lapTime(best)} className={best != null ? "text-best" : ""} />
          <Timer
            label="Last − best"
            value={delta == null ? "–" : delta < 0.0005 ? "best" : signed(delta)}
            className={delta == null ? "" : delta < 0.0005 ? "text-best" : "text-brake"}
          />
        </div>
      </CardContent>
    </Card>
  );
}
