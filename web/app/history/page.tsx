import type { Metadata } from "next";
import { SiteHeader } from "@/components/site-header";
import { TrackList } from "@/components/history/track-list";

export const metadata: Metadata = { title: "Lap history · KartKraft coach" };

export default function HistoryPage() {
  return (
    <>
      <SiteHeader />
      <main className="mx-auto flex max-w-7xl flex-col gap-5 p-4 sm:p-6">
        <div className="flex flex-col gap-1">
          <h1 className="font-wide text-2xl font-bold tracking-tight">Your tracks</h1>
          <p className="text-muted-foreground">Every track you have saved laps on. Open one to see your progress and compare laps.</p>
        </div>
        <TrackList />
      </main>
    </>
  );
}
