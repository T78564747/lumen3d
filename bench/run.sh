#!/usr/bin/env bash
# Lumen3D benchmarks (PRD-3 §8): measure the performance budgets on this machine and print a Markdown report.
#   bench/run.sh            full run, about 4 minutes; opens and closes Lumen windows
#   bench/run.sh --quick    20 s idle windows instead of 60 s
# Run from the repository root on a machine at rest (no other heavy programs), plugged in, with the desktop visible
# (not behind a full-screen app: hidden windows are throttled by the OS) and the mouse pointer kept off Lumen's
# windows (pointer movement over a window redraws it, by design). docs/benchmarks.md has the method and results.
set -euo pipefail
idle=60; [ "${1:-}" = "--quick" ] && idle=20
"${CARGO:-cargo}" build --release -p lumen-app >&2
app=target/release/lumen-app
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT

# CPU seconds a process has used, from ps (formats [[dd-]hh:]mm:ss[.cc]).
cpu_s() { ps -o time= -p "$1" | awk '{ n = split($1, a, /[-:]/); s = 0; for (i = 1; i <= n; i++) s = s * 60 + a[i]; print s }'; }
rss_mb() { ps -o rss= -p "$1" | awk '{ printf "%.0f", $1 / 1024 }'; }
median() { sort -n | awk '{ v[NR] = $1 } END { print (NR % 2) ? v[(NR + 1) / 2] : (v[NR / 2] + v[NR / 2 + 1]) / 2 }'; }
startup() { LUMEN_STARTUP_TIME=1 "$app" "$@" 2>/dev/null | sed -n 's/^STARTUP first_frame_s=//p'; }

# Idle: CPU time over $idle s after a 10 s settle, divided by $idle (ps %cpu on macOS is a decaying average); RSS.
idle_run() {
  LUMEN_PAUSED=1 "$app" "$@" >/dev/null 2>&1 & local pid=$!
  sleep 10; local a; a=$(cpu_s "$pid"); sleep "$idle"; local b; b=$(cpu_s "$pid"); local m; m=$(rss_mb "$pid")
  kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null || true
  awk -v a="$a" -v b="$b" -v t="$idle" -v m="$m" 'BEGIN { printf "%.3f %% CPU, %s MB", 100 * (b - a) / t, m }'
}

bench() { LUMEN_BENCH="$1" "$app" 2>/dev/null | sed -n 's/^BENCH .*frame_ms_mean=\([0-9.]*\) frame_ms_p99=\([0-9.]*\).*physics_ms_mean=\([0-9.]*\).*/\1 \/ \2 ms (physics \3 ms)/p'; }

if [ "$(uname -s)" = Darwin ]; then
  hw="$(sysctl -n machdep.cpu.brand_string), $(sysctl -n hw.ncpu) cores, $(( $(sysctl -n hw.memsize) / 1073741824 )) GB RAM, macOS $(sw_vers -productVersion)"
else
  hw="$(awk -F': ' '/model name/ { print $2; exit }' /proc/cpuinfo), $(nproc) cores, $(awk '/MemTotal/ { printf "%d GB RAM", $2 / 1048576 }' /proc/meminfo), $(uname -sr)"
fi

echo "Measuring idle (2 x ${idle} s), start-up, frame times, a 1M-row table and video export..." >&2
size=$(wc -c < "$app" | awk '{ printf "%.1f", $1 / 1048576 }')
first=$(startup examples/projectile.ron)
warm=$(for _ in 1 2 3 4 5; do startup examples/projectile.ron; done | median)
idle_doc=$(idle_run examples/projectile.ron)
idle_box=$(idle_run)
f200=$(bench 200); f1000=$(bench 1000)
awk 'BEGIN { srand(7); print "time_s,height_m,speed_m_s,energy_J"; for (i = 0; i < 1000000; i++) printf "%.3f,%.4f,%.4f,%.3f\n", i / 1000, 50 * rand(), 20 * rand(), 1000 * rand() }' > "$work/table.csv"
big=$(startup "$work/table.csv")
now() { perl -MTime::HiRes=time -e 'printf "%.3f", time'; }
t0=$(now)
video=$("$app" examples/projectile.ron --export-video "$work/lesson.mp4" 2>/dev/null | sed -n 's/.*(\([0-9.]*\) s, \([0-9]*\) steps.*/\1 s of video, \2 steps/p')
t1=$(now)
vtime=$(awk -v a="$t0" -v b="$t1" 'BEGIN { printf "%.1f", b - a }')

cat <<EOF
Lumen3D $(sed -n 's/^version = "\(.*\)"/\1/p' crates/lumen-app/Cargo.toml | head -1), commit $(git rev-parse --short HEAD), $(date -u +%Y-%m-%d)
Hardware: $hw

| Measure | Result | Budget (PRD-3 §11) |
|---|---|---|
| Binary size (release, stripped) | $size MB | ≤ 40 MB |
| Cold start, launch to first frame (projectile lesson): first run / median of 5 | $first s / $warm s | < 1.5 s |
| Idle, paused, ${idle} s, CPU-time delta: projectile lesson | $idle_doc | ≤ 0.1 % CPU, ≤ 200 MB |
| Idle, paused, ${idle} s, CPU-time delta: sandbox | $idle_box | ≤ 0.1 % CPU, ≤ 200 MB |
| Frame time, 200 moving objects (mean / p99, no vsync) | $f200 | ≤ 16 ms |
| Frame time, 1000 moving objects (mean / p99, no vsync) | $f1000 | 60 fps (≤ 16.7 ms mean) |
| 1M-row CSV (4 columns): launch to first frame | $big s | 1M rows or more, no regression |
| Narrated video export (720p, 30 fps) | $video in $vtime s | — |
EOF
