# kartkraft-coach

Records KartKraft UDP telemetry and turns each session into a
lap-by-lap coaching report: where you lose time, how your best pass through each corner differs
from your typical one, and how much of the grip you reached you actually use.

## How it works

KartKraft sends one UDP packet per frame, encoded as a FlatBuffer (`schema/Frame.fbs`, from the
official [kartkraft-telemetry](https://github.com/motorsportgames/kartkraft-telemetry) repository,
MIT). `record` saves every packet unchanged, so a later fix to the decoder can re-read old sessions.
`report` decodes the file, keeps only laps seen from start line to start line, resamples them by
track position, and compares them corner by corner.

## Setup on the gaming PC

1. Download `kartkraft-coach.exe` from the latest release (or the `kartkraft-coach-windows`
   artifact of the latest CI run).
2. Enable UDP output in the game preferences, target `127.0.0.1:5000`. Or add this to
   `%localappdata%\project_k\Saved\Config\WindowsNoEditor\Game.ini` (the folder name may differ in
   newer builds):

   ```ini
   [/Script/project_k.UDPManager]
   bConfigOverride=True
   OutputEndpoints="127.0.0.1:5000"
   bEnableOutputStandard=True
   ```

   Repeat the `OutputEndpoints=` line to send to more machines as well, for example another
   machine on the tailnet.

3. Before you drive:

   ```powershell
   .\kartkraft-coach.exe record
   ```

   It prints `session started` once the game sends data, then one line per lap. A minute
   without packets ends the session. Stop it with Ctrl-C. Then `.\kartkraft-coach.exe report sessions`
   reports the newest session.

## Container image

Each push to `main` publishes `ghcr.io/perdurance/kartkraft-coach` for `linux/amd64` and
`linux/arm64`, tagged `latest` and `sha-<commit>`; a `v*` tag adds the version. By default the
container runs `record --bind 0.0.0.0:5000 --out /data --metrics 0.0.0.0:9105`: mount a volume on `/data` and send the
game's UDP output to port 5000. The image has no shell.

```sh
docker run -p 5000:5000/udp -v kartkraft:/data ghcr.io/perdurance/kartkraft-coach
docker run --rm -v kartkraft:/data ghcr.io/perdurance/kartkraft-coach report /data
```

## Live page

With `--metrics`, `record` also serves a live page at `/` on the same port. It updates about
30 times a second from a Server-Sent Events stream at `/live`, so it shows what Prometheus
and Grafana cannot: speed, pedals, lap times, tyre slip, a grip circle and a track map.

- **Grip circle.** The dot is the force on the kart now: up is accelerating, down is braking,
  left and right are cornering. The yellow outline is the most grip used in each direction
  this session. The space between the dot and the outline is grip left unused.
- **Track map.** Drawn from the game's world velocity, so it needs one full lap. Each lap
  starts again at the line, which keeps small drift from adding up.

When driving stops, the page keeps the lap times, the grip outline and the track map, and
`/live` sends `"paused":true` with the last lap time in `last`. Driving again on the same track
adds to the same lap list; a different track starts a new one.

- **Lap debrief.** `/live/debrief` compares the newest lap with the best lap of the session,
  corner by corner, with the same analysis as `report`. It names the corner that lost most to
  its fastest pass and one change to try there, and gives the limits held so far. Each event
  on `/live` carries a `debrief` version that goes up when a lap completes.

- **Pit wall.** `/live/engineer` reports the newest lap the way an F1 pit wall does: the
  game's three sector times and about 30 m microsectors coloured purple (best of the session),
  green (faster than the best lap) or yellow; a theoretical best from the best sectors; each
  corner split into entry and exit at the best lap's apex, with a trade-off when a faster entry
  cost the exit; corners whose time moves against the next corner's; the racing line against
  the fastest pass; and up to four radio messages with a `speech` text for text-to-speech.
  During a lap, `/live` carries `"pit":{"delta","predicted","micro","n"}`: the gap to the best
  lap by place on track, the lap time it predicts, and the microsector colours so far.

Corners carry the circuit's own turn numbers where `src/turns.rs` knows them. At Genk there are
13 turns but only six slow points on the best lap, so a corner is named after the turn at its
slowest point and says which turns its time covers. The circuit is recognised by its length and
the direction of each turn; on any other track corners are counted from 1.

Laps are compared by place on track, not by share of distance: each lap is resampled at the
best lap's positions by the nearest point of its path, because lap distance differs by up to
2 % with the line taken. The paths come from the game's world velocity, which closes to about
1 m per lap, so line differences under 1.5 m are reported as the same line.

At most 8 pages can stream at once. Each connection has its own thread, so an open page
never delays `/metrics` or `/healthz`.

### Web dashboard (`web/`)

A Next.js + shadcn/ui dashboard shows the same stream with more detail. It runs as its own
container, `ghcr.io/perdurance/kartkraft-coach-web`, on port 3000, and proxies `/api/live`,
`/api/map` and `/api/debrief` to the recorder named by `RECORDER_URL` (default `http://localhost:9105`), so the
browser talks to one origin only. `/api/healthz` answers without the recorder. With a
read-only root filesystem, mount writable volumes on `/tmp` and `/app/.next/cache`.

```sh
cd web && pnpm install && RECORDER_URL=http://127.0.0.1:9105 pnpm dev
```

`/history` lists the tracks with saved laps; `/history/<track>` shows the best lap of each
session, every lap, and two laps compared (`?a=<lap id>&b=<lap id>`). The pages read
`/api/history/*`, which passes the recorder's `/history/*` answers through. To work on the
pages without the game or a database, run the stand-in recorder:

```sh
cd web && node scripts/mock-recorder.mjs --port 9106   # --no-db or --empty for the empty states
RECORDER_URL=http://127.0.0.1:9106 pnpm dev
```

## Lap history

Set `DATABASE_URL` (for example
`postgres://kartkraft:pw@postgres-rw.postgres.svc.cluster.local:5432/kartkraft`) and `record`
stores every complete lap in Postgres, to compare laps on a track months apart. Without it,
nothing changes and the history endpoints answer 503 `{"error":"no database"}`.

- The `.kkraw` files stay the source of truth. A session is stored when its file closes, and at
  start-up `record` stores every file in `--out` that is not stored yet. `import` does the same
  by hand, so a lost database can be filled again.
- Each file is stored once, in one transaction. A file without a track name is skipped.
- Each lap is stored as 500 points from the start line (`pos` 0) to the next line (`pos` 1):
  time, speed (km/h), throttle and brake (0 to 1), steering (degrees), lateral and longitudinal
  g, and `x`/`y` in metres from the start line, drawn from the game's world velocity.
- With the database down, recording goes on; the store logs once and tries again each minute.

With `--metrics`, the same port serves the history as JSON (times in seconds, RFC 3339 dates):

| Endpoint | Answer |
|---|---|
| `GET /history/tracks` | Each track with laps: lap and session counts, best lap and its id, last driven. Newest first. |
| `GET /history/laps?track=<name>` | Every lap on the track, fastest first. `seq` is the lap's order in its session file; `number` is the game's lap number, which repeats when the game restarts its lap count. |
| `GET /history/lap/<id>` | One lap with its 500-point traces; 404 if unknown, 400 for a bad id. |
| `GET /history/progress?track=<name>` | Best lap and lap count per session, oldest first. |

A track with no laps answers `[]`. A database that cannot be reached answers 503
`{"error":"database unavailable"}`.

`fixtures/genk-2026-12-20-best-63.884.kkraw.gz` is a real session: seven laps of Karting Genk,
best 63.884 s, with a spin on lap 3. The tests use it, and it replays into a local recorder:

```sh
cargo run -- record --bind 127.0.0.1:5000 --metrics 127.0.0.1:9105 &
cargo run -- replay fixtures/genk-2026-12-20-best-63.884.kkraw.gz --speed 10
```

## Live metrics

With `--metrics`, `record` serves gauges prefixed `kartkraft_` (speed, pedals, steering, g-force
by axis, slip angle by wheel, lap and lap times) and counters (packets, laps, seconds off
track). The live gauges disappear when a session ends, so Prometheus marks them stale
instead of showing the last speed forever. Prometheus samples; it does not stream, so a
1 s scrape interval is the useful minimum.

## Commands

| Command | What it does |
|---|---|
| `record [--bind 0.0.0.0:5000] [--out sessions] [--idle-secs 60]` | Save every packet; a pause of `--idle-secs` closes the session file and the next packet starts a new one. |
| `record ... --metrics 0.0.0.0:9105` | Also serve the live page on `/`, Prometheus metrics on `/metrics` and a health check on `/healthz`. Off by default. |
| `record ... --database-url <url>` | Also store each complete lap in Postgres. Default: the `DATABASE_URL` environment variable; unset turns the store off. |
| `import <files or dirs> [--database-url <url>]` | Store session files that are not stored yet. Default: `DATABASE_URL`. |
| `list [dir]` | List the session files, oldest first. |
| `report <session or dir> [--out report.md]` | Write the coaching report as Markdown; a folder means its newest session. |
| `csv <session> --out laps.csv` | Every complete lap, resampled by track position. |
| `dump <session> [--count 3]` | Print the first decoded packets, to check what the game sends. |
| `replay <session> [--to 127.0.0.1:5000] [--speed 1]` | Send a recorded session (`.kkraw` or `.kkraw.gz`) with its original timing, to see its debrief again. Sent to a recorder with a database, its laps are stored a second time. |
| `simulate [--to 127.0.0.1:5000] [--laps 5] [--realtime]` | Send synthetic laps, to test without the game; `--realtime` sends at 60 packets a second. |

## Limits

- The decoder follows the 2019 schema. It is tested against synthetic packets and checked field
  by field against the official generated code, not yet against the live game.
- The player's track position comes from the session list: the vehicle whose position matches
  the dash, or the only vehicle. With no match, the distance driven is used instead.
- "Grip used" compares you with your own best in the session, not with the kart's true limit.
