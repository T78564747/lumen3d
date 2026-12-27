# Eval corpus report

70 documents labelled; 70 evaluated, 0 skipped (file not fetched), 0 failed to ingest.

## Summary

| Measure | Result |
|---|---|
| Documents that become a working session (generate + build) | 100% (70/70) |
| Selector accuracy (chosen archetype acceptable; ingest failures count as wrong) | 91% (64/70) |
| Selector accuracy, strict (exactly the expected archetype) | 89% (62/70) |
| Selector accuracy, dev md | 100% (34/34) |
| Selector accuracy, dev pdf | 90% (9/10) |
| Selector accuracy, dev csv | 100% (6/6) |
| **Selector accuracy, holdout-2 (never used for tuning)** | 75% (15/20) |
| Key-equation recall, md | 93% (25/27) |
| Key-equation recall, pdf | 43% (3/7) |
| Stated-value recall | 100% (1/1) |
| Provenance accuracy (sampled citations), md | 98% (323/328) |
| Provenance accuracy (sampled citations), pdf | 95% (246/258) |
| Provenance accuracy (sampled citations), csv | 100% (45/45) |
| Ingest + select time, median / max | 17 ms / 273 ms |

## Precision per chosen archetype

Of the documents the selector put in each archetype, how many belong there (PRD §6.2.2 selector precision).

| Chosen | Precision |
|---|---|
| mechanics | 100% (23/23) |
| waves | 94% (16/17) |
| data_landscape | 100% (8/8) |
| thermodynamics | 100% (2/2) |
| circuits | 100% (1/1) |
| concept_map | 74% (14/19) |

## Confusion (rows: expected, columns: chosen)

| expected \ chosen | mechanics | waves | data_landscape | thermodynamics | circuits | concept_map |
|---|---|---|---|---|---|---|
| mechanics | 23 | 2 | 0 | 0 | 0 | 1 |
| waves | 0 | 15 | 0 | 0 | 0 | 4 |
| data_landscape | 0 | 0 | 8 | 0 | 0 | 0 |
| thermodynamics | 0 | 0 | 0 | 1 | 0 | 0 |
| circuits | 0 | 0 | 0 | 0 | 1 | 0 |
| concept_map | 0 | 0 | 0 | 1 | 0 | 14 |

## Per document

Best = the top-scoring archetype, shown even when its score fell below the offer threshold and a Concept Map was used.

| File | Expected | Chosen | Best score | Key equations | Values | Missed equations |
|---|---|---|---|---|---|---|
| projectile-motion.md | mechanics | mechanics | mechanics 0.67 | 2/2 | 0/0 |  |
| kinematics.md | mechanics | mechanics | mechanics 0.42 | 0/1 | 0/0 | `x = x_0 + v_0 t + \frac12 a t^2` |
| pendulum-mechanics.md | mechanics | mechanics | mechanics 0.33 | 1/1 | 0/0 |  |
| hooke-s-law.md | mechanics | mechanics | mechanics 0.25 | 1/1 | 0/0 |  |
| free-fall.md | mechanics | mechanics | mechanics 0.75 | 1/1 | 0/0 |  |
| simple-harmonic-motion.md | mechanics | mechanics | mechanics 0.49 | 2/2 | 0/0 |  |
| newton-s-laws-of-motion.md | mechanics | mechanics | mechanics 0.56 | 1/1 | 0/0 |  |
| equations-of-motion.md | mechanics | mechanics | mechanics 0.75 | 1/1 | 0/0 |  |
| terminal-velocity.md | mechanics | mechanics | mechanics 0.55 | 1/1 | 0/0 |  |
| elastic-collision.md | mechanics | mechanics | mechanics 0.45 | 1/1 | 0/0 |  |
| momentum.md | mechanics | mechanics | mechanics 0.75 | 1/1 | 0/0 |  |
| harmonic-oscillator.md | mechanics | mechanics | mechanics 0.50 | 1/1 | 0/0 |  |
| double-slit-experiment.md | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| snell-s-law.md | waves | waves | waves 0.75 | 1/1 | 0/0 |  |
| standing-wave.md | waves | waves | waves 0.70 | 1/1 | 0/0 |  |
| wave-interference.md | waves | waves | waves 0.63 | 0/0 | 0/0 |  |
| refraction.md | waves | waves | waves 0.30 | 0/1 | 0/0 | `\frac{\sin\theta_1}{\sin\theta_2} = \frac{v_1}{v_2} = \frac{n_2}{n_1}` |
| total-internal-reflection.md | waves | waves | waves 0.75 | 1/1 | 0/0 |  |
| string-vibration.md | waves | waves | waves 0.75 | 1/1 | 0/0 |  |
| diffraction-grating.md | waves | waves | waves 0.75 | 1/1 | 0/0 |  |
| young-s-interference-experiment.md | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| wavelength.md | waves | waves | waves 0.75 | 1/1 | 0/0 |  |
| saddle-point.md | data_landscape | data_landscape | data_landscape 0.68 | 1/1 | 0/0 |  |
| paraboloid.md | data_landscape | data_landscape | data_landscape 0.62 | 1/1 | 0/0 |  |
| history-of-physics.md | concept_map | concept_map | mechanics 0.07 | 0/0 | 0/0 |  |
| philosophy-of-physics.md | concept_map | concept_map | data_landscape 0.07 | 0/0 | 0/0 |  |
| isaac-newton.md | concept_map | concept_map | waves 0.03 | 0/0 | 0/0 |  |
| scientific-method.md | concept_map | concept_map | data_landscape 0.02 | 0/0 | 0/0 |  |
| atom.md | concept_map | concept_map | electromagnetism 0.06 | 0/0 | 0/0 |  |
| nuclear-fission.md | concept_map | concept_map | electromagnetism 0.02 | 0/0 | 0/0 |  |
| ohm-s-law.md | circuits | circuits | circuits 0.68 | 1/1 | 0/0 |  |
| ideal-gas-law.md | thermodynamics | thermodynamics | thermodynamics 0.49 | 1/1 | 0/0 |  |
| photoelectric-effect.md | concept_map | concept_map | waves 0.14 | 1/1 | 0/0 |  |
| entropy.md | concept_map (or thermodynamics) | thermodynamics | thermodynamics 0.36 | 1/1 | 0/0 |  |
| arxiv-2310.01776.pdf | mechanics | mechanics | mechanics 0.51 | 1/1 | 0/0 |  |
| arxiv-1206.6489.pdf | mechanics | mechanics | mechanics 0.25 | 0/1 | 0/0 | `y = u_y t + \frac12 a_y t^2` |
| arxiv-2103.14752.pdf | mechanics | mechanics | mechanics 0.26 | 0/1 | 0/0 | `L = \ell + R\theta + h` |
| arxiv-2104.08621.pdf | mechanics | mechanics | mechanics 0.43 | 1/1 | 1/1 |  |
| arxiv-2410.14172.pdf | mechanics | mechanics | mechanics 0.78 | 0/1 | 0/0 | `F_D = k|v|v` |
| arxiv-2402.07904.pdf | mechanics | waves ✗ | waves 0.30 | 0/0 | 0/0 |  |
| arxiv-2506.15359.pdf | waves | waves | waves 0.33 | 1/1 | 0/0 |  |
| arxiv-2405.11586.pdf | waves | waves | waves 0.30 | 0/1 | 0/0 | `2d\sin\theta = n\lambda` |
| arxiv-2509.13924.pdf | waves (or concept_map) | waves | waves 0.30 | 0/0 | 0/0 |  |
| arxiv-2311.07158.pdf | concept_map (or mechanics) | concept_map | mechanics 0.07 | 0/0 | 0/0 |  |
| usgs-earthquakes-m6-2024.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| usgs-earthquakes-m2.5-2025-06.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| noaa-co2-mauna-loa-monthly.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| nasa-gistemp-global.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| nasa-exoplanets.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| jpl-fireballs.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| arxiv-1204.4964.pdf | mechanics | mechanics | mechanics 0.21 | 0/0 | 0/0 |  |
| arxiv-1911.12639.pdf | mechanics (or waves) | waves | waves 0.20 | 0/0 | 0/0 |  |
| arxiv-2212.06949.pdf | mechanics | mechanics | mechanics 0.52 | 0/0 | 0/0 |  |
| arxiv-2308.00604.pdf | mechanics | mechanics | mechanics 0.47 | 0/0 | 0/0 |  |
| arxiv-2408.08938.pdf | mechanics | mechanics | mechanics 0.51 | 0/0 | 0/0 |  |
| arxiv-2409.19114.pdf | mechanics | concept_map ✗ | mechanics 0.01 | 0/0 | 0/0 |  |
| arxiv-2205.06231.pdf | mechanics | mechanics | mechanics 0.62 | 0/0 | 0/0 |  |
| arxiv-2202.05669.pdf | mechanics | mechanics | mechanics 0.58 | 0/0 | 0/0 |  |
| arxiv-1308.0822.pdf | waves | concept_map ✗ | waves 0.04 | 0/0 | 0/0 |  |
| arxiv-1608.00537.pdf | waves | concept_map ✗ | waves 0.09 | 0/0 | 0/0 |  |
| arxiv-2504.18159.pdf | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| arxiv-2206.07003.pdf | waves | concept_map ✗ | waves 0.17 | 0/0 | 0/0 |  |
| arxiv-2510.26689.pdf | waves (or concept_map) | waves | waves 0.75 | 0/0 | 0/0 |  |
| arxiv-2507.21368.pdf | waves | concept_map ✗ | waves 0.19 | 0/0 | 0/0 |  |
| arxiv-2401.08933.pdf | concept_map | concept_map | waves 0.06 | 0/0 | 0/0 |  |
| arxiv-2112.15171.pdf | concept_map | concept_map | waves 0.02 | 0/0 | 0/0 |  |
| arxiv-2402.09035.pdf | concept_map | concept_map | waves 0.11 | 0/0 | 0/0 |  |
| arxiv-2407.18638.pdf | concept_map | concept_map | waves 0.07 | 0/0 | 0/0 |  |
| arxiv-2502.08705.pdf | concept_map | concept_map | data_landscape 0.03 | 0/0 | 0/0 |  |
| arxiv-2112.12253.pdf | concept_map | concept_map | mechanics 0.02 | 0/0 | 0/0 |  |
