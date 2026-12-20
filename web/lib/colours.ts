/** Colours that canvases need as literal values; they mirror the CSS variables in globals.css. */
export const C = {
  card: "#1c1f23",
  raised: "#24282d",
  hairline: "#2c3036",
  axis: "#3a3f46",
  ink: "#ecebe7",
  dim: "#9a9fa6",
  throttle: "#19a98f",
  brake: "#f25a4e",
  limit: "#e3a326",
  best: "#9b78f5",
} as const;

/** Slow to fast: violet, magenta, orange, yellow. Neighbouring hues, light rises with speed. */
export const SPEED_STOPS = ["#5b3fc4", "#b2418f", "#ec6a3c", "#ffd166"] as const;

function hex(c: string): [number, number, number] {
  const n = parseInt(c.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** Interpolates between colour stops for `f` in 0..1. */
export function ramp(stops: readonly string[], f: number): string {
  const x = Math.max(0, Math.min(1, f)) * (stops.length - 1);
  const i = Math.min(stops.length - 2, Math.floor(x));
  const a = hex(stops[i]);
  const b = hex(stops[i + 1]);
  const k = x - i;
  const m = a.map((v, j) => Math.round(v + (b[j] - v) * k));
  return `rgb(${m[0]} ${m[1]} ${m[2]})`;
}

export const SPEED_GRADIENT = `linear-gradient(90deg, ${SPEED_STOPS.join(", ")})`;
