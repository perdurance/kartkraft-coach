"use client";

import { createContext, useContext, useEffect, useState } from "react";
import { useTelemetry } from "@/components/dashboard/telemetry-context";
import type { EngineerReport } from "@/lib/pitwall";

export type EngineerState = {
  /** `unreachable` keeps the last report on screen, so a short outage does not blank the wall. */
  phase: "loading" | "ready" | "unreachable";
  report: EngineerReport | null;
  /** The HTTP status or network failure of the last failed fetch. */
  problem: string | null;
};

const RETRY_MS = 3000;
const EngineerContext = createContext<EngineerState>({ phase: "loading", report: null, problem: null });

/**
 * Fetches the pit-wall report once on load and again each time the stream's `debrief` number goes up.
 * It lives beside the live store, not in it, so the live page at `/` does not fetch reports it never shows.
 */
export function EngineerProvider({ children }: { children: React.ReactNode }) {
  const { event } = useTelemetry();
  const version = event?.debrief ?? null;
  const [state, setState] = useState<EngineerState>({ phase: "loading", report: null, problem: null });
  const [retry, setRetry] = useState(0);

  useEffect(() => {
    const abort = new AbortController();
    let timer: ReturnType<typeof setTimeout> | undefined;
    fetch("/api/engineer", { cache: "no-store", signal: abort.signal })
      .then(async (response) => {
        if (!response.ok) throw new Error(response.status === 502 ? "recorder unreachable" : `recorder answered ${response.status}`);
        const report = (await response.json()) as EngineerReport;
        setState({ phase: "ready", report, problem: null });
      })
      .catch((error: unknown) => {
        if (abort.signal.aborted) return;
        const problem = error instanceof Error ? error.message : "recorder unreachable";
        setState((s) => ({ ...s, phase: "unreachable", problem }));
        timer = setTimeout(() => setRetry((n) => n + 1), RETRY_MS);
      });
    return () => {
      abort.abort();
      clearTimeout(timer);
    };
  }, [version, retry]);

  return <EngineerContext.Provider value={state}>{children}</EngineerContext.Provider>;
}

/** The newest pit-wall report and whether the recorder answered. */
export function useEngineer(): EngineerState {
  return useContext(EngineerContext);
}
