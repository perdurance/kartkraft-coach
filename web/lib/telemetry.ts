import type { Debrief } from "./debrief";

/** One Server-Sent Event from the recorder. Non-finite numbers arrive as `null`. */
export type LiveEvent = {
  live: boolean;
  /** The game is paused or stopped, but the session goes on; the driving fields are then absent. */
  paused?: boolean;
  track: string;
  envelope: (number | null)[];
  laps: (number | null)[];
  map: number;
  /** Goes up when a lap completes; then `/api/debrief` has new content. */
  debrief?: number;
  speed?: number | null;
  rpm?: number | null;
  gear?: number | null;
  throttle?: number | null;
  brake?: number | null;
  steer?: number | null;
  lap?: number | null;
  sector?: number | null;
  current?: number | null;
  last?: number | null;
  best?: number | null;
  g?: [number | null, number | null];
  slip?: (number | null)[];
  off?: number;
  pos?: [number | null, number | null];
  /** The pit wall's live timing: delta to the best lap (s, negative is faster), predicted lap time, and microsector colours so far. */
  pit?: LivePit;
};

/** `micro` holds one character per completed microsector: `p` purple, `g` green, `y` yellow, `n` no comparison. */
export type LivePit = { delta: number | null; predicted: number | null; micro: string; n: number };

export type Status = "connecting" | "live" | "paused" | "idle" | "reconnecting";

/** A map point: x and y in metres (screen axes, y down), and speed in km/h. */
export type MapPoint = [number, number, number];
export type TrailPoint = { t: number; x: number; y: number };
export type TracePoint = { t: number; speed: number; throttle: number; brake: number };

export type Snapshot = {
  status: Status;
  event: LiveEvent | null;
  /** Speed and pedals of the last 20 s, at most 10 points a second, `t` in seconds before now. */
  trace: TracePoint[];
  rpmMax: number;
  debrief: Debrief | null;
};

export const TRAIL_SECS = 3;
export const TRACE_SECS = 20;
const SNAPSHOT_MS = 100;
const TRACE_STEP_SECS = 0.1;
const STALL_MS = 5000;
const MAX_BACKOFF_MS = 10_000;

const finite = (v: number | null | undefined): v is number => typeof v === "number" && Number.isFinite(v);

/**
 * Holds the stream state outside React. Canvases read it every animation frame;
 * React components get a snapshot at most 10 times a second.
 */
export class TelemetryStore {
  status: Status = "connecting";
  latest: LiveEvent | null = null;
  trail: TrailPoint[] = [];
  trace: TracePoint[] = [];
  lastLap: MapPoint[] = [];
  currentLap: MapPoint[] = [];
  mapVersion = -1;
  debrief: Debrief | null = null;
  private debriefVersion = -1;
  private debriefRequest = 0;
  rpmMax = 0;
  /** While paused, the time the 20 s trace is drawn up to, so it stays still instead of scrolling away. */
  private frozenAt: number | null = null;

  private source: EventSource | null = null;
  private retries = 0;
  private retryTimer: ReturnType<typeof setTimeout> | null = null;
  private stallTimer: ReturnType<typeof setTimeout> | null = null;
  private notifyTimer: ReturnType<typeof setTimeout> | null = null;
  private listeners = new Set<() => void>();
  private snapshot: Snapshot = { status: "connecting", event: null, trace: [], rpmMax: 0, debrief: null };
  private mapRequest = 0;

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = () => this.snapshot;

  start() {
    this.open();
    return () => this.stop();
  }

  private stop() {
    this.source?.close();
    this.source = null;
    for (const t of [this.retryTimer, this.stallTimer, this.notifyTimer]) if (t) clearTimeout(t);
  }

  private open() {
    const source = new EventSource("/api/live");
    this.source = source;
    source.onopen = () => {
      this.retries = 0;
      this.watchStall();
    };
    source.onmessage = (message) => {
      this.watchStall();
      try {
        this.receive(JSON.parse(message.data) as LiveEvent);
      } catch (error) {
        console.warn("bad live event", error);
      }
    };
    source.onerror = () => {
      this.setStatus("reconnecting");
      // A non-200 answer closes an EventSource for good, so it must be replaced by hand.
      if (source.readyState === EventSource.CLOSED) this.reopenLater();
    };
  }

  private reopenLater() {
    this.source?.close();
    this.source = null;
    if (this.retryTimer) clearTimeout(this.retryTimer);
    const delay = Math.min(MAX_BACKOFF_MS, 500 * 2 ** this.retries++);
    this.retryTimer = setTimeout(() => this.open(), delay);
  }

  /** The recorder sends at least every 500 ms; silence for longer means a hung connection. */
  private watchStall() {
    if (this.stallTimer) clearTimeout(this.stallTimer);
    this.stallTimer = setTimeout(() => {
      this.setStatus("reconnecting");
      this.reopenLater();
    }, STALL_MS);
  }

  private receive(d: LiveEvent) {
    this.latest = d;
    const driving = d.live && finite(d.speed);
    const paused = !driving && isPaused(d);
    this.status = driving ? "live" : paused ? "paused" : "idle";
    const t = performance.now() / 1000;
    this.frozenAt = paused ? (this.frozenAt ?? this.trace[this.trace.length - 1]?.t ?? t) : null;

    if (driving) {
      const [x, y] = d.g ?? [null, null];
      if (finite(x) && finite(y)) this.trail.push({ t, x, y });
      const prev = this.trace[this.trace.length - 1];
      if (!prev || t - prev.t >= TRACE_STEP_SECS) {
        this.trace.push({ t, speed: d.speed ?? 0, throttle: d.throttle ?? 0, brake: d.brake ?? 0 });
      }
      if (finite(d.rpm)) this.rpmMax = Math.max(this.rpmMax, d.rpm);
    }
    while (this.trail.length && t - this.trail[0].t > TRAIL_SECS) this.trail.shift();
    while (!paused && this.trace.length && t - this.trace[0].t > TRACE_SECS) this.trace.shift();

    if (d.map !== this.mapVersion) {
      this.mapVersion = d.map;
      this.currentLap = [];
      void this.loadMap(d.map);
    }
    if (d.debrief != null && d.debrief !== this.debriefVersion) {
      this.debriefVersion = d.debrief;
      void this.loadDebrief();
    }
    const [px, py] = d.pos ?? [null, null];
    if (driving && finite(px) && finite(py)) {
      const p = this.currentLap[this.currentLap.length - 1];
      if (!p || Math.hypot(px - p[0], py - p[1]) > 0.5) this.currentLap.push([px, py, d.speed ?? 0]);
    }
    this.scheduleNotify();
  }

  private async loadMap(version: number) {
    const request = ++this.mapRequest;
    try {
      const response = await fetch("/api/map", { cache: "no-store" });
      if (!response.ok) throw new Error(`map ${response.status}`);
      const m = (await response.json()) as { version: number; last?: MapPoint[]; current?: MapPoint[] };
      if (request !== this.mapRequest) return;
      this.lastLap = (m.last ?? []).filter((p) => p.every(finite));
      if (m.version === version) this.currentLap = (m.current ?? []).filter((p) => p.every(finite)).concat(this.currentLap);
    } catch {
      // Forget the version so the next event asks again.
      if (request === this.mapRequest) setTimeout(() => (this.mapVersion = -1), 2000);
    }
  }

  private async loadDebrief() {
    const request = ++this.debriefRequest;
    try {
      const response = await fetch("/api/debrief", { cache: "no-store" });
      if (!response.ok) throw new Error(`debrief ${response.status}`);
      const debrief = (await response.json()) as Debrief;
      if (request !== this.debriefRequest) return;
      this.debrief = debrief;
      this.scheduleNotify();
    } catch {
      if (request === this.debriefRequest) setTimeout(() => (this.debriefVersion = -1), 2000);
    }
  }

  private setStatus(status: Status) {
    if (this.status === status) return;
    this.status = status;
    this.scheduleNotify();
  }

  private scheduleNotify() {
    if (this.notifyTimer) return;
    this.notifyTimer = setTimeout(() => {
      this.notifyTimer = null;
      const now = this.frozenAt ?? performance.now() / 1000;
      this.snapshot = {
        status: this.status,
        event: this.latest,
        trace: this.trace.map((p) => ({ ...p, t: p.t - now })),
        rpmMax: this.rpmMax,
        debrief: this.debrief,
      };
      for (const l of this.listeners) l();
    }, SNAPSHOT_MS);
  }
}

/**
 * True when the session goes on without driving. A recorder without the `paused` field
 * counts as paused while it still holds lap times, so the page does not go blank.
 */
function isPaused(d: LiveEvent): boolean {
  if (typeof d.paused === "boolean") return d.paused;
  return !d.live && d.laps.some((v) => finite(v) && v > 0);
}

/** The last completed lap time: the recorder's own value, or else the newest entry of the lap list. */
export function lastLapTime(d: LiveEvent | null): number | null {
  if (!d) return null;
  if (finite(d.last) && d.last > 0) return d.last;
  const v = d.laps[d.laps.length - 1];
  return finite(v) && v > 0 ? v : null;
}

/** Formats a lap time as `m:ss.mmm`, or a dash when there is none yet. */
export function lapTime(t: number | null | undefined): string {
  if (!finite(t) || t <= 0) return "–";
  const m = Math.floor(t / 60);
  const s = t - 60 * m;
  return m ? `${m}:${s.toFixed(3).padStart(6, "0")}` : s.toFixed(3);
}

/** Formats a time difference with its sign, using a true minus. */
export function signed(v: number, digits = 3): string {
  if (Math.abs(v) < 0.5 * 10 ** -digits) return (0).toFixed(digits);
  return (v > 0 ? "+" : "−") + Math.abs(v).toFixed(digits);
}

export { finite };
