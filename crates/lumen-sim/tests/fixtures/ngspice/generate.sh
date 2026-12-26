#!/bin/sh
# Regenerates the ngspice reference data used by lumen-sim's `ngspice_validation` tests.
# Requires ngspice on PATH (fixtures in this folder were made with ngspice-47).
set -e
cd "$(dirname "$0")"
for f in *.cir; do ngspice -b "$f" > /dev/null; done
ngspice --version | head -2 | tail -1 > VERSION
