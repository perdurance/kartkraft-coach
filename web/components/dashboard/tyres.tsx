"use client";

import { TriangleAlert } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { C, ramp } from "@/lib/colours";
import { finite } from "@/lib/telemetry";
import { useTelemetry } from "./telemetry-context";

const SLIP_STOPS = ["#353a41", "#7a6533", C.limit] as const;
const SLIP_FULL = 10;

/** Tyres in the order the recorder sends them, with their place in the drawing. */
const TYRES = [
  { name: "rear left", x: 34, y: 142, w: 34, h: 50, side: "left" },
  { name: "front left", x: 44, y: 22, w: 26, h: 44, side: "left" },
  { name: "front right", x: 230, y: 22, w: 26, h: 44, side: "right" },
  { name: "rear right", x: 232, y: 142, w: 34, h: 50, side: "right" },
] as const;

/** Four tyres in kart layout, coloured by slip angle; all red while the kart is off the track. */
export function Tyres() {
  const { event: d } = useTelemetry();
  const live = !!d?.live && finite(d.speed);
  const slip = live ? (d.slip ?? []) : [];
  const off = live ? (d.off ?? 0) : 0;

  return (
    <Card>
      <CardHeader>
        <CardTitle className="font-wide text-lg font-semibold tracking-tight">Tyres</CardTitle>
        <CardDescription>
          Slip angle: the angle between where the tyre points and where it goes. Red tyres are on grass, gravel or
          sand.
        </CardDescription>
        {off > 0 && (
          <CardAction>
            <Badge className="bg-brake/15 text-brake">
              <TriangleAlert />
              {off} {off === 1 ? "wheel" : "wheels"} off the track
            </Badge>
          </CardAction>
        )}
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        <svg viewBox="-36 0 372 214" className="mx-auto w-full max-w-[20rem]" role="img" aria-label="Slip angle of each tyre">
          <g stroke={C.axis} strokeWidth="3" fill="none" strokeLinecap="round" strokeLinejoin="round">
            <path d="M 70 44 L 230 44 M 68 167 L 232 167 M 110 44 L 96 167 M 190 44 L 204 167" />
            <path d="M 112 12 L 188 12" />
            <rect x="122" y="96" width="56" height="62" rx="16" fill={C.raised} />
          </g>
          {TYRES.map((t, i) => {
            const v = slip[i];
            const a = finite(v) ? Math.abs(v) : null;
            const fill = off > 0 ? C.brake : a == null ? C.raised : ramp(SLIP_STOPS, a / SLIP_FULL);
            const tx = t.side === "left" ? t.x - 10 : t.x + t.w + 10;
            return (
              <g key={t.name}>
                <rect x={t.x} y={t.y} width={t.w} height={t.h} rx="7" fill={fill}>
                  <title>{`${t.name}: ${a == null ? "no data" : `${a.toFixed(1)}°`}`}</title>
                </rect>
                <text
                  x={tx}
                  y={t.y + t.h / 2 + 6}
                  textAnchor={t.side === "left" ? "end" : "start"}
                  className="fill-foreground text-[17px] font-semibold tabular-nums"
                >
                  {a == null ? "–" : `${a.toFixed(1)}°`}
                </text>
              </g>
            );
          })}
        </svg>
        <div className="flex items-center justify-center gap-2 text-xs text-muted-foreground tabular-nums">
          <span>0°</span>
          <span
            className="h-1.5 w-24 rounded-full"
            style={{ background: `linear-gradient(90deg, ${SLIP_STOPS.join(", ")})` }}
            aria-hidden
          />
          <span>{SLIP_FULL}° or more</span>
        </div>
      </CardContent>
    </Card>
  );
}
