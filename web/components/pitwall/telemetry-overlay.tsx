"use client";

import { useMemo } from "react";
import { Area, AreaChart, CartesianGrid, Line, LineChart, ReferenceArea, ReferenceLine, XAxis, YAxis } from "recharts";
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart";
import { hasReference, PW, type EngineerReport } from "@/lib/pitwall";
import { useEngineer } from "./engineer-context";
import { Empty, Label, Panel } from "./frame";

const speedConfig = {
  last: { label: "Last lap", color: PW.ink },
  reference: { label: "Reference", color: PW.reference },
} satisfies ChartConfig;
const pedalConfig = {
  throttle: { label: "Throttle, last", color: PW.throttle },
  throttleRef: { label: "Throttle, reference", color: PW.throttle },
  brake: { label: "Brake, last", color: PW.brake },
  brakeRef: { label: "Brake, reference", color: PW.brake },
} satisfies ChartConfig;
const deltaConfig = { delta: { label: "Delta", color: PW.ink } } satisfies ChartConfig;

const MARGIN = { top: 22, right: 12, bottom: 0, left: 0 };

function rows(r: EngineerReport) {
  const t = r.traces!;
  const len = r.length_m ?? 1;
  return t.pos.map((p, i) => ({
    d: Math.round(p * len),
    last: Math.round(t.last.speed[i] * 10) / 10,
    reference: Math.round(t.reference.speed[i] * 10) / 10,
    throttle: Math.round(t.last.throttle[i] * 100),
    throttleRef: Math.round(t.reference.throttle[i] * 100),
    brake: Math.round(t.last.brake[i] * 100),
    brakeRef: Math.round(t.reference.brake[i] * 100),
    delta: Math.round(t.delta[i] * 1000) / 1000,
  }));
}

/**
 * Last lap against the reference over distance: speed, then pedals, then the running delta.
 * Corners are drawn as alternating bands, because their spans touch end to end and would otherwise shade everything.
 */
export function TelemetryOverlay() {
  const { report } = useEngineer();
  const data = useMemo(() => (hasReference(report) ? rows(report) : []), [report]);

  if (!hasReference(report) || !data.length) {
    return (
      <Panel title="Telemetry">
        <Empty>Drive two laps. The overlay compares your last lap with your best lap before it.</Empty>
      </Panel>
    );
  }

  const len = report.length_m ?? 1;
  const corners = report.corners ?? [];
  const sectors = (report.layout?.sectors ?? []).slice(1, -1);
  const xDomain: [number, number] = [0, Math.round(len)];
  const ds = data.map((p) => p.delta);
  const [lo, hi] = [Math.min(0, ...ds), Math.max(0, ...ds)];
  const zero = hi - lo > 0 ? hi / (hi - lo) : 0.5;
  const speeds = data.flatMap((p) => [p.last, p.reference]);
  const vLo = Math.max(0, Math.floor((Math.min(...speeds) - 2) / 20) * 20);
  const vHi = Math.ceil((Math.max(...speeds) + 2) / 20) * 20;
  const vTicks = Array.from({ length: (vHi - vLo) / 20 + 1 }, (_, i) => vLo + 20 * i);
  const dTicks = [...new Set([lo, 0, hi].map((v) => Math.round(v * 10) / 10))];

  const marks = (top: boolean) => (
    <>
      {corners.map((c, i) =>
        i % 2 === 0 ? (
          <ReferenceArea key={`a${c.n}`} x1={c.start * len} x2={c.end * len} fill={PW.ink} fillOpacity={0.035} stroke="none" ifOverflow="hidden" />
        ) : null,
      )}
      {corners.map((c) => (
        <ReferenceLine
          key={`c${c.n}`}
          x={c.frac * len}
          stroke={PW.faint}
          strokeDasharray="2 4"
          label={top ? { value: `T${c.n}`, position: "top", fill: PW.ink, fontSize: 13, fontWeight: 800 } : undefined}
        />
      ))}
      {sectors.map((f, i) => (
        <ReferenceLine
          key={`s${i}`}
          x={f * len}
          stroke={PW.dim}
          strokeWidth={1.5}
          label={top ? { value: `S${i + 2}`, position: "insideTopLeft", fill: PW.dim, fontSize: 12, fontWeight: 700 } : undefined}
        />
      ))}
    </>
  );
  const xAxis = (show: boolean) => (
    <XAxis
      dataKey="d"
      type="number"
      domain={xDomain}
      allowDataOverflow
      tickLine={false}
      axisLine={false}
      tickMargin={6}
      hide={!show}
      tickFormatter={(d: number) => `${d} m`}
    />
  );
  const tooltip = <ChartTooltip cursor={{ stroke: PW.dim }} content={<ChartTooltipContent labelFormatter={(_, p) => `${p?.[0]?.payload?.d ?? 0} m`} />} />;

  return (
    <Panel
      title="Telemetry"
      aside={
        <span className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs font-semibold tracking-[0.12em] text-(--pw-dim) uppercase">
          <span className="flex items-center gap-2">
            <span className="h-0.5 w-5 bg-(--pw-ink)" aria-hidden />
            Lap {report.last?.lap}
          </span>
          <span className="flex items-center gap-2">
            <span className="h-0 w-5 border-t-2 border-dashed border-(--pw-reference)" aria-hidden />
            Reference, lap {report.reference.lap}
          </span>
        </span>
      }
    >
      <div className="flex flex-col gap-1 p-3 sm:p-4">
        <Label>Speed, km/h</Label>
        <ChartContainer config={speedConfig} className="aspect-auto h-56 w-full xl:h-64">
          <LineChart data={data} syncId="pit" margin={MARGIN}>
            <CartesianGrid vertical={false} stroke={PW.rule} />
            {marks(true)}
            {xAxis(false)}
            <YAxis width={38} tickLine={false} axisLine={false} domain={[vLo, vHi]} ticks={vTicks} />
            {tooltip}
            <Line dataKey="reference" stroke={PW.reference} strokeWidth={2} strokeDasharray="6 4" dot={false} isAnimationActive={false} />
            <Line dataKey="last" stroke={PW.ink} strokeWidth={2.25} dot={false} isAnimationActive={false} />
          </LineChart>
        </ChartContainer>

        <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1">
          <Label>Pedals, %</Label>
          <span className="text-xs text-(--pw-dim)">throttle green, brake red; solid last lap, dashed reference</span>
        </div>
        <ChartContainer config={pedalConfig} className="aspect-auto h-28 w-full xl:h-32">
          <LineChart data={data} syncId="pit" margin={{ ...MARGIN, top: 6 }}>
            <CartesianGrid vertical={false} stroke={PW.rule} />
            {marks(false)}
            {xAxis(false)}
            <YAxis width={38} tickLine={false} axisLine={false} domain={[0, 100]} ticks={[0, 50, 100]} />
            {tooltip}
            <Line dataKey="throttleRef" stroke={PW.throttle} strokeOpacity={0.6} strokeDasharray="5 4" strokeWidth={1.5} dot={false} isAnimationActive={false} />
            <Line dataKey="brakeRef" stroke={PW.brake} strokeOpacity={0.6} strokeDasharray="5 4" strokeWidth={1.5} dot={false} isAnimationActive={false} />
            <Line dataKey="throttle" stroke={PW.throttle} strokeWidth={2} dot={false} isAnimationActive={false} />
            <Line dataKey="brake" stroke={PW.brake} strokeWidth={2} dot={false} isAnimationActive={false} />
          </LineChart>
        </ChartContainer>

        <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1">
          <Label>Delta, s</Label>
          <span className="text-xs text-(--pw-dim)">running gap to the reference: up and red is time lost, down and green is time won</span>
        </div>
        <ChartContainer config={deltaConfig} className="aspect-auto h-32 w-full xl:h-36">
          <AreaChart data={data} syncId="pit" margin={{ ...MARGIN, top: 6 }}>
            <defs>
              <linearGradient id="pit-delta-stroke" x1="0" y1="0" x2="0" y2="1">
                <stop offset={zero} stopColor={PW.red} />
                <stop offset={zero} stopColor={PW.green} />
              </linearGradient>
              <linearGradient id="pit-delta-fill" x1="0" y1="0" x2="0" y2="1">
                <stop offset={zero} stopColor={PW.red} stopOpacity={0.25} />
                <stop offset={zero} stopColor={PW.green} stopOpacity={0.25} />
              </linearGradient>
            </defs>
            <CartesianGrid vertical={false} stroke={PW.rule} />
            {marks(false)}
            {xAxis(true)}
            <YAxis width={38} tickLine={false} axisLine={false} domain={[lo, hi]} ticks={dTicks} tickFormatter={(v: number) => v.toFixed(1)} />
            <ReferenceLine y={0} stroke={PW.dim} />
            {tooltip}
            <Area dataKey="delta" type="linear" baseValue={0} stroke="url(#pit-delta-stroke)" fill="url(#pit-delta-fill)" strokeWidth={2} isAnimationActive={false} />
          </AreaChart>
        </ChartContainer>
      </div>
    </Panel>
  );
}
