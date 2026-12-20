"use client";

import { Area, AreaChart, CartesianGrid, Line, LineChart, XAxis, YAxis } from "recharts";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart";
import { TRACE_SECS } from "@/lib/telemetry";
import { useTelemetry } from "./telemetry-context";

const speedConfig = { speed: { label: "Speed", color: "var(--foreground)" } } satisfies ChartConfig;
const pedalConfig = {
  throttle: { label: "Throttle", color: "var(--throttle)" },
  brake: { label: "Brake", color: "var(--brake)" },
} satisfies ChartConfig;

const TICKS = [-20, -15, -10, -5, 0];
const ago = (t: number) => (Math.round(t) === 0 ? "now" : `${Math.round(-t)} s ago`);
const beforeStop = (t: number) => (Math.round(t) === 0 ? "stopped" : `${Math.round(-t)} s before`);
const xAxis = (hide: boolean, format: (t: number) => string) => (
  <XAxis
    dataKey="t"
    type="number"
    domain={[-TRACE_SECS, 0]}
    ticks={TICKS}
    tickFormatter={format}
    tickLine={false}
    axisLine={false}
    tickMargin={8}
    hide={hide}
    allowDataOverflow
  />
);

function Key({ colour, label }: { colour: string; label: string }) {
  return (
    <span className="flex items-center gap-1.5">
      <span className="h-2.5 w-2.5 rounded-sm" style={{ background: colour }} aria-hidden />
      {label}
    </span>
  );
}

/**
 * Speed and pedals over the last 20 s, as two plots on one time axis.
 * Speed (km/h) and pedals (0–100 %) have different scales, so they do not share a y-axis.
 */
export function TraceChart() {
  const { trace, status } = useTelemetry();
  const paused = status === "paused";
  const empty = trace.length < 2;
  const when = paused ? beforeStop : ago;
  const data = trace.map((p) => ({
    t: p.t,
    speed: Math.round(p.speed),
    throttle: Math.round(p.throttle * 100),
    brake: Math.round(p.brake * 100),
  }));

  return (
    <Card>
      <CardHeader>
        <CardTitle className="font-wide text-lg font-semibold tracking-tight">Last 20 seconds</CardTitle>
        <CardDescription>
          {paused && !empty
            ? "Paused: the 20 seconds before you stopped. Speed on top, pedals below."
            : "Speed on top, pedals below, on the same time line."}
        </CardDescription>
      </CardHeader>
      <CardContent className="relative flex flex-col gap-1">
        <span className="text-xs text-muted-foreground">Speed, km/h</span>
        <ChartContainer config={speedConfig} className="aspect-auto h-36 w-full">
          <LineChart data={data} syncId="trace" margin={{ top: 6, right: 8, bottom: 0, left: 0 }}>
            <CartesianGrid vertical={false} stroke="var(--border)" />
            {xAxis(true, when)}
            <YAxis width={34} tickLine={false} axisLine={false} domain={[0, "auto"]} tickCount={4} />
            <ChartTooltip
              cursor={{ stroke: "var(--muted-foreground)", strokeWidth: 1 }}
              content={<ChartTooltipContent labelFormatter={(_, p) => when(p?.[0]?.payload?.t ?? 0)} />}
            />
            <Line
              dataKey="speed"
              stroke="var(--color-speed)"
              strokeWidth={2}
              dot={false}
              isAnimationActive={false}
              strokeLinejoin="round"
            />
          </LineChart>
        </ChartContainer>
        <div className="mt-2 flex items-center gap-4 text-xs text-muted-foreground">
          <span>Pedals, %</span>
          <Key colour="var(--throttle)" label="throttle" />
          <Key colour="var(--brake)" label="brake" />
        </div>
        <ChartContainer config={pedalConfig} className="aspect-auto h-28 w-full">
          <AreaChart data={data} syncId="trace" margin={{ top: 6, right: 8, bottom: 0, left: 0 }}>
            <CartesianGrid vertical={false} stroke="var(--border)" />
            {xAxis(false, when)}
            <YAxis width={34} tickLine={false} axisLine={false} domain={[0, 100]} ticks={[0, 50, 100]} />
            <ChartTooltip
              cursor={{ stroke: "var(--muted-foreground)", strokeWidth: 1 }}
              content={<ChartTooltipContent labelFormatter={(_, p) => when(p?.[0]?.payload?.t ?? 0)} />}
            />
            <Area
              dataKey="throttle"
              type="linear"
              stroke="var(--color-throttle)"
              fill="var(--color-throttle)"
              fillOpacity={0.18}
              strokeWidth={2}
              isAnimationActive={false}
            />
            <Area
              dataKey="brake"
              type="linear"
              stroke="var(--color-brake)"
              fill="var(--color-brake)"
              fillOpacity={0.22}
              strokeWidth={2}
              isAnimationActive={false}
            />
          </AreaChart>
        </ChartContainer>
        {empty && (
          <div className="absolute inset-0 grid place-items-center text-sm text-muted-foreground">
            {paused ? "Paused. The trace starts again when you drive." : "The trace starts when you drive."}
          </div>
        )}
      </CardContent>
    </Card>
  );
}
