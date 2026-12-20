"use client";

import { memo } from "react";
import { Area, AreaChart, CartesianGrid, Line, LineChart, ReferenceLine, XAxis, YAxis } from "recharts";
import type { MouseHandlerDataParam } from "recharts/types/synchronisation/types";
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart";
import type { CompareRow } from "@/lib/compare";
import { finite, signed } from "@/lib/telemetry";
import { niceTicks } from "@/lib/ticks";

const A_COLOUR = "var(--foreground)";
const B_COLOUR = "var(--limit)";

type Channel = "speed" | "throttle" | "brake" | "steer";

const CHANNELS: { key: Channel; title: string; unit: string; height: string }[] = [
  { key: "speed", title: "Speed", unit: "km/h", height: "h-40" },
  { key: "throttle", title: "Throttle", unit: "%", height: "h-24" },
  { key: "brake", title: "Brake", unit: "%", height: "h-24" },
  { key: "steer", title: "Steering", unit: "°", height: "h-24" },
];

const gapConfig = { gap: { label: "B − A, s", color: "var(--limit)" } } satisfies ChartConfig;

function configFor(key: Channel, unit: string): ChartConfig {
  return {
    [`${key}A`]: { label: `Lap A, ${unit}`, color: A_COLOUR },
    [`${key}B`]: { label: `Lap B, ${unit}`, color: B_COLOUR },
  };
}

function Key({ colour, label }: { colour: string; label: string }) {
  return (
    <span className="flex items-center gap-1.5">
      <span className="h-0.5 w-3.5 rounded" style={{ background: colour }} aria-hidden />
      {label}
    </span>
  );
}

type Props = { rows: CompareRow[]; unit: "m" | "%"; onHover: (index: number | null) => void };

/**
 * The gap and the driving inputs of both laps against distance. All charts get the same row array,
 * so Recharts' index-based sync puts one cursor at the same place in every chart.
 */
export const CompareCharts = memo(function CompareCharts({ rows, unit, onHover }: Props) {
  const max = rows.length ? rows[rows.length - 1].d : 1;
  const at = (d: number) => (unit === "m" ? `${Math.round(d)} m` : `${Math.round(d)} %`);
  const gaps = rows.flatMap((r) => (r.gap == null ? [] : [r.gap]));
  const hi = Math.max(0, ...gaps);
  const lo = Math.min(0, ...gaps);
  const gapTicks = niceTicks(lo, hi, 5);
  const top = gapTicks[gapTicks.length - 1];
  const bottom = gapTicks[0];
  // The gradient spans the area's own box (data range with the zero line), not the axis range.
  const split = hi - lo > 0 ? hi / (hi - lo) : 0.5;
  const channelTicks = (c: Channel) => {
    if (c === "throttle" || c === "brake") return [0, 50, 100];
    const v = rows.flatMap((r) => [r[`${c}A`], r[`${c}B`]]).filter(finite);
    return v.length ? niceTicks(Math.min(...v), Math.max(...v), 4) : [0, 1];
  };
  const ticks = Object.fromEntries(CHANNELS.map((c) => [c.key, channelTicks(c.key)])) as Record<Channel, number[]>;
  const move = (s: MouseHandlerDataParam) => {
    const i = Number(s.activeTooltipIndex);
    onHover(s.isTooltipActive && Number.isInteger(i) ? i : null);
  };
  const leave = () => onHover(null);
  const xAxis = (hide: boolean) => (
    <XAxis
      dataKey="d"
      type="number"
      domain={[0, max]}
      tickFormatter={at}
      tickLine={false}
      axisLine={false}
      tickMargin={8}
      hide={hide}
      tickCount={8}
    />
  );
  const tooltip = (
    <ChartTooltip
      cursor={{ stroke: "var(--muted-foreground)", strokeWidth: 1 }}
      content={<ChartTooltipContent labelFormatter={(_, p) => `at ${at(p?.[0]?.payload?.d ?? 0)}`} />}
    />
  );

  return (
    <div className="flex flex-col gap-1">
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 text-xs text-muted-foreground">
        <span>
          <span className="font-medium text-foreground">Time gap</span> — above the line lap B is behind, below it B is
          ahead
        </span>
      </div>
      <ChartContainer config={gapConfig} className="aspect-auto h-40 w-full">
        <AreaChart data={rows} syncId="compare" baseValue={0} margin={{ top: 6, right: 8, bottom: 0, left: 0 }} onMouseMove={move} onMouseLeave={leave}>
          <defs>
            <linearGradient id="gap-fill" x1="0" y1="0" x2="0" y2="1">
              <stop offset={split} stopColor="var(--brake)" stopOpacity={0.3} />
              <stop offset={split} stopColor="var(--throttle)" stopOpacity={0.3} />
            </linearGradient>
            <linearGradient id="gap-line" x1="0" y1="0" x2="0" y2="1">
              <stop offset={split} stopColor="var(--brake)" />
              <stop offset={split} stopColor="var(--throttle)" />
            </linearGradient>
          </defs>
          <CartesianGrid vertical={false} stroke="var(--border)" />
          {xAxis(true)}
          <YAxis
            width={44}
            tickLine={false}
            axisLine={false}
            domain={[bottom, top]}
            ticks={gapTicks}
            tickFormatter={(v: number) => signed(v, 2)}
          />
          <ReferenceLine y={0} stroke="var(--muted-foreground)" />
          {tooltip}
          <Area dataKey="gap" type="linear" stroke="url(#gap-line)" fill="url(#gap-fill)" strokeWidth={2} isAnimationActive={false} />
        </AreaChart>
      </ChartContainer>

      {CHANNELS.map((c, i) => (
        <div key={c.key} className="mt-2 flex flex-col gap-1">
          <div className="flex items-center gap-4 text-xs text-muted-foreground">
            <span>
              <span className="font-medium text-foreground">{c.title}</span>, {c.unit}
            </span>
            <Key colour={A_COLOUR} label="A" />
            <Key colour={B_COLOUR} label="B" />
          </div>
          <ChartContainer config={configFor(c.key, c.unit)} className={`aspect-auto w-full ${c.height}`}>
            <LineChart data={rows} syncId="compare" margin={{ top: 6, right: 8, bottom: 0, left: 0 }} onMouseMove={move} onMouseLeave={leave}>
              <CartesianGrid vertical={false} stroke="var(--border)" />
              {xAxis(i < CHANNELS.length - 1)}
              <YAxis
                width={44}
                tickLine={false}
                axisLine={false}
                domain={[ticks[c.key][0], ticks[c.key][ticks[c.key].length - 1]]}
                ticks={ticks[c.key]}
              />
              {c.key === "steer" && <ReferenceLine y={0} stroke="var(--border)" />}
              {tooltip}
              <Line dataKey={`${c.key}A`} stroke={A_COLOUR} strokeWidth={1.75} dot={false} isAnimationActive={false} />
              <Line dataKey={`${c.key}B`} stroke={B_COLOUR} strokeWidth={1.75} dot={false} isAnimationActive={false} />
            </LineChart>
          </ChartContainer>
        </div>
      ))}
      <span className="self-end text-xs text-muted-foreground">
        {unit === "m" ? "distance from the start line along lap A" : "share of the lap"}
      </span>
    </div>
  );
});
