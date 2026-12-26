#!/bin/sh
# Fetch the eval corpus files that are not kept in git (PDFs and CSVs) into corpus/docs.
# The Markdown notes are in git; regenerate them with fetch_wikipedia.py (titles in labels.json).
set -e
cd "$(dirname "$0")/../docs"
UA="lumen3d-corpus-builder/0.1"
get() { [ -s "$1" ] || { curl -sSfL --retry 3 --max-time 120 -A "$UA" "$2" -o "$1" && echo "fetched $1"; sleep 3; }; }
for id in 2310.01776 1206.6489 2103.14752 2104.08621 2410.14172 2402.07904 2506.15359 2405.11586 2509.13924 2311.07158 \
  1204.4964 1911.12639 2212.06949 2308.00604 2408.08938 2409.19114 2205.06231 2202.05669 1308.0822 1608.00537 2504.18159 2206.07003 2510.26689 2507.21368 2401.08933 2112.15171 2402.09035 2407.18638 2502.08705 2112.12253; do
  get "arxiv-$id.pdf" "https://arxiv.org/pdf/$id"
done
get usgs-earthquakes-m6-2024.csv "https://earthquake.usgs.gov/fdsnws/event/1/query?format=csv&starttime=2024-01-01&endtime=2025-01-01&minmagnitude=6"
get usgs-earthquakes-m2.5-2025-06.csv "https://earthquake.usgs.gov/fdsnws/event/1/query?format=csv&starttime=2025-06-01&endtime=2025-07-01&minmagnitude=2.5"
get noaa-co2-mauna-loa-monthly.csv "https://gml.noaa.gov/webdata/ccgg/trends/co2/co2_mm_mlo.csv"
get nasa-gistemp-global.csv "https://data.giss.nasa.gov/gistemp/tabledata_v4/GLB.Ts+dSST.csv"
get nasa-exoplanets.csv "https://exoplanetarchive.ipac.caltech.edu/TAP/sync?query=select+pl_name,pl_orbper,pl_rade,pl_bmasse,pl_eqt+from+ps+where+default_flag=1+and+pl_bmasse+is+not+null+and+pl_rade+is+not+null&format=csv"
if [ ! -s jpl-fireballs.csv ]; then
  curl -sSfL --retry 3 --max-time 60 -A "$UA" "https://ssd-api.jpl.nasa.gov/fireball.api?req-loc=true&req-alt=true&req-vel=true" | python3 -I -c '
import csv, json, sys
d = json.load(sys.stdin); w = csv.writer(open("jpl-fireballs.csv", "w", newline=""))
w.writerow(["date", "energy", "impact-e", "lat", "lon", "alt", "vel"])
for row in d["data"]:
    r = dict(zip(d["fields"], row))
    if any(r.get(c) is None for c in ["lat", "lon", "alt", "vel"]): continue
    w.writerow([r["date"], r["energy"], r["impact-e"], float(r["lat"]) * (1 if r["lat-dir"] == "N" else -1), float(r["lon"]) * (1 if r["lon-dir"] == "E" else -1), r["alt"], r["vel"]])'
  echo "fetched jpl-fireballs.csv"
fi
