import { useEffect, useState } from "react";

type Num = number | null;

/** One track in the lap history. */
export type TrackSummary = {
  track: string;
  laps: number;
  sessions: number;
  best_s: Num;
  best_lap_id: Num;
  last_driven: string | null;
};

/** One saved lap without its telemetry. */
export type LapSummary = {
  id: number;
  session_id: number;
  session_started: string;
  number: number;
  time_s: Num;
  game_best_s: Num;
  length_m: Num;
};

/** One saved lap with its telemetry; every array shares the index of `pos`, the fraction of the lap. */
export type LapDetail = LapSummary & {
  track: string;
  pos: Num[];
  t: Num[];
  speed: Num[];
  throttle: Num[];
  brake: Num[];
  steer: Num[];
  lat_g: Num[];
  lon_g: Num[];
  x: Num[];
  y: Num[];
};

/** The best lap of one session. */
export type SessionBest = { session_id: number; started_at: string; best_s: Num; laps: number };

/** A history request as the page shows it; `at` is when the answer came, for "3 days ago". */
export type Loaded<T> =
  | { state: "loading" }
  | { state: "ok"; data: T; at: number }
  | { state: "no-database" }
  | { state: "database-down" }
  | { state: "unreachable" }
  | { state: "missing" }
  | { state: "error"; status: number };

const lapCache = new Map<string, unknown>();

async function load<T>(path: string): Promise<Loaded<T>> {
  const cached = lapCache.get(path);
  if (cached) return { state: "ok", data: cached as T, at: Date.now() };
  let response: Response;
  try {
    response = await fetch(path, { cache: "no-store" });
  } catch {
    return { state: "unreachable" };
  }
  if (response.status === 503) {
    const body = (await response.json().catch(() => null)) as { error?: string } | null;
    return body?.error === "no database" ? { state: "no-database" } : { state: "database-down" };
  }
  if (response.status === 502) return { state: "unreachable" };
  if (response.status === 404) return { state: "missing" };
  if (!response.ok) return { state: "error", status: response.status };
  try {
    const data = (await response.json()) as T;
    if (path.startsWith("/api/history/lap/")) lapCache.set(path, data);
    return { state: "ok", data, at: Date.now() };
  } catch {
    return { state: "error", status: response.status };
  }
}

/**
 * Fetches one `/api/history/...` path in the browser and refetches when the path changes.
 * Saved laps never change, so lap details are kept for the life of the page. A null path loads nothing.
 */
export function useHistory<T>(path: string | null): Loaded<T> {
  const [result, setResult] = useState<{ path: string; value: Loaded<T> } | null>(null);
  useEffect(() => {
    if (!path) return;
    let current = true;
    void load<T>(path).then((value) => {
      if (current) setResult({ path, value });
    });
    return () => {
      current = false;
    };
  }, [path]);
  return path && result?.path === path ? result.value : { state: "loading" };
}

/** True when the game's own best time was slower than this lap, so the game did not count the lap. */
export function notCounted(lap: LapSummary): boolean {
  return lap.time_s != null && lap.game_best_s != null && lap.game_best_s > lap.time_s + 0.001;
}

const DATE = new Intl.DateTimeFormat("en-GB", { weekday: "short", day: "numeric", month: "short", year: "numeric" });
const DATE_TIME = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
});
const SHORT = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short" });
const RELATIVE = new Intl.RelativeTimeFormat("en", { numeric: "auto" });

/** "Sat, 19 Dec 2026". */
export const longDate = (iso: string) => DATE.format(new Date(iso));
/** "19 Dec, 18:30", in the browser's time zone. */
export const dateTime = (iso: string) => DATE_TIME.format(new Date(iso));
/** "19 Dec". */
export const shortDate = (iso: string) => SHORT.format(new Date(iso));

/** "today", "yesterday", "3 days ago", "2 months ago" from `now`. */
export function relative(iso: string, now: number): string {
  const days = Math.round((new Date(iso).setHours(0, 0, 0, 0) - new Date(now).setHours(0, 0, 0, 0)) / 86_400_000);
  if (Math.abs(days) < 14) return RELATIVE.format(days, "day");
  if (Math.abs(days) < 60) return RELATIVE.format(Math.round(days / 7), "week");
  return RELATIVE.format(Math.round(days / 30), "month");
}
