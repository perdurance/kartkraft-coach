"use client";

import { Bar, BarChart, CartesianGrid, Cell, XAxis, YAxis } from "recharts";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { finite, lapTime, signed } from "@/lib/telemetry";
import { useTelemetry } from "./telemetry-context";

const SHOWN = 15;
const config = { lost: { label: "Slower than best, s", color: "var(--muted-foreground)" } } satisfies ChartConfig;

/** Completed laps, newest first, with the time each lost to the best one. */
export function Laps() {
  const { event } = useTelemetry();
  const laps = (event?.laps ?? []).map((v, i) => ({ lap: i + 1, time: finite(v) && v > 0 ? v : null }));
  const times = laps.flatMap((l) => (l.time == null ? [] : [l.time]));
  const best = times.length ? Math.min(...times) : null;
  const rows = laps.map((l) => ({
    ...l,
    lost: l.time != null && best != null ? l.time - best : null,
    isBest: l.time != null && best != null && l.time - best < 0.0005,
  }));
  const recent = rows.slice(-SHOWN);

  return (
    <Card>
      <CardHeader>
        <CardTitle className="font-wide text-lg font-semibold tracking-tight">Lap times</CardTitle>
        <CardDescription>
          {rows.length
            ? "Bars show how much slower each lap was than your best."
            : "Lap times appear here when you cross the line."}
        </CardDescription>
      </CardHeader>
      {rows.length > 0 && (
        <CardContent className="flex flex-col gap-4">
          <ChartContainer config={config} className="aspect-auto h-32 w-full">
            <BarChart data={recent} margin={{ top: 8, right: 4, bottom: 0, left: 0 }} barCategoryGap="20%">
              <CartesianGrid vertical={false} stroke="var(--border)" />
              <XAxis dataKey="lap" tickLine={false} axisLine={{ stroke: "var(--border)" }} tickMargin={6} />
              <YAxis width={34} tickLine={false} axisLine={false} tickCount={3} allowDecimals domain={[0, (max: number) => Math.max(0.1, Math.ceil(max * 10) / 10)]}
                tickFormatter={(v: number) => String(+v.toFixed(2))}
              />
              <ChartTooltip
                cursor={{ fill: "var(--raised)" }}
                content={<ChartTooltipContent labelFormatter={(_, p) => `Lap ${p?.[0]?.payload?.lap ?? ""}`} />}
              />
              <Bar dataKey="lost" maxBarSize={24} radius={[4, 4, 0, 0]} isAnimationActive={false} minPointSize={3}>
                {recent.map((r) => (
                  <Cell key={r.lap} fill={r.isBest ? "var(--best)" : "var(--color-lost)"} />
                ))}
              </Bar>
            </BarChart>
          </ChartContainer>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Lap</TableHead>
                <TableHead className="text-right">Time</TableHead>
                <TableHead className="text-right">To best</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody className="tabular-nums">
              {[...recent].reverse().map((r) => (
                <TableRow key={r.lap}>
                  <TableCell>{r.lap}</TableCell>
                  <TableCell className="text-right font-medium">{lapTime(r.time)}</TableCell>
                  <TableCell className="text-right">
                    {r.isBest ? (
                      <span className="inline-flex items-center gap-1.5 text-best">
                        <span className="size-2 rounded-full bg-best" aria-hidden />
                        best
                      </span>
                    ) : r.lost != null ? (
                      <span className="text-muted-foreground">{signed(r.lost)}</span>
                    ) : (
                      "–"
                    )}
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      )}
    </Card>
  );
}
