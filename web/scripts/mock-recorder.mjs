#!/usr/bin/env node
/**
 * A stand-in for the Rust recorder, for local work on the dashboard without the game or a database.
 * It serves /live, /live/map and /history/* with synthetic laps. It is never part of the build.
 *
 * Usage: node scripts/mock-recorder.mjs [--port 9106] [--no-db] [--empty] [--drive-secs 6]
 * Then:  RECORDER_URL=http://127.0.0.1:9106 pnpm dev
 */
import { createServer } from "node:http";
import { parseArgs } from "node:util";

const { values: opts } = parseArgs({
  options: {
    port: { type: "string", default: "9106" },
    "no-db": { type: "boolean", default: false },
    empty: { type: "boolean", default: false },
    "drive-secs": { type: "string", default: "6" },
  },
});

const N = 500;
const G = 9.81;
const TAU = 2 * Math.PI;

function rng(seed) {
  let s = seed >>> 0 || 1;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

/** A closed track: centreline points, cumulative distance and curvature, all on `N` even steps. */
function makeTrack(radius, shape) {
  const dense = 4000;
  const raw = [];
  for (let i = 0; i <= dense; i++) {
    const a = (i / dense) * TAU;
    const r = radius * (1 + shape.reduce((acc, [k, amp, ph]) => acc + amp * Math.sin(k * a + ph), 0));
    raw.push([r * Math.cos(a), r * Math.sin(a)]);
  }
  const cum = [0];
  for (let i = 1; i < raw.length; i++) cum.push(cum[i - 1] + Math.hypot(raw[i][0] - raw[i - 1][0], raw[i][1] - raw[i - 1][1]));
  const length = cum[cum.length - 1];
  const pts = [];
  let j = 0;
  for (let i = 0; i < N; i++) {
    const s = (i / (N - 1)) * length;
    while (j < cum.length - 2 && cum[j + 1] < s) j++;
    const k = (s - cum[j]) / Math.max(1e-9, cum[j + 1] - cum[j]);
    pts.push([raw[j][0] + (raw[j + 1][0] - raw[j][0]) * k, raw[j][1] + (raw[j + 1][1] - raw[j][1]) * k]);
  }
  const ds = length / (N - 1);
  const curv = pts.map((_, i) => {
    const p = pts[(i - 1 + N - 1) % (N - 1)];
    const q = pts[i % (N - 1)];
    const r = pts[(i + 1) % (N - 1)];
    const h1 = Math.atan2(q[1] - p[1], q[0] - p[0]);
    const h2 = Math.atan2(r[1] - q[1], r[0] - q[0]);
    let d = h2 - h1;
    while (d > Math.PI) d -= TAU;
    while (d < -Math.PI) d += TAU;
    return d / ds;
  });
  return { pts, length, ds, curv };
}

/** One lap driven on `track` with a grip level and per-corner mistakes, as the recorder's lap detail arrays. */
function driveLap(track, grip, seed) {
  const rand = rng(seed);
  const vmax = 27;
  const v = track.curv.map((k) => Math.min(vmax, Math.sqrt((grip * G) / Math.max(1e-4, Math.abs(k)))));
  for (let m = 0; m < 3; m++) {
    const at = Math.floor(rand() * N);
    const width = 10 + Math.floor(rand() * 20);
    const loss = 0.85 + rand() * 0.12;
    for (let i = at; i < at + width; i++) v[i % N] *= loss;
  }
  for (let pass = 0; pass < 2; pass++) {
    for (let i = 1; i < N; i++) v[i] = Math.min(v[i], Math.sqrt(v[i - 1] ** 2 + 2 * 4.5 * track.ds));
    v[0] = Math.min(v[0], v[N - 1]);
    for (let i = N - 2; i >= 0; i--) v[i] = Math.min(v[i], Math.sqrt(v[i + 1] ** 2 + 2 * 11 * track.ds));
  }
  const t = [0];
  for (let i = 1; i < N; i++) t.push(t[i - 1] + (2 * track.ds) / (v[i] + v[i - 1]));
  const lon = v.map((vi, i) => (i ? (vi ** 2 - v[i - 1] ** 2) / (2 * track.ds * G) : 0));
  const r3 = (x) => Math.round(x * 1000) / 1000;
  return {
    pos: v.map((_, i) => r3(i / (N - 1))),
    t: t.map(r3),
    speed: v.map((x) => r3(x * 3.6)),
    throttle: lon.map((g) => r3(g > -0.05 ? Math.min(1, 0.55 + g * 2) : 0)),
    brake: lon.map((g) => r3(g < -0.15 ? Math.min(1, -g / 1.1) : 0)),
    steer: track.curv.map((k) => r3((Math.atan(1.05 * k) * 180 * 6) / Math.PI)),
    lat_g: v.map((vi, i) => r3((vi ** 2 * track.curv[i]) / G)),
    lon_g: lon.map(r3),
    x: track.pts.map((p) => r3(p[0])),
    y: track.pts.map((p) => r3(p[1])),
    time_s: r3(t[N - 1]),
  };
}

const TRACKS = [
  { name: "Kartódromo Zuera / Long", radius: 150, shape: [[2, 0.22, 0], [3, 0.14, 1], [5, 0.07, 2]], sessions: 7, grip: 1.6 },
  { name: "Glan y Gors", radius: 110, shape: [[2, 0.18, 0.5], [4, 0.1, 0]], sessions: 3, grip: 1.7 },
  { name: "Wombwell", radius: 90, shape: [[3, 0.12, 0]], sessions: 1, grip: 1.7, laps: 1 },
];

const NOW = Date.parse("2026-12-19T18:30:00Z");
const DAY = 86_400_000;
const history = [];
const laps = new Map();
let lapId = 1;
let sessionId = 1;

for (const [ti, spec] of TRACKS.entries()) {
  const track = makeTrack(spec.radius, spec.shape);
  const rand = rng(100 + ti);
  const entry = { spec, track, sessions: [] };
  for (let s = 0; s < spec.sessions; s++) {
    const started = new Date(NOW - (spec.sessions - s) * 9 * DAY - ti * 3 * DAY + s * 3_600_000).toISOString();
    const session = { id: sessionId++, started, laps: [] };
    const count = spec.laps ?? 5 + Math.floor(rand() * 6);
    let gameBest = null;
    for (let n = 1; n <= count; n++) {
      const grip = spec.grip * (0.85 + 0.12 * (s / Math.max(1, spec.sessions - 1)) + 0.03 * rand());
      const detail = driveLap(track, grip, lapId * 7919);
      const invalid = n > 2 && rand() < 0.06;
      const time = invalid ? detail.time_s - 0.3 : detail.time_s;
      if (invalid) detail.t = detail.t.map((x) => Math.round(x * (time / detail.time_s) * 1000) / 1000);
      if (n === 3 && lapId % 4 === 0) detail.speed[120] = null;
      const lap = {
        id: lapId++,
        track: spec.name,
        session_id: session.id,
        session_started: started,
        number: n,
        time_s: Math.round(time * 1000) / 1000,
        game_best_s: null,
        length_m: Math.round(track.length * 10) / 10,
        detail,
      };
      if (!invalid) gameBest = gameBest == null ? lap.time_s : Math.min(gameBest, lap.time_s);
      lap.game_best_s = gameBest;
      session.laps.push(lap);
      laps.set(lap.id, lap);
    }
    entry.sessions.push(session);
  }
  history.push(entry);
}

const summary = (lap) => {
  const rest = { ...lap };
  delete rest.detail;
  delete rest.track;
  return rest;
};

function historyRoute(url) {
  if (opts["no-db"]) return [503, { error: "no database" }];
  const track = url.searchParams.get("track");
  const entry = history.find((h) => h.spec.name === track);
  if (url.pathname === "/history/tracks") {
    if (opts.empty) return [200, []];
    return [
      200,
      history.map((h) => {
        const all = h.sessions.flatMap((s) => s.laps);
        const best = all.reduce((a, b) => (b.time_s < a.time_s ? b : a));
        return {
          track: h.spec.name,
          laps: all.length,
          sessions: h.sessions.length,
          best_s: best.time_s,
          best_lap_id: best.id,
          last_driven: h.sessions[h.sessions.length - 1].started,
        };
      }),
    ];
  }
  if (url.pathname === "/history/laps") {
    if (!entry) return [200, []];
    return [200, entry.sessions.flatMap((s) => s.laps).map(summary).sort((a, b) => a.time_s - b.time_s)];
  }
  if (url.pathname === "/history/progress") {
    if (!entry) return [200, []];
    return [
      200,
      entry.sessions.map((s) => ({
        session_id: s.id,
        started_at: s.started,
        best_s: Math.min(...s.laps.map((l) => l.time_s)),
        laps: s.laps.length,
      })),
    ];
  }
  const m = url.pathname.match(/^\/history\/lap\/(\d+)$/);
  if (m) {
    const lap = laps.get(Number(m[1]));
    if (!lap) return [404, { error: "no such lap" }];
    const body = { ...lap, ...lap.detail, time_s: lap.time_s };
    delete body.detail;
    return [200, body];
  }
  return [404, { error: "not found" }];
}

const live = history[0];
const liveSession = live.sessions[live.sessions.length - 1];
const liveLap = liveSession.laps[liveSession.laps.length - 1].detail;
const ellipse = (a) => {
  const lon = Math.sin(a) > 0 ? 0.6 : 1.3;
  return Math.round((1 / Math.hypot(Math.cos(a) / 1.9, Math.sin(a) / lon)) * 1000) / 1000;
};
const envelope = Array.from({ length: 32 }, (_, i) => ellipse(((i + 0.5) / 32) * TAU));
const lapTimes = liveSession.laps.map((l) => l.time_s);

function liveEvent(elapsed) {
  const base = { track: live.spec.name, envelope, laps: lapTimes, map: 1 };
  if (elapsed > Number(opts["drive-secs"])) return { live: false, paused: true, ...base, last: lapTimes.at(-1) };
  const lapT = elapsed + 5;
  let i = liveLap.t.findIndex((t) => t > lapT);
  if (i < 0) i = N - 1;
  return {
    live: true,
    paused: false,
    ...base,
    speed: liveLap.speed[i] ?? 0,
    rpm: 9000 + 5000 * ((liveLap.speed[i] ?? 0) / 112),
    gear: 1,
    throttle: liveLap.throttle[i],
    brake: liveLap.brake[i],
    steer: liveLap.steer[i],
    lap: lapTimes.length + 1,
    sector: 1,
    current: lapT,
    last: lapTimes.at(-1),
    best: Math.min(...lapTimes),
    g: [liveLap.lat_g[i], liveLap.lon_g[i]],
    slip: [1.2, 2.5, 3.1, 0.8],
    off: 0,
    pos: [liveLap.x[i], liveLap.y[i]],
  };
}

function send(res, status, body) {
  res.writeHead(status, { "Content-Type": "application/json", "Cache-Control": "no-store" });
  res.end(JSON.stringify(body));
}

createServer((req, res) => {
  const url = new URL(req.url ?? "/", "http://mock");
  if (url.pathname === "/live") {
    res.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-cache" });
    const start = Date.now();
    let timer;
    const tick = () => {
      const elapsed = (Date.now() - start) / 1000;
      res.write(`data: ${JSON.stringify(liveEvent(elapsed))}\n\n`);
      timer = setTimeout(tick, elapsed > Number(opts["drive-secs"]) ? 500 : 33);
    };
    tick();
    req.on("close", () => clearTimeout(timer));
    return;
  }
  if (url.pathname === "/live/map") {
    const last = liveLap.x.map((x, i) => [x, liveLap.y[i], liveLap.speed[i] ?? 0]).filter((_, i) => i % 2 === 0);
    return send(res, 200, { version: 1, last, current: [] });
  }
  if (url.pathname.startsWith("/history/")) {
    const [status, body] = historyRoute(url);
    console.log(req.method, req.url, status);
    return send(res, status, body);
  }
  send(res, 404, { error: "not found" });
}).listen(Number(opts.port), "127.0.0.1", () => {
  console.log(`mock recorder on http://127.0.0.1:${opts.port}${opts["no-db"] ? " (no database)" : ""}`);
});
