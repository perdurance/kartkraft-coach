"use client";

import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { finite } from "@/lib/telemetry";
import { useTelemetry } from "./telemetry-context";

function Pedal({ label, value, colour }: { label: string; value: number; colour: string }) {
  const pct = Math.round(100 * Math.max(0, Math.min(1, value)));
  return (
    <div className="flex flex-col items-center gap-2">
      <div
        className="relative h-36 w-12 overflow-hidden rounded-lg bg-raised"
        role="meter"
        aria-label={label}
        aria-valuenow={pct}
        aria-valuemin={0}
        aria-valuemax={100}
      >
        <div
          className="absolute inset-x-0 bottom-0 rounded-lg transition-[height] duration-100 ease-linear"
          style={{ height: `${pct}%`, background: colour }}
        />
      </div>
      <span className="text-sm font-semibold tabular-nums">{pct} %</span>
      <span className="text-xs text-muted-foreground">{label}</span>
    </div>
  );
}

/** A kart wheel seen from the seat; it turns by the steering angle the game reports. */
function Wheel({ angle }: { angle: number }) {
  return (
    <svg viewBox="-60 -60 120 120" className="size-32 transition-transform duration-100 ease-linear" style={{ transform: `rotate(${angle}deg)` }} aria-hidden>
      <path
        d="M -52 -14 Q -56 -34 -36 -38 L 36 -38 Q 56 -34 52 -14 L 46 26 Q 42 42 26 40 L -26 40 Q -42 42 -46 26 Z"
        fill="none"
        stroke="currentColor"
        strokeWidth="9"
        strokeLinejoin="round"
      />
      <rect x="-16" y="-10" width="32" height="22" rx="6" fill="currentColor" opacity="0.85" />
      <path d="M -42 -2 L -16 0 M 42 -2 L 16 0" stroke="currentColor" strokeWidth="6" strokeLinecap="round" />
      <rect x="-2" y="-46" width="4" height="10" rx="1" fill="var(--limit)" />
    </svg>
  );
}

/** Throttle and brake as bars, and the steering wheel. */
export function Inputs() {
  const { event: d } = useTelemetry();
  const live = !!d?.live && finite(d.speed);
  const steer = live && finite(d.steer) ? d.steer : 0;

  return (
    <Card>
      <CardHeader>
        <CardTitle className="font-wide text-lg font-semibold tracking-tight">Pedals and steering</CardTitle>
      </CardHeader>
      <CardContent className="flex items-center justify-around gap-4">
        <div className="flex gap-5">
          <Pedal label="throttle" value={live ? (d.throttle ?? 0) : 0} colour="var(--throttle)" />
          <Pedal label="brake" value={live ? (d.brake ?? 0) : 0} colour="var(--brake)" />
        </div>
        <div className="flex flex-col items-center gap-2">
          <Wheel angle={steer} />
          <span className="text-sm font-semibold tabular-nums">{live ? `${signed1(steer)}°` : "–"}</span>
          <span className="text-xs text-muted-foreground">steering</span>
        </div>
      </CardContent>
    </Card>
  );
}

function signed1(v: number): string {
  const r = Math.round(v);
  return r > 0 ? `+${r}` : r < 0 ? `−${-r}` : "0";
}
