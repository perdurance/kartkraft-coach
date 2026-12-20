"use client";

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { dateTime, notCounted, type LapSummary } from "@/lib/history";
import { lapTime, signed } from "@/lib/telemetry";

type Slot = "a" | "b";

const SLOT_STYLE: Record<Slot, string> = {
  a: "bg-foreground text-background border-foreground",
  b: "bg-limit text-background border-limit",
};

function Pick({ slot, active, lap, onChoose }: { slot: Slot; active: boolean; lap: LapSummary; onChoose: (s: Slot, id: number) => void }) {
  const name = slot.toUpperCase();
  return (
    <button
      type="button"
      aria-pressed={active}
      aria-label={`Use this lap as lap ${name}`}
      onClick={() => onChoose(slot, lap.id)}
      className={`grid size-7 place-items-center rounded-md border text-xs font-bold transition-colors ${
        active ? SLOT_STYLE[slot] : "border-border text-muted-foreground hover:border-muted-foreground hover:text-foreground"
      }`}
    >
      {name}
    </button>
  );
}

function NotCounted() {
  return (
    <Tooltip>
      <TooltipTrigger className="rounded-sm bg-limit/15 px-1.5 py-0.5 text-[11px] font-medium whitespace-nowrap text-limit">
        not counted
      </TooltipTrigger>
      <TooltipContent className="max-w-64">
        The game did not count this lap, often after a cut or a penalty. Its best time stayed slower than this lap.
      </TooltipContent>
    </Tooltip>
  );
}

/** Every saved lap of the track, fastest first, each one selectable as lap A or lap B. */
export function LapTable({
  laps,
  a,
  b,
  onChoose,
}: {
  laps: LapSummary[];
  a: number;
  b: number;
  onChoose: (slot: Slot, id: number) => void;
}) {
  const best = laps[0]?.time_s ?? null;
  const sessions = [...new Map(laps.map((l) => [l.session_id, l.session_started])).entries()]
    .sort((x, y) => x[1].localeCompare(y[1]))
    .map(([id]) => id);
  const sessionNo = (id: number) => sessions.indexOf(id) + 1;

  return (
    <Card>
      <CardHeader>
        <CardTitle className="font-wide text-lg font-semibold tracking-tight">All laps</CardTitle>
        <CardDescription>Fastest first. Press A or B to choose the two laps to compare.</CardDescription>
      </CardHeader>
      <CardContent>
        <div className="max-h-[34rem] overflow-auto">
          <table className="w-full text-sm">
            <TableHeader className="sticky top-0 z-10 bg-card">
              <TableRow>
                <TableHead>Time</TableHead>
                <TableHead className="text-right">To best</TableHead>
                <TableHead>Session</TableHead>
                <TableHead className="text-right">Lap</TableHead>
                <TableHead className="text-center">Compare</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody className="tabular-nums">
              {laps.map((l, i) => {
                const gap = l.time_s != null && best != null ? l.time_s - best : null;
                const chosen = l.id === a || l.id === b;
                return (
                  <TableRow key={l.id} className={chosen ? "bg-raised/60" : undefined}>
                    <TableCell>
                      <span className="flex items-center gap-2">
                        <span className={`font-semibold ${i === 0 ? "text-best" : ""}`}>{lapTime(l.time_s)}</span>
                        {notCounted(l) && <NotCounted />}
                      </span>
                    </TableCell>
                    <TableCell className="text-right text-muted-foreground">
                      {i === 0 ? <span className="text-best">best</span> : gap != null ? signed(gap) : "–"}
                    </TableCell>
                    <TableCell className="whitespace-nowrap">
                      <span className="text-muted-foreground">#{sessionNo(l.session_id)}</span>{" "}
                      {dateTime(l.session_started)}
                    </TableCell>
                    <TableCell className="text-right">{l.number}</TableCell>
                    <TableCell>
                      <span className="flex justify-center gap-1.5">
                        <Pick slot="a" active={l.id === a} lap={l} onChoose={onChoose} />
                        <Pick slot="b" active={l.id === b} lap={l} onChoose={onChoose} />
                      </span>
                    </TableCell>
                  </TableRow>
                );
              })}
            </TableBody>
          </table>
        </div>
      </CardContent>
    </Card>
  );
}
