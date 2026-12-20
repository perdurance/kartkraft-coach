"use client";

import { createContext, useContext, useEffect, useState, useSyncExternalStore } from "react";
import { TelemetryStore, type Snapshot } from "@/lib/telemetry";

const StoreContext = createContext<TelemetryStore | null>(null);
const EMPTY: Snapshot = { status: "connecting", event: null, trace: [], rpmMax: 0, debrief: null };

/** Opens the one live stream of the page and shares it with every panel. */
export function TelemetryProvider({ children }: { children: React.ReactNode }) {
  const [store] = useState(() => new TelemetryStore());
  useEffect(() => store.start(), [store]);
  return <StoreContext.Provider value={store}>{children}</StoreContext.Provider>;
}

/** The store itself, for animation loops that read it every frame. */
export function useTelemetryStore(): TelemetryStore {
  const store = useContext(StoreContext);
  if (!store) throw new Error("useTelemetryStore needs a TelemetryProvider");
  return store;
}

/** A snapshot of the stream that changes at most 10 times a second. */
export function useTelemetry(): Snapshot {
  const store = useTelemetryStore();
  return useSyncExternalStore(store.subscribe, store.getSnapshot, () => EMPTY);
}
