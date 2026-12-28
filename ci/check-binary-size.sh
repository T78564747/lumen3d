#!/bin/sh
# Binary-size gate (PRD-3 §7): fail when the release binary is over 40 MB, or more than 5% larger than the
# recorded baseline for this platform (ci/binary-size-<os>-<arch>.txt). A platform without a baseline records
# one and passes; commit that file. Lower the baseline deliberately after a size reduction.
set -e
bin=${1:-target/release/lumen-app}
size=$(wc -c < "$bin" | tr -d ' ')
key="$(uname -s | tr '[:upper:]' '[:lower:]')-$(uname -m)"
base_file="$(dirname "$0")/binary-size-$key.txt"
limit=$((40 * 1024 * 1024))
echo "lumen-app: $size bytes ($key)"
if [ "$size" -gt "$limit" ]; then echo "FAIL: over the 40 MB budget"; exit 1; fi
if [ ! -f "$base_file" ]; then echo "$size" > "$base_file"; echo "no baseline for $key: recorded $size (commit $base_file)"; exit 0; fi
base=$(cat "$base_file")
allowed=$((base + base / 20))
if [ "$size" -gt "$allowed" ]; then echo "FAIL: $size bytes is more than 5% over the baseline $base"; exit 1; fi
echo "OK: baseline $base, allowed up to $allowed"
