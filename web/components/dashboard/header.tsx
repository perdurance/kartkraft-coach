"use client";

import { Badge } from "@/components/ui/badge";
import type { Status } from "@/lib/telemetry";
import { useTelemetry } from "./telemetry-context";

const STATUS: Record<Status, { text: string; className: string; dot: string }> = {
  live: { text: "LIVE", className: "bg-throttle/15 text-throttle", dot: "bg-throttle animate-pulse" },
  idle: { text: "Waiting for the game", className: "bg-raised text-muted-foreground", dot: "bg-muted-foreground" },
  connecting: { text: "Connecting", className: "bg-raised text-muted-foreground", dot: "bg-muted-foreground" },
  reconnecting: { text: "Reconnecting", className: "bg-limit/15 text-limit", dot: "bg-limit" },
};

/** Title, track and the state of the live stream. */
export function Header() {
  const { status, event } = useTelemetry();
  const s = STATUS[status];
  return (
    <header className="flex flex-wrap items-center gap-x-5 gap-y-2 px-4 pt-5 pb-1 sm:px-6">
      <h1 className="font-wide text-xl font-extrabold tracking-tight">KartKraft live</h1>
      {event?.track && <span className="text-muted-foreground">{event.track}</span>}
      <Badge className={`ml-auto h-7 gap-2 px-3 text-sm ${s.className}`} aria-live="polite">
        <span className={`size-2 rounded-full ${s.dot}`} aria-hidden />
        {s.text}
      </Badge>
    </header>
  );
}
