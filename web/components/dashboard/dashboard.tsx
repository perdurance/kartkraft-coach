"use client";

import { DebriefCard } from "./debrief";
import { GripCircle } from "./grip-circle";
import { Header } from "./header";
import { Hero } from "./hero";
import { Inputs } from "./inputs";
import { Laps } from "./laps";
import { TelemetryProvider } from "./telemetry-context";
import { TraceChart } from "./trace-chart";
import { TrackMap } from "./track-map";
import { Tyres } from "./tyres";

/** The whole live page: three columns on wide screens, one on phones. */
export function Dashboard() {
  return (
    <TelemetryProvider>
      <Header />
      <main className="mx-auto grid max-w-2xl gap-4 p-4 sm:p-6 xl:max-w-none xl:grid-cols-[minmax(0,1fr)_minmax(0,1.25fr)_minmax(0,1fr)] xl:items-start">
        {/* On phones the columns dissolve and `order` puts grip right after speed. */}
        <div className="contents xl:flex xl:flex-col xl:gap-4">
          <div className="order-1">
            <Hero />
          </div>
          <div className="order-3">
            <Inputs />
          </div>
          <div className="order-7">
            <Tyres />
          </div>
        </div>
        <div className="contents xl:flex xl:flex-col xl:gap-4">
          <div className="order-2">
            <GripCircle />
          </div>
          <div className="order-6">
            <TraceChart />
          </div>
        </div>
        <div className="contents xl:flex xl:flex-col xl:gap-4">
          <div className="order-4">
            <TrackMap />
          </div>
          <div className="order-5">
            <DebriefCard />
          </div>
          <div className="order-8">
            <Laps />
          </div>
        </div>
      </main>
    </TelemetryProvider>
  );
}
