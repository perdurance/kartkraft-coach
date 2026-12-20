/** One lap's pass through one corner. Distances in metres, `null` when it never happened. */
export type Pass = {
  lap: number;
  time: number;
  min_kmh: number;
  /** Where braking or a lift started, before the slowest point. */
  brake_m: number | null;
  braked: boolean;
  /** Highest brake pedal from 0 to 1 before the slowest point. */
  brake_max: number;
  /** Where full throttle came back, after the slowest point. */
  full_m: number | null;
  peak_g: number;
  exit_kmh: number;
};

export type Corner = {
  n: number;
  at_m: number;
  /** Place of the slowest point as a share of the lap, 0 to 1. */
  frac: number;
  /** Last lap minus best lap in this corner, in seconds. */
  vs_best: number;
  /** Last lap minus the fastest pass of the session, in seconds. */
  loss: number;
  last: Pass;
  best: Pass;
  fastest: Pass;
};

export type LapRef = { lap: number; time: number };

/** The recorder's `/live/debrief`. Before the first lap only `version` and `laps` are present. */
export type Debrief = {
  version: number;
  laps: number;
  best?: LapRef;
  last?: LapRef;
  ideal?: number;
  length_m?: number;
  corners?: Corner[];
  tip?: { corner: number; text: string } | null;
  limits?: { lateral_g: number; braking_g: number; accel_g: number; top_kmh: number };
};
