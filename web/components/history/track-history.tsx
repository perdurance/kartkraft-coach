"use client";

import { ChevronLeft } from "lucide-react";
import Link from "next/link";
import { useState } from "react";
import { useHistory, type LapSummary, type SessionBest } from "@/lib/history";
import { lapTime } from "@/lib/telemetry";
import { ComparePanel } from "./compare-panel";
import { LapTable } from "./lap-table";
import { Notice } from "./notice";
import { ProgressCard } from "./progress-card";

/** The newest lap by session start, then lap number; `skip` is passed over when another lap exists. */
function newest(laps: LapSummary[], skip: number | null): LapSummary {
  const order = [...laps].sort(
    (x, y) => y.session_started.localeCompare(x.session_started) || y.number - x.number,
  );
  return order.find((l) => l.id !== skip) ?? order[0];
}

/**
 * Picks the laps to compare: the ones in the address if they belong to this track,
 * otherwise A is the fastest lap and B the most recent other lap.
 */
function resolve(laps: LapSummary[], a: number | null, b: number | null): { a: number; b: number } {
  const has = (id: number | null) => id != null && laps.some((l) => l.id === id);
  const ra = has(a) ? (a as number) : laps[0].id;
  const rb = has(b) ? (b as number) : newest(laps, ra).id;
  return { a: ra, b: rb };
}

/** One track: progress over sessions, every lap, and two laps side by side. */
export function TrackHistory({ track, a, b }: { track: string; a: number | null; b: number | null }) {
  const q = encodeURIComponent(track);
  const laps = useHistory<LapSummary[]>(`/api/history/laps?track=${q}`);
  const progress = useHistory<SessionBest[]>(`/api/history/progress?track=${q}`);
  const [pick, setPick] = useState({ a, b });

  const title = (
    <div className="flex flex-col gap-1">
      <Link href="/history" className="flex w-fit items-center gap-1 text-sm text-muted-foreground hover:text-foreground">
        <ChevronLeft className="size-4" aria-hidden />
        All tracks
      </Link>
      <h1 className="font-wide text-2xl font-bold tracking-tight">{track}</h1>
      {laps.state === "ok" && laps.data.length > 0 && (
        <p className="text-muted-foreground">
          {laps.data.length} {laps.data.length === 1 ? "lap" : "laps"} saved
          {progress.state === "ok" && ` in ${progress.data.length} ${progress.data.length === 1 ? "session" : "sessions"}`}
          {" · best "}
          <span className="font-semibold text-best tabular-nums">{lapTime(laps.data[0].time_s)}</span>
        </p>
      )}
    </div>
  );

  if (laps.state !== "ok" || !laps.data.length) {
    return (
      <main className="mx-auto flex max-w-7xl flex-col gap-5 p-4 sm:p-6">
        {title}
        {laps.state === "ok" ? (
          <Notice state="empty" title="No saved laps on this track" body="Finished laps on this track show here." className="min-h-64" />
        ) : (
          <Notice state={laps.state} className="min-h-64" />
        )}
      </main>
    );
  }

  const sel = resolve(laps.data, pick.a, pick.b);
  const choose = (slot: "a" | "b", id: number) => {
    const next = { ...sel, [slot]: id };
    setPick(next);
    window.history.replaceState(null, "", `?a=${next.a}&b=${next.b}`);
  };

  return (
    <main className="mx-auto flex max-w-[112rem] flex-col gap-5 p-4 sm:p-6">
      {title}
      <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(0,1.5fr)] xl:items-start">
        <div className="flex min-w-0 flex-col gap-4">
          <ProgressCard progress={progress} />
          <LapTable laps={laps.data} a={sel.a} b={sel.b} onChoose={choose} />
        </div>
        <ComparePanel a={sel.a} b={sel.b} laps={laps.data} />
      </div>
    </main>
  );
}
