"use client";

import { CartesianGrid, Line, LineChart, XAxis, YAxis } from "recharts";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart";
import { longDate, shortDate, type Loaded, type SessionBest } from "@/lib/history";
import { finite, lapTime, signed } from "@/lib/telemetry";
import { niceTicks } from "@/lib/ticks";
import { Notice } from "./notice";

const config = { best: { label: "Best lap", color: "var(--best)" } } satisfies ChartConfig;

/** Best lap of every session over time. The time axis is upside down so that better is higher. */
export function ProgressCard({ progress }: { progress: Loaded<SessionBest[]> }) {
  const sessions = progress.state === "ok" ? progress.data.filter((s) => finite(s.best_s)) : [];
  const data = sessions.map((s, i) => ({ i, best: s.best_s, when: s.started_at, laps: s.laps }));
  const first = sessions[0]?.best_s ?? null;
  const top = sessions.length ? Math.min(...sessions.map((s) => s.best_s as number)) : null;
  const gained = first != null && top != null ? first - top : null;
  const ticks = top != null ? niceTicks(top, Math.max(...sessions.map((s) => s.best_s as number)), 4) : [0, 1];

  return (
    <Card>
      <CardHeader>
        <CardTitle className="font-wide text-lg font-semibold tracking-tight">Your progress</CardTitle>
        <CardDescription>Best lap of each session. Higher on the chart is faster.</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {progress.state !== "ok" ? (
          <Notice state={progress.state} className="min-h-40" />
        ) : data.length < 2 ? (
          <Notice
            state="empty"
            title={data.length ? "One session so far" : "No sessions yet"}
            body="The chart starts after your second session on this track."
            className="min-h-40"
          />
        ) : (
          <>
            {gained != null && (
              <p className="text-sm text-muted-foreground">
                {gained > 0.0005 ? (
                  <>
                    <span className="font-semibold text-throttle tabular-nums">{signed(-gained)} s</span> from your
                    first session to your best.
                  </>
                ) : (
                  "Your first session is still your best."
                )}
              </p>
            )}
            <ChartContainer config={config} className="aspect-auto h-52 w-full">
              <LineChart data={data} margin={{ top: 10, right: 12, bottom: 0, left: 4 }}>
                <CartesianGrid vertical={false} stroke="var(--border)" />
                <XAxis
                  dataKey="i"
                  type="number"
                  domain={[0, data.length - 1]}
                  ticks={data.map((d) => d.i)}
                  tickFormatter={(i: number) => (data[i] ? shortDate(data[i].when) : "")}
                  tickLine={false}
                  axisLine={false}
                  tickMargin={8}
                  interval="preserveStartEnd"
                  minTickGap={16}
                />
                <YAxis
                  reversed
                  width={56}
                  tickLine={false}
                  axisLine={false}
                  domain={[ticks[0], ticks[ticks.length - 1]]}
                  ticks={ticks}
                  tickFormatter={(v: number) => lapTime(v)}
                />
                <ChartTooltip
                  cursor={{ stroke: "var(--muted-foreground)", strokeWidth: 1 }}
                  content={
                    <ChartTooltipContent
                      labelFormatter={(_, p) => {
                        const d = p?.[0]?.payload as (typeof data)[number] | undefined;
                        return d ? `${longDate(d.when)} · ${d.laps} laps` : "";
                      }}
                      formatter={(v) => (
                        <span className="flex w-full justify-between gap-4">
                          <span className="text-muted-foreground">Best lap</span>
                          <span className="font-mono font-medium tabular-nums">{lapTime(v as number)}</span>
                        </span>
                      )}
                    />
                  }
                />
                <Line
                  dataKey="best"
                  stroke="var(--color-best)"
                  strokeWidth={2.5}
                  dot={{ r: 4, fill: "var(--color-best)", strokeWidth: 0 }}
                  activeDot={{ r: 6 }}
                  isAnimationActive={false}
                />
              </LineChart>
            </ChartContainer>
            <p className="text-xs text-muted-foreground">↑ faster · each dot is one session</p>
          </>
        )}
      </CardContent>
    </Card>
  );
}
