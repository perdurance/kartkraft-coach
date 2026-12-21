import { finite } from "./telemetry";

export type LapTime = { lap: number; time: number };

/** One character per sector or microsector: purple, green, yellow, or no comparison yet. */
export type Mark = "p" | "g" | "y" | "n";

export type HistoryLap = {
  lap: number;
  time: number;
  sectors: number[];
  sector_status: string;
  micro_status: string;
  micro: number[];
};

export type Channel = {
  speed: number[];
  throttle: number[];
  brake: number[];
  steer: number[];
  x: number[];
  y: number[];
};

/** One lap's pass through a corner. Times in seconds, distances in metres from the apex, `null` when it never happened. */
export type CornerPass = {
  lap: number;
  time: number;
  entry: number;
  exit: number;
  entry_kmh: number;
  min_kmh: number;
  exit_kmh: number;
  brake_m: number | null;
  brake_max: number;
  turn_in_m: number | null;
  full_m: number | null;
};

export type Tradeoff = { kind: "this_lap" | "pattern"; text: string; entry?: number; exit?: number; r?: number };

/** Offsets in metres, positive toward the inside; both paths are aligned so the compared apex is at (0, 0). */
export type RacingLine = {
  against: number;
  turn_in: number | null;
  apex: number | null;
  exit: number | null;
  reference: [number, number][];
  last: [number, number][];
};

/** A real turn of a known circuit; flat-out turns are here but have no `Corner` of their own. */
export type Turn = { n: number; dir: "left" | "right"; frac: number };

export type Corner = {
  n: number;
  /** First and last turn whose time counts in this corner. */
  from?: number;
  to?: number;
  dir: "left" | "right";
  frac: number;
  start: number;
  end: number;
  last: CornerPass;
  reference: CornerPass;
  fastest: CornerPass;
  gain: number;
  to_fastest: number;
  tradeoff: Tradeoff | null;
  linked?: { next: number; r: number; text: string } | null;
  model: string;
  line?: RacingLine | null;
  advice: string[];
};

export type RadioKind = "lap" | "best" | "loss" | "gain" | "tradeoff" | "info";
export type RadioMessage = { kind: RadioKind; corner: number | null; text: string; speech: string };

/**
 * The recorder's `/live/engineer`. Before the first lap only `version` and `laps` are present;
 * after the first lap `reference` is `null` and the comparisons are against the lap itself.
 */
export type EngineerReport = {
  version: number;
  laps: number;
  last?: LapTime;
  best?: LapTime;
  reference?: LapTime | null;
  theoretical?: number;
  length_m?: number;
  layout?: { sectors: number[]; micro: number[]; micro_sector: number[] };
  history?: HistoryLap[];
  session_micro?: number[];
  session_sectors?: number[];
  traces?: { pos: number[]; last: Channel; reference: Channel; delta: number[] };
  /** Empty on a circuit whose turn numbers are not known. */
  turns?: Turn[];
  corners?: Corner[];
  radio?: RadioMessage[];
};

/** F1 timing colours. Purple is the session's best, green beats the reference lap, yellow does not. */
export const PW = {
  black: "#000000",
  panel: "#0d0e10",
  rule: "#272a30",
  ink: "#f4f4f2",
  dim: "#a2a7af",
  faint: "#62676f",
  purple: "#b46cff",
  green: "#2bd46d",
  yellow: "#f2cf1d",
  red: "#ff4438",
  none: "#33363c",
  reference: "#58c4f6",
  throttle: "#19a98f",
  brake: "#f25a4e",
} as const;

/** The F1 colour of one status character; anything without a comparison stays dark grey. */
export function markColour(m: string | undefined): string {
  if (m === "p") return PW.purple;
  if (m === "g") return PW.green;
  if (m === "y") return PW.yellow;
  return PW.none;
}

/** A time difference coloured the F1 way: green when it saves time, red when it costs time. */
export function gainColour(v: number | null | undefined, noise = 0.02): string {
  if (!finite(v) || Math.abs(v) < noise) return PW.dim;
  return v < 0 ? PW.green : PW.red;
}

/** The report has enough data for comparisons only once a reference lap exists. */
export function hasReference(
  r: EngineerReport | null,
): r is EngineerReport & { reference: LapTime; traces: NonNullable<EngineerReport["traces"]>; corners: Corner[] } {
  return !!r?.reference && !!r.traces && !!r.corners;
}

/** The value of `values` at lap share `frac`, by linear interpolation over `pos`. */
export function atFrac(pos: number[], values: number[], frac: number): number {
  if (!pos.length || !values.length) return NaN;
  if (frac <= pos[0]) return values[0];
  for (let i = 1; i < pos.length; i++) {
    if (pos[i] >= frac) {
      const k = (frac - pos[i - 1]) / Math.max(1e-9, pos[i] - pos[i - 1]);
      return values[i - 1] + (values[i] - values[i - 1]) * k;
    }
  }
  return values[values.length - 1];
}

/** Says a racing-line offset in words: within 1.5 m both lines are the same, as that is the error of the alignment. */
export function lineOffset(v: number | null | undefined): { text: string; same: boolean } {
  if (!finite(v)) return { text: "no data", same: true };
  if (Math.abs(v) < 1.5) return { text: "same line", same: true };
  return { text: `${Math.abs(v).toFixed(1)} m ${v > 0 ? "tighter" : "wider"}`, same: false };
}

/** Groups microsector indices by sector, so strips can draw a gap at each sector line. */
export function microGroups(n: number, microSector: number[] | undefined): number[][] {
  if (!microSector || microSector.length !== n) return n > 0 ? [Array.from({ length: n }, (_, i) => i)] : [];
  const groups: number[][] = [];
  microSector.forEach((s, i) => (groups[s] ??= []).push(i));
  return groups.filter(Boolean);
}

/** Formats seconds with a sign and unit, for corner gains. */
export function secs(v: number | null | undefined, digits = 2): string {
  if (!finite(v)) return "–";
  if (Math.abs(v) < 0.5 * 10 ** -digits) return `${(0).toFixed(digits)} s`;
  return `${v > 0 ? "+" : "−"}${Math.abs(v).toFixed(digits)} s`;
}
