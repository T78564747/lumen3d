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
# holdout-3 (2026-12-28)
for id in 2612.39289 2612.39272 2612.38430 2612.37048 2612.36935 2612.35954 2612.23411 2612.23381 2612.09119 2612.08254 2611.41709 2611.35894 2611.28951 2611.26894 2611.22726 2611.21965 2611.21228 2611.18903 2611.13404 2611.14565 2610.40376 2610.22949 2610.22154 2610.14311 2610.08721 2610.06314 2610.04458 2610.00764 2609.36401 2609.34912 2609.35843 2609.28221 2609.28100 2609.35830 2609.24715 2609.24067 2609.23887 2609.22578 2609.21809 2609.21037 2609.18817 2610.00175 2609.16243 2609.12869 2609.10717 2609.09584 2608.28764 2609.27975 2608.21618 2608.14459 2608.13977 2608.12533 2608.12523 2608.12437 2608.11157 2608.09430 2608.06200 2608.01491 2608.00798 2607.29385 2612.38149 2612.22695 2612.29181 2612.08951 2612.01441 2612.01111 2611.40005 2611.38225 2611.35027 2611.21282 2611.13149 2611.12401 2611.08545 2611.06243 2610.41635 2610.37907 2610.36398 2610.25187 2610.21826 2610.14845 2610.11020 2611.31244 2610.03776 2609.36320 2609.35145; do
  get "arxiv-$id.pdf" "https://arxiv.org/pdf/$id"
done
get usgs-earthquakes-m5-2023.csv "https://earthquake.usgs.gov/fdsnws/event/1/query?format=csv&starttime=2023-01-01&endtime=2024-01-01&minmagnitude=5"
get usgs-earthquakes-japan-m4.5-2024.csv "https://earthquake.usgs.gov/fdsnws/event/1/query?format=csv&starttime=2024-01-01&endtime=2025-01-01&minmagnitude=4.5&minlatitude=30&maxlatitude=46&minlongitude=128&maxlongitude=148"
get usgs-earthquakes-california-2025-05.csv "https://earthquake.usgs.gov/fdsnws/event/1/query?format=csv&starttime=2025-05-01&endtime=2025-06-01&minmagnitude=2.5&minlatitude=32&maxlatitude=42&minlongitude=-125&maxlongitude=-114"
get noaa-co2-mauna-loa-annual.csv "https://gml.noaa.gov/webdata/ccgg/trends/co2/co2_annmean_mlo.csv"
get noaa-co2-global-monthly.csv "https://gml.noaa.gov/webdata/ccgg/trends/co2/co2_mm_gl.csv"
get noaa-ch4-global-monthly.csv "https://gml.noaa.gov/webdata/ccgg/trends/ch4/ch4_mm_gl.csv"
get noaa-n2o-global-monthly.csv "https://gml.noaa.gov/webdata/ccgg/trends/n2o/n2o_mm_gl.csv"
get nasa-gistemp-northern-hemisphere.csv "https://data.giss.nasa.gov/gistemp/tabledata_v4/NH.Ts+dSST.csv"
get nasa-gistemp-zonal-annual.csv "https://data.giss.nasa.gov/gistemp/tabledata_v4/ZonAnn.Ts+dSST.csv"
get nasa-exoplanets-orbits.csv "https://exoplanetarchive.ipac.caltech.edu/TAP/sync?query=select+pl_name,pl_orbsmax,pl_orbper,st_mass+from+ps+where+default_flag=1+and+pl_orbsmax+is+not+null+and+st_mass+is+not+null&format=csv"
get nasa-exoplanets-insolation.csv "https://exoplanetarchive.ipac.caltech.edu/TAP/sync?query=select+pl_name,pl_rade,pl_insol,pl_eqt+from+ps+where+default_flag=1+and+pl_rade+is+not+null+and+pl_insol+is+not+null+and+pl_eqt+is+not+null&format=csv"
if [ ! -s jpl-close-approaches-2024.csv ]; then
  curl -sSfL --retry 3 --max-time 60 -A "$UA" "https://ssd-api.jpl.nasa.gov/cad.api?date-min=2024-01-01&date-max=2024-12-31&dist-max=0.05&diameter=true" | python3 -I -c '
import csv, json, sys
d = json.load(sys.stdin); w = csv.writer(open("jpl-close-approaches-2024.csv", "w", newline=""))
w.writerow(["object", "date", "dist_au", "v_rel_kms", "h_mag"])
for r in d["data"]:
    x = dict(zip(d["fields"], r)); w.writerow([x["des"], x["cd"], x["dist"], x["v_rel"], x["h"]])'
  echo "fetched jpl-close-approaches-2024.csv"
fi
# dev PDFs for maths extraction (2026-12-28)
for id in 2312.17671 2312.17268 2312.15800 2312.14554 2312.10367 2312.01132 2311.17652 2311.15877 2311.14854 2311.10264 2311.06935 2311.06313 2311.01970 2311.01765 2311.02080 2310.12191 2310.08734 2310.01223; do
  get "arxiv-$id.pdf" "https://arxiv.org/pdf/$id"
done
for id in 2408.05853 2408.04070 2408.07077 2407.18464 2408.01451 2408.01442 2406.15454 2406.00747 2405.19435 2405.03822 2404.18643 2405.10956 2403.17355 2403.07190 2403.12081 2402.09856 2401.17453 2401.17103 2401.15580 2401.09676; do
  get "arxiv-$id.pdf" "https://arxiv.org/pdf/$id"
done
