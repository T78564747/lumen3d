# Benchmarks

PRD-3 §8 (M4): benchmarks published with their method and reference hardware. Anyone can reproduce them with
`bench/run.sh`, which builds the release app, measures each budget in PRD-3 §11 and prints the table below.
Earlier measurements (M0, M1, M3) are in [m0-engine-spike.md](m0-engine-spike.md).

## Reference hardware

Apple M4 Pro (14 cores), 24 GB RAM, macOS 27.2.1, on mains power: the machine every earlier measurement used. Other
machines are welcome: run `bench/run.sh` and add a section.

## Method

| Measure | How |
|---|---|
| Binary size | `target/release/lumen-app` as built (symbols stripped, fat LTO, one codegen unit) |
| Cold start | `LUMEN_STARTUP_TIME=1`: time from the start of `main` (file loading and generation included) to the first drawn frame; the first run after a build, then the median of five |
| Idle CPU and RAM | `LUMEN_PAUSED=1`, 10 s to settle, then the process's CPU time over 60 s divided by 60 s (macOS `ps %cpu` is a decaying average that overstates idle use); RSS at the end |
| Frame time | `LUMEN_BENCH=N`: N extra moving objects, vsync off, 120 warm-up frames, then 600 measured frames; mean and 99th percentile |
| Large table | a generated 1,000,000-row, 4-column CSV opened to its first frame (data landscape, binned) |
| Video export | `--export-video` of `examples/projectile.ron` at 1280×720, 30 fps, narrated; wall time |

Conditions: no other heavy programs; Lumen's windows visible (a window behind a full-screen app is throttled by the
OS) and the mouse pointer off them (moving it over a window redraws it, by design).

## Results (M4, 31 Dec 2026, commit b031b39)

| Measure | Result | Budget (PRD-3 §11) | |
|---|---|---|---|
| Binary size | 24.2 MB (Linux x86-64 build: 36.6 MB) | ≤ 40 MB | pass |
| Cold start, projectile lesson: first run / median of 5 | 0.165 s / 0.191 s | < 1.5 s | pass |
| Idle, paused: projectile lesson | 0.067 % CPU, 120 MB | ≤ 0.1 % CPU, ≤ 200 MB | pass |
| Idle, paused: sandbox | 0.067 % CPU, 117 MB | ≤ 0.1 % CPU, ≤ 200 MB | pass |
| 1M-row CSV: launch to first frame | 0.794 s | 1M rows or more, no regression | pass |
| Narrated video export | 17.0 s of video (3 steps) in 9.6 s | — | |
| Frame time, 200 moving objects (mean / p99; physics) | 8.1–8.4 / 13.4–16.6 ms; 0.9–1.0 ms | ≤ 16 ms | pass |
| Frame time, 1000 moving objects (mean / p99; physics) | 8.4 / 14.7–16.1 ms; 2.1 ms | 60 fps | pass (120 fps) |

Frame times (two runs each, window visible): both object counts sit at 8.3 ms, one refresh of this display's 120 Hz.
Frames are paced to the display even though the benchmark asks for no vsync, so these numbers show that Lumen keeps
up at 120 frames a second with 1000 moving objects, not how much headroom is left; physics takes 1–2 ms of each
frame. The last measurement without display pacing (after M3, same machine) was 1.16 / 9.90 ms at 200 objects and
2.41 / 13.56 ms at 1000 (mean / p99). With the windows hidden behind a full-screen app, the OS throttles them to a
6 ms floor instead, which is why the method asks for them to be visible.

What the M4 measurement found: the first run read 12–14 % idle CPU. The cause was the run, not the code: the mouse
pointer moving over a measured window (repaint causes showed input every frame). Re-measured with the pointer away,
idle use is 0.067 % as in M3; the method above now states the conditions.

The selection and extraction quality numbers (selector precision 93 %, PDF equation F1 0.82 on 185 held-out
documents) are in [corpus/eval-report.md](../corpus/eval-report.md).
