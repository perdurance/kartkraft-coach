"use client";

import { cn } from "cn";
import { lapTime, signed } from "@/lib/telemetry";
import { markColour, PW, type HistoryLap } from "@/lib/pitwall";
import { useEngineer } from "./engineer-context";
import { Empty, FIG, Panel } from "./frame";
import { MicroStrip } from "./micro-strip";

/** One sector time, written in the colour it earned when the lap was driven. */
function SectorCell({ time, mark }: { time: number | undefined; mark: string | undefined }) {
  return (
    <td className={cn(FIG, "px-2 py-1.5 text-right text-xl")} style={{ color: mark === "n" || !mark ? PW.ink : markColour(mark) }}>
      {time != null ? time.toFixed(3) : "–"}
    </td>
  );
}

/**
 * The lap list of an F1 timing screen, newest first. Sector times carry the purple, green and yellow
 * of the moment each lap was driven, so a row says at a glance where that lap won or lost.
 */
export function TimingScreen() {
  const { report } = useEngineer();
  const history = report?.history ?? [];
  const best = report?.best;
  const bestIndex = history.findIndex((h) => !!best && h.lap === best.lap && Math.abs(h.time - best.time) < 0.0005);
  const sectorOf = report?.layout?.micro_sector;

  return (
    <Panel title="Timing" aside={<span className="text-xs text-(--pw-dim)">newest first, best lap kept at the end</span>}>
      {history.length ? (
        <div className="overflow-x-auto">
          <table className="w-full border-collapse">
            <caption className="sr-only">Lap times and sector times, newest lap first</caption>
            <thead>
              <tr className="text-xs font-semibold tracking-[0.12em] text-(--pw-dim) uppercase">
                <th className="px-3 py-2 text-left font-semibold">Lap</th>
                <th className="px-2 py-2 text-right font-semibold">Time</th>
                <th className="hidden px-2 py-2 text-right font-semibold sm:table-cell">Gap</th>
                <th className="px-2 py-2 text-right font-semibold">S1</th>
                <th className="px-2 py-2 text-right font-semibold">S2</th>
                <th className="px-3 py-2 text-right font-semibold">S3</th>
              </tr>
            </thead>
            <tbody>
              {history.map((h, i) => (
                <Row key={`${i}-${h.lap}`} h={h} best={i === bestIndex} bestTime={report?.best?.time} gapBefore={i > 0 && history[i - 1].lap - h.lap !== 1} sectorOf={sectorOf} />
              ))}
              {report?.best && bestIndex < 0 && (
                <tr className="border-t-4 border-(--pw-rule) bg-(--pw-purple)/10">
                  <td className="px-3 py-1.5">
                    <span className="flex items-center gap-2">
                      <span className={cn(FIG, "text-xl")}>{report.best.lap}</span>
                      <span className="bg-(--pw-purple) px-1.5 text-[11px] font-extrabold tracking-[0.12em] text-black uppercase">Best</span>
                    </span>
                  </td>
                  <td className={cn(FIG, "px-2 py-1.5 text-right text-2xl text-(--pw-purple)")}>{lapTime(report.best.time)}</td>
                  <td colSpan={4} className="px-3 py-1.5 text-right text-xs text-(--pw-dim)">older than the last 12 laps</td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      ) : (
        <Empty>Lap times appear here after your first full lap.</Empty>
      )}
    </Panel>
  );
}

/** One lap of the timing screen, with its microsector strip on a thin second row. */
function Row({
  h,
  best,
  bestTime,
  gapBefore,
  sectorOf,
}: {
  h: HistoryLap;
  best: boolean;
  bestTime: number | undefined;
  gapBefore: boolean;
  sectorOf: number[] | undefined;
}) {
  const gap = bestTime != null ? h.time - bestTime : null;
  return (
    <>
      <tr className={cn("border-t border-(--pw-rule)", gapBefore && "border-t-4 border-t-(--pw-rule)", best && "bg-(--pw-purple)/10")}>
        <td className="px-3 py-1.5">
          <span className="flex items-center gap-2">
            <span className={cn(FIG, "text-xl")}>{h.lap}</span>
            {best && (
              <span className="bg-(--pw-purple) px-1.5 text-[11px] font-extrabold tracking-[0.12em] text-black uppercase">Best</span>
            )}
          </span>
        </td>
        <td className={cn(FIG, "px-2 py-1.5 text-right text-2xl")} style={{ color: best ? PW.purple : PW.ink }}>
          {lapTime(h.time)}
        </td>
        <td className={cn(FIG, "hidden px-2 py-1.5 text-right text-lg text-(--pw-dim) sm:table-cell")}>{gap == null || best ? "–" : signed(gap)}</td>
        {[0, 1, 2].map((k) => (
          <SectorCell key={k} time={h.sectors[k]} mark={h.sector_status[k]} />
        ))}
      </tr>
      <tr aria-hidden>
        <td colSpan={6} className="px-3 pb-1.5">
          <MicroStrip n={h.micro_status.length} marks={h.micro_status} sectorOf={sectorOf} className="h-1.5" />
        </td>
      </tr>
    </>
  );
}
