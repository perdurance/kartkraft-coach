"use client";

import { Lightbulb } from "lucide-react";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import type { Corner, Debrief, Pass } from "@/lib/debrief";
import { lapTime, signed } from "@/lib/telemetry";
import { useTelemetry } from "./telemetry-context";

/** Corner gaps smaller than this show as neutral, not as a gain or a loss. */
const NOISE_S = 0.05;

function gapClass(v: number): string {
  if (v > NOISE_S) return "text-brake";
  if (v < -NOISE_S) return "text-throttle";
  return "text-muted-foreground";
}

const metres = (v: number | null) => (v == null ? "–" : `${Math.round(v)} m`);
const kmh = (v: number) => `${Math.round(v)}`;
const brake = (p: Pass) => (p.braked ? `${Math.round(100 * p.brake_max)} %` : "lift");

/** The last lap's value on top and the best lap's value under it, so each column reads as a pair. */
function Pair({ last, best }: { last: string; best: string }) {
  return (
    <div className="flex flex-col items-end leading-tight">
      <span className="font-medium">{last}</span>
      <span className="text-xs text-muted-foreground">{best}</span>
    </div>
  );
}

function CornerRow({ c, tip }: { c: Corner; tip: boolean }) {
  return (
    <TableRow className={tip ? "bg-limit/10 hover:bg-limit/15" : undefined}>
      <TableCell className="font-semibold">{c.n}</TableCell>
      <TableCell className={`text-right font-semibold ${gapClass(c.vs_best)}`}>{signed(c.vs_best, 2)}</TableCell>
      <TableCell className="text-right">
        <Pair last={kmh(c.last.min_kmh)} best={kmh(c.best.min_kmh)} />
      </TableCell>
      <TableCell className="text-right">
        <Pair last={metres(c.last.brake_m)} best={metres(c.best.brake_m)} />
      </TableCell>
      <TableCell className="text-right">
        <Pair last={brake(c.last)} best={brake(c.best)} />
      </TableCell>
      <TableCell className="text-right">
        <Pair last={kmh(c.last.exit_kmh)} best={kmh(c.best.exit_kmh)} />
      </TableCell>
    </TableRow>
  );
}

function Limit({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex flex-col gap-1 rounded-lg bg-raised px-3 py-2.5">
      <span className="text-xs text-muted-foreground">{label}</span>
      <span className="font-wide text-lg font-semibold tabular-nums">{value}</span>
    </div>
  );
}

function summary(d: Debrief): string {
  if (!d.last || !d.best) return "";
  const gap = d.last.time - d.best.time;
  if (d.last.lap === d.best.lap && Math.abs(gap) < 0.0005) {
    return `Lap ${d.last.lap}: ${lapTime(d.last.time)}, your best lap so far.`;
  }
  return `Lap ${d.last.lap}: ${lapTime(d.last.time)}, ${signed(gap)} s to your best (lap ${d.best.lap}).`;
}

/** After every lap: the last lap against the best one, corner by corner, with one tip and the limits so far. */
export function DebriefCard() {
  const { debrief: d } = useTelemetry();
  const ready = !!d && d.laps >= 2 && !!d.corners?.length;

  return (
    <Card className="@container">
      <CardHeader>
        <CardTitle className="font-wide text-lg font-semibold tracking-tight">Lap debrief</CardTitle>
        <CardDescription>
          {ready ? summary(d) : "Drive two full laps. Then each lap is compared with your best, corner by corner."}
        </CardDescription>
      </CardHeader>
      {ready && (
        <CardContent className="flex flex-col gap-5">
          {d.tip ? (
            <div className="flex gap-3 rounded-lg border border-limit/40 bg-limit/10 p-3 text-sm">
              <Lightbulb className="mt-0.5 size-4 shrink-0 text-limit" aria-hidden />
              <p>{d.tip.text}</p>
            </div>
          ) : (
            <p className="rounded-lg bg-raised p-3 text-sm">
              No corner lost more than {NOISE_S} s to your fastest pass through it. Keep this lap as your model.
            </p>
          )}

          <div className="flex flex-col gap-2">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Corner</TableHead>
                  <TableHead className="text-right">To best, s</TableHead>
                  <TableHead className="text-right">Slowest, km/h</TableHead>
                  <TableHead className="text-right">Brake starts</TableHead>
                  <TableHead className="text-right">Brake</TableHead>
                  <TableHead className="text-right">Exit, km/h</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody className="tabular-nums">
                {d.corners!.map((c) => (
                  <CornerRow key={c.n} c={c} tip={d.tip?.corner === c.n} />
                ))}
              </TableBody>
            </Table>
            <p className="text-xs text-muted-foreground">
              Top: lap {d.last!.lap}. Below: your best lap, lap {d.best!.lap}. &ldquo;Brake starts&rdquo; is the
              distance before the slowest point. The numbers match the circles on the track map.
            </p>
          </div>

          {d.ideal != null && d.best && (
            <p className="text-sm">
              <span className="font-semibold tabular-nums">Ideal lap {lapTime(d.ideal)}</span>
              <span className="text-muted-foreground">
                {" "}
                — your fastest pass through each corner, added together. That is {(d.best.time - d.ideal).toFixed(2)} s
                faster than your best lap.
              </span>
            </p>
          )}

          {d.limits && (
            <div className="flex flex-col gap-2">
              <div className="grid grid-cols-2 gap-2 @md:grid-cols-4">
                <Limit label="Cornering" value={`${d.limits.lateral_g.toFixed(2)} g`} />
                <Limit label="Braking" value={`${d.limits.braking_g.toFixed(2)} g`} />
                <Limit label="Acceleration" value={`${d.limits.accel_g.toFixed(2)} g`} />
                <Limit label="Top speed" value={`${Math.round(d.limits.top_kmh)} km/h`} />
              </div>
              <p className="text-xs text-muted-foreground">
                The highest values you held this session. Short bumps, such as kerbs, are left out.
              </p>
            </div>
          )}
        </CardContent>
      )}
    </Card>
  );
}
