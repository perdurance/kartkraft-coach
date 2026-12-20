"use client";

import Link from "next/link";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { longDate, relative, useHistory, type TrackSummary } from "@/lib/history";
import { lapTime } from "@/lib/telemetry";
import { Notice } from "./notice";

function Stat({ label, value }: { label: string; value: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-0.5">
      <span className="text-xs text-muted-foreground">{label}</span>
      <span className="font-semibold tabular-nums">{value}</span>
    </div>
  );
}

/** One card per track with saved laps, most recently driven first. */
export function TrackList() {
  const tracks = useHistory<TrackSummary[]>("/api/history/tracks");
  if (tracks.state !== "ok") return <Notice state={tracks.state} className="min-h-64" />;
  if (!tracks.data.length) {
    return (
      <Notice
        state="empty"
        title="No saved laps yet"
        body="Drive a few laps with the recorder running. Each finished lap is saved here, by track."
        className="min-h-64"
      />
    );
  }
  const sorted = [...tracks.data].sort((a, b) => (b.last_driven ?? "").localeCompare(a.last_driven ?? ""));

  return (
    <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
      {sorted.map((t) => (
        <Link
          key={t.track}
          href={`/history/${encodeURIComponent(t.track)}`}
          className="group rounded-xl outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          <Card className="h-full transition-colors group-hover:bg-raised">
            <CardHeader>
              <CardTitle className="font-wide text-lg font-semibold tracking-tight">{t.track}</CardTitle>
            </CardHeader>
            <CardContent className="flex flex-col gap-4">
              <div className="flex flex-col gap-0.5">
                <span className="text-xs text-muted-foreground">Best lap</span>
                <span className="font-wide text-4xl leading-none font-extrabold tracking-tight text-best tabular-nums">
                  {lapTime(t.best_s)}
                </span>
              </div>
              <div className="grid grid-cols-3 gap-3">
                <Stat label="Laps" value={t.laps} />
                <Stat label="Sessions" value={t.sessions} />
                <Stat
                  label="Last driven"
                  value={
                    t.last_driven ? (
                      <span title={longDate(t.last_driven)}>{relative(t.last_driven, tracks.at)}</span>
                    ) : (
                      "–"
                    )
                  }
                />
              </div>
              {t.last_driven && <span className="text-xs text-muted-foreground">{longDate(t.last_driven)}</span>}
            </CardContent>
          </Card>
        </Link>
      ))}
    </div>
  );
}
