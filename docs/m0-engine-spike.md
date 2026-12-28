# M0 engine spike: Bevy vs custom wgpu (PRD §8.2, open question Q1)

**Date:** 26 Dec 2026 · **Status:** decided 26 Dec 2026: **Option B**, recorded in PRD v0.6 §8.2 and Q1

## What was compared

The same scene in both: a `lumen-sim` space on the rapier solver (floor, 3 stacked crates, 3 balls, a capsule), an orbit camera, and an egui physics-settings panel.

| | Option A: Bevy | Option B: custom wgpu |
|---|---|---|
| Code | `spikes/bevy-viewer` | `crates/lumen-app` |
| Stack | Bevy 0.20.1, trimmed features (app core, winit, render, core pipeline, PBR, lights, camera, mesh, tonemapping LUTs) + bevy_egui 0.43.2 (egui 0.36) | eframe 0.38.1 (egui 0.38, wgpu 30, AccessKit) + own instanced renderer (`gpu.rs`, `scene.wgsl`) |
| Rendering | PBR, real shadow maps | Lambert + specular, checkerboard floor, blob shadows |
| Features | orbit, zoom, world switches | orbit, zoom, picking, drag-to-throw, world and per-object switches |

Both have the same measurement modes: `LUMEN_BENCH=N` (N extra objects, vsync off, 120 warm-up frames, then 600 measured frames) and `LUMEN_PAUSED=1` (idle).

## Results, in the PRD's criteria order

Measured on this development Mac (Apple Silicon), release builds, default release profile.

| # | Criterion | A: Bevy | B: custom wgpu | PRD target | Better |
|---|---|---|---|---|---|
| 1 | Binary size (as built / stripped) | 84.1 MB / 53.3 MB | **17.0 MB / 13.4 MB** | < 60 MB | B (A fails as built; passes only stripped, with little headroom) |
| 2 | Idle CPU, paused, 60 s (two runs) | 0.82 %, 1.33 % | **0.05 %, 0.05 %** | < 1 % | B (A is borderline) |
| 2 | Idle RAM | 215–225 MB | **116–125 MB** | < 150 MB | B (A fails) |
| 3 | Frame time, 1000 moving objects (mean / p99) | 6.76 / 22.1 ms | 6.46 / 24.8 ms | 60 fps on Reference tier | tie |
| 3 | Frame time, 100 objects (mean / p99) | 6.72 / 13.8 ms | 5.63 / 18.9 ms | — | tie |
| 4 | egui + AccessKit integration | egui via bevy_egui, one egui version behind (0.36); AccessKit path for egui-in-Bevy not verified | **AccessKit built into eframe, on by default**; egui 0.38 | — | B |
| 5 | Effort to M1 | **PBR, shadow maps, ECS, glTF, picking available off the shelf**; spike needed 177 lines | renderer written by hand (358 lines); shadow maps, picking, glTF, post-processing would be ours to write | — | A |
| — | Dependency crates | 419 | **269** | — | B |

Physics time per frame is the same code in both (about 1.4–1.7 ms mean for 1000 bodies) and is included in the frame times.

## Recommendation

**Option B (custom wgpu inside eframe).** It wins the PRD's top-ranked criteria (binary size, idle CPU, idle RAM) by wide margins, ties on frame time, and has the simpler accessibility path. Bevy's real advantage is criterion 5: it would save writing shadow maps, picking, glTF loading and PBR. Those are the costs to plan for under B.

## Caveats

- Measured on one machine. The PRD's Low-spec tier (Intel UHD 620, Windows 10) and Reference tier (Iris Xe / M1) were not available, and criterion 3 is defined on Low-spec hardware. Re-run both binaries there before M1 if possible.
- Idle numbers are only valid with no mouse or keyboard input over the window: egui repaints on input (one wgpu run disturbed by input read 14.9 %; it was discarded and repeated).
- p99 frame times for both include occasional macOS compositor or catch-up spikes; the means are the reliable comparison.
- The Bevy spike implements fewer features, so its line count understates the effort of matching option B.
- Bevy settings not tried: further feature trimming, `opt-level = "z"`, LTO or `panic = "abort"` would shrink it; the same settings would also shrink option B.

## Reproduce

```sh
cargo build --release -p lumen-app
(cd spikes/bevy-viewer && cargo build --release)
LUMEN_BENCH=1000 ./target/release/lumen-app
LUMEN_BENCH=1000 ./spikes/bevy-viewer/target/release/bevy-viewer
# Idle: start with LUMEN_PAUSED=1, keep the mouse off the window, and read CPU time with `ps -o time=` before and after 60 s.
```

## Re-measured after M1 features (2026-12-27, Option B build)

Same machine and method as above, after adding PDF ingest, waves, data landscapes, the timeline, Fluent strings and the other M1 features.

| Measure | M0 (B) | After M1 | Target |
|---|---|---|---|
| Binary size (as built) | 17.0 MB | 21.0 MB | < 60 MB |
| Idle CPU, sandbox / projectile notes | — | 0.03 % / 0.03 % | < 1 % |
| Idle RAM, sandbox / projectile notes | 116–125 MB | 118 MB / 118 MB | < 150 MB |
| Idle, 1M-row CSV data landscape | — | 0.38 % CPU, 295 MB | < 500 MB session RAM (§7) |
| Frame time, 200 moving objects (mean / p99) | — | 2.12 / 9.19 ms | ≤ 16 ms |
| Frame time, 1000 moving objects (mean / p99) | 6.46 / 24.8 ms | 2.15 / 10.37 ms | 60 fps |
| 1M-row CSV: open to first frame | — | about 1.4 s (window shown), 2,240 bins | — |
| Cold start (launch to window, sandbox) | — | 0.77 s first launch, 0.24 s warm | < 1.5 s |
| Session RAM, 8 corpus documents (md, pdf, csv), paused | — | 115–223 MB, median about 120 MB | < 500 MB typical |

## Re-measured after M3 (28 Dec 2026)

Same machine. PRD-3 §7 tightens two budgets: idle CPU at or below 0.1 % and the binary at or below 40 MB.

| Measure | After M3 | M3 budget | |
|---|---|---|---|
| Binary size (release, symbols stripped) | 30.1 MB | ≤ 40 MB | pass |
| Idle CPU, paused, 60 s, CPU-time delta (projectile notes / sandbox, two runs each) | 0.05 %, 0.067 % / 0.05 %, 0.067 % | ≤ 0.1 % | pass |
| Idle RAM (RSS), projectile notes / sandbox | 125 MB / 122 MB | ≤ 200 MB | pass |
| Cold start, launch to window (projectile notes) | 0.21 s first, 0.24 s warm | < 1.5 s | pass |
| Frame time, 200 moving objects (mean / p99) | 1.16 / 9.90 ms | ≤ 16 ms | pass |
| Frame time, 1000 moving objects (mean / p99) | 2.41 / 13.56 ms | 60 fps | pass |

Method change: idle CPU is now the process's CPU time over 60 s divided by 60 s. `ps %cpu` on macOS is a decaying
average that still carries the start-up burst, so it overstates idle use for minutes after launch.

What the re-measurement found and fixed:
- **A repaint loop while paused (14 % CPU).** With M3's longer side panel, its content was about as tall as the
  window; the scroll bar appearing narrowed the panel, re-wrapped the text and made it taller, and hiding it did the
  reverse, every frame. The panel's scroll bar is now always shown, and solid (floating bars fade in on hover, which
  also kept requesting frames while the pointer rested on the panel). Found with egui's `Context::repaint_causes`.
- **The binary had grown to 38.8 MB** (the MCP server, async runtime and Anthropic SDK linked in for `--serve-http`,
  and no stripping). The Anthropic SDK now builds without its unused managed-agents API, and release builds strip
  symbols: 30.1 MB; with fat link-time optimisation and one codegen unit, 22.5 MB (macOS) and 32.8 MB (Linux).

The pointer resting on the side panel's resize edge requests no frames either (`idle_tests`, found by its resize
cursor); an earlier live run that measured 1.3 % there was most likely the pointer still moving, which redraws by design.

Frame times are uncapped (`LUMEN_BENCH`, no vsync); p99 includes macOS compositor spikes. The M1 frame times are lower than M0's on the same machine. The cause was not investigated, so treat it as run-to-run variation rather than a measured speed-up.

