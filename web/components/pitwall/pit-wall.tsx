"use client";

import { SiteHeader } from "@/components/site-header";
import { TelemetryProvider, useTelemetry } from "@/components/dashboard/telemetry-context";
import { PW } from "@/lib/pitwall";
import type { Status } from "@/lib/telemetry";
import { Corners } from "./corners";
import { EngineerProvider, useEngineer } from "./engineer-context";
import { PitMap } from "./pit-map";
import { TeamRadio } from "./team-radio";
import { TelemetryOverlay } from "./telemetry-overlay";
import { TimingHeader } from "./timing-header";
import { TimingScreen } from "./timing-screen";

const VARS = Object.fromEntries(Object.entries(PW).map(([k, v]) => [`--pw-${k}`, v])) as React.CSSProperties;

const STATUS: Record<Status, { text: string; colour: string }> = {
  live: { text: "Live", colour: PW.green },
  paused: { text: "Paused", colour: PW.purple },
  idle: { text: "Waiting for the game", colour: PW.dim },
  connecting: { text: "Connecting", colour: PW.dim },
  reconnecting: { text: "No recorder", colour: PW.red },
};

/** The state of the live stream, so an empty wall is never mistaken for a quiet one. */
function Status() {
  const { status, event } = useTelemetry();
  const s = STATUS[status];
  return (
    <>
      <h1 className="sr-only">Pit wall</h1>
      {event?.track && <span className="text-(--pw-dim)">{event.track}</span>}
      <span className="ml-auto flex h-8 items-center gap-2 border px-3 text-sm font-bold tracking-[0.12em] uppercase" style={{ borderColor: s.colour, color: s.colour }} aria-live="polite">
        <span className={`size-2 ${status === "live" ? "animate-pulse" : ""}`} style={{ background: s.colour }} aria-hidden />
        {s.text}
      </span>
    </>
  );
}

/** A full-width line above the wall when the recorder does not answer or there are not enough laps to compare. */
function Notice() {
  const { phase, report, problem } = useEngineer();
  const { status } = useTelemetry();
  if (phase === "unreachable" || status === "reconnecting") {
    return (
      <p className="border border-(--pw-red) bg-(--pw-red)/10 px-4 py-3 text-base text-(--pw-ink)" role="alert">
        <strong className="mr-2 tracking-[0.12em] text-(--pw-red) uppercase">Recorder unreachable.</strong>
        {problem && problem !== "recorder unreachable" ? `The last request failed: ${problem}. ` : ""}Start the recorder or check RECORDER_URL. The wall reconnects by itself.
        {report ? " The data below is from before the connection dropped." : ""}
      </p>
    );
  }
  if (phase === "ready" && (report?.laps ?? 0) < 2) {
    return (
      <p className="border border-(--pw-yellow)/70 bg-(--pw-yellow)/10 px-4 py-3 text-lg text-(--pw-ink)">
        <strong className="mr-2 tracking-[0.12em] text-(--pw-yellow) uppercase">Drive two laps.</strong>
        {report?.laps === 1
          ? "One lap done. After the next one, the engineer compares it with this one, corner by corner."
          : "The engineer needs two timed laps to compare one with the other."}
      </p>
    );
  }
  return null;
}

/**
 * The pit wall: a dense timing and race-engineer screen for a second monitor, read between laps.
 * One column on phones; on a 1920 px screen timing, map and radio sit side by side above the corners.
 */
export function PitWall() {
  return (
    <TelemetryProvider>
      <EngineerProvider>
        <div className="min-h-dvh bg-(--pw-black) text-(--pw-ink)" style={VARS}>
          <SiteHeader>
            <Status />
          </SiteHeader>
          <main className="flex flex-col gap-3 p-3 sm:p-4 xl:px-6">
            <Notice />
            <TimingHeader />
            <div className="grid gap-3 xl:grid-cols-[minmax(0,1.05fr)_minmax(0,1fr)_minmax(0,1fr)]">
              <TimingScreen />
              <PitMap />
              <TeamRadio />
            </div>
            <Corners />
            <TelemetryOverlay />
          </main>
        </div>
      </EngineerProvider>
    </TelemetryProvider>
  );
}
