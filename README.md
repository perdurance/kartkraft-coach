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

   It prints `first packet received` once the game sends data, then one line per lap. Stop it
   with Ctrl-C. The session is in `sessions\session-<date>-<time>.kkraw`.

## Container image

Each push to `main` publishes `ghcr.io/perdurance/kartkraft-coach` for `linux/amd64` and
`linux/arm64`, tagged `latest` and `sha-<commit>`; a `v*` tag adds the version. By default the
container runs `record --bind 0.0.0.0:5000 --out /data`: mount a volume on `/data` and send the
game's UDP output to port 5000. The image has no shell.

```sh
docker run -p 5000:5000/udp -v kartkraft:/data ghcr.io/perdurance/kartkraft-coach
docker run --rm -v kartkraft:/data ghcr.io/perdurance/kartkraft-coach report /data/<session>.kkraw
```

## Commands

| Command | What it does |
|---|---|
| `record [--bind 0.0.0.0:5000] [--out sessions]` | Save every packet to a new session file. |
| `report <session> [--out report.md]` | Write the coaching report as Markdown. |
| `csv <session> --out laps.csv` | Every complete lap, resampled by track position. |
| `dump <session> [--count 3]` | Print the first decoded packets, to check what the game sends. |
| `simulate [--to 127.0.0.1:5000] [--laps 5]` | Send synthetic laps, to test without the game. |

## Limits

- The decoder follows the 2019 schema. It is tested against synthetic packets and checked field
  by field against the official generated code, not yet against the live game.
- The player's track position comes from the session list: the vehicle whose position matches
  the dash, or the only vehicle. With no match, the distance driven is used instead.
- "Grip used" compares you with your own best in the session, not with the kart's true limit.
