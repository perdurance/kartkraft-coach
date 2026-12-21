import { cn } from "cn";
import { markColour, microGroups } from "@/lib/pitwall";

/**
 * A row of microsector cells, split into sectors by small gaps, coloured purple, green or yellow.
 * Cells without a colour yet stay as dark outlines, so the strip also shows how far the lap has come.
 * @param n the number of microsectors
 * @param marks one character per completed microsector
 * @param sectorOf the sector of each microsector, from the report's layout
 * @param labels show S1, S2, S3 above the groups
 */
export function MicroStrip({
  n,
  marks,
  sectorOf,
  labels = false,
  className,
}: {
  n: number;
  marks: string;
  sectorOf?: number[];
  labels?: boolean;
  className?: string;
}) {
  const groups = microGroups(n, sectorOf);
  if (!groups.length) return null;
  return (
    <div className={cn("flex w-full gap-1.5", className)} role="img" aria-label={`${marks.length} of ${n} microsectors done`}>
      {groups.map((cells, s) => (
        <div key={s} className="flex min-w-0 flex-col gap-1" style={{ flexGrow: cells.length, flexBasis: 0 }}>
          {labels && groups.length > 1 && (
            <span className="text-xs font-semibold tracking-[0.12em] text-(--pw-dim)">S{s + 1}</span>
          )}
          <div className="flex min-h-1 flex-1 gap-px">
            {cells.map((i) => {
              const m = marks[i];
              return (
                <span
                  key={i}
                  className={cn("h-full min-w-0 flex-1", !m && "border border-(--pw-rule)")}
                  style={m ? { background: markColour(m) } : undefined}
                />
              );
            })}
          </div>
        </div>
      ))}
    </div>
  );
}
