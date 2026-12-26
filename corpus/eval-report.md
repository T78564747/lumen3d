# Eval corpus report

50 documents labelled; 48 evaluated, 0 skipped (file not fetched), 2 failed to ingest.

## Summary

| Measure | Result |
|---|---|
| Selector accuracy (chosen archetype acceptable; ingest failures count as wrong) | 58% (29/50) |
| Selector accuracy, strict (exactly the expected archetype) | 56% (28/50) |
| Selector accuracy, md | 65% (22/34) |
| Selector accuracy, pdf | 30% (3/10) |
| Selector accuracy, csv | 100% (4/4) |
| Key-equation recall, md | 48% (13/27) |
| Key-equation recall, pdf | 0% (0/7) |
| Stated-value recall | 100% (1/1) |
| Ingest + select time, median / max | 1 ms / 177 ms |

## Precision per chosen archetype

Of the documents the selector put in each archetype, how many belong there (PRD §6.2.2 selector precision).

| Chosen | Precision |
|---|---|
| mechanics | 90% (9/10) |
| waves | 100% (3/3) |
| data_landscape | 100% (6/6) |
| concept_map | 38% (11/29) |

## Confusion (rows: expected, columns: chosen)

| expected \ chosen | mechanics | waves | data_landscape | concept_map |
|---|---|---|---|---|
| mechanics | 9 | 0 | 0 | 9 |
| waves | 0 | 3 | 0 | 10 |
| data_landscape | 0 | 0 | 6 | 0 |
| concept_map | 1 | 0 | 0 | 10 |

## Per document

Best = the top-scoring archetype, shown even when its score fell below the offer threshold and a Concept Map was used.

| File | Expected | Chosen | Best score | Key equations | Values | Missed equations |
|---|---|---|---|---|---|---|
| projectile-motion.md | mechanics | mechanics | mechanics 0.60 | 2/2 | 0/0 |  |
| kinematics.md | mechanics | mechanics | mechanics 0.35 | 0/1 | 0/0 | `x = x_0 + v_0 t + \frac12 a t^2` |
| pendulum-mechanics.md | mechanics | concept_map ✗ | mechanics 0.10 | 0/1 | 0/0 | `T_0 = 2\pi\sqrt{\ell / g}` |
| hooke-s-law.md | mechanics | mechanics | mechanics 0.60 | 1/1 | 0/0 |  |
| free-fall.md | mechanics | mechanics | mechanics 0.35 | 0/1 | 0/0 | `y(t) = v_0 t + y_0 - \frac12 g t^2` |
| simple-harmonic-motion.md | mechanics | mechanics | mechanics 0.35 | 2/2 | 0/0 |  |
| newton-s-laws-of-motion.md | mechanics | mechanics | mechanics 0.60 | 1/1 | 0/0 |  |
| equations-of-motion.md | mechanics | concept_map ✗ | mechanics 0.10 | 0/1 | 0/0 | `v = u + a t` |
| terminal-velocity.md | mechanics | concept_map ✗ | mechanics 0.10 | 1/1 | 0/0 |  |
| elastic-collision.md | mechanics | mechanics | mechanics 0.52 | 1/1 | 0/0 |  |
| momentum.md | mechanics | concept_map ✗ | mechanics 0.10 | 0/1 | 0/0 | `p = m v` |
| harmonic-oscillator.md | mechanics | mechanics | mechanics 0.35 | 0/1 | 0/0 | `F = -k x` |
| double-slit-experiment.md | waves | concept_map ✗ | mechanics 0.10 | 0/0 | 0/0 |  |
| snell-s-law.md | waves | concept_map ✗ | waves 0.10 | 0/1 | 0/0 | `n_1 \sin\theta_1 = n_2 \sin\theta_2` |
| standing-wave.md | waves | concept_map ✗ | mechanics 0.10 | 0/1 | 0/0 | `\lambda = 2L/n` |
| wave-interference.md | waves | waves | waves 0.60 | 0/0 | 0/0 |  |
| refraction.md | waves | concept_map ✗ | waves 0.10 | 0/1 | 0/0 | `\frac{\sin\theta_1}{\sin\theta_2} = \frac{v_1}{v_2} = \frac{n_2}{n_1}` |
| total-internal-reflection.md | waves | waves | waves 0.60 | 1/1 | 0/0 |  |
| string-vibration.md | waves | concept_map ✗ | mechanics 0.10 | 0/1 | 0/0 | `v = \sqrt{T/\mu}` |
| diffraction-grating.md | waves | concept_map ✗ | waves 0.10 | 0/1 | 0/0 | `d \sin\theta = m \lambda` |
| young-s-interference-experiment.md | waves | concept_map ✗ | waves 0.10 | 0/0 | 0/0 |  |
| wavelength.md | waves | waves | waves 0.35 | 0/1 | 0/0 | `\lambda = v / f` |
| saddle-point.md | data_landscape | data_landscape | data_landscape 0.56 | 1/1 | 0/0 |  |
| paraboloid.md | data_landscape | data_landscape | data_landscape 0.56 | 1/1 | 0/0 |  |
| history-of-physics.md | concept_map | concept_map | mechanics 0.10 | 0/0 | 0/0 |  |
| philosophy-of-physics.md | concept_map | concept_map | mechanics 0.10 | 0/0 | 0/0 |  |
| isaac-newton.md | concept_map | concept_map | waves 0.10 | 0/0 | 0/0 |  |
| scientific-method.md | concept_map | concept_map | waves 0.10 | 0/0 | 0/0 |  |
| atom.md | concept_map | concept_map | mechanics 0.10 | 0/0 | 0/0 |  |
| nuclear-fission.md | concept_map | concept_map | mechanics 0.10 | 0/0 | 0/0 |  |
| ohm-s-law.md | concept_map | concept_map | mechanics 0.10 | 0/1 | 0/0 | `V = I R` |
| ideal-gas-law.md | concept_map | concept_map | mechanics 0.10 | 1/1 | 0/0 |  |
| photoelectric-effect.md | concept_map | concept_map | waves 0.10 | 0/1 | 0/0 | `K_\max = h\nu - W` |
| entropy.md | concept_map | mechanics ✗ | mechanics 0.35 | 1/1 | 0/0 |  |
| arxiv-2310.01776.pdf | mechanics | concept_map ✗ | mechanics 0.27 | 0/1 | 0/0 | `m\ddot y = -m k \dot y - m g` |
| arxiv-1206.6489.pdf | mechanics | concept_map ✗ | mechanics 0.10 | 0/1 | 0/0 | `y = u_y t + \frac12 a_y t^2` |
| arxiv-2103.14752.pdf | mechanics | concept_map ✗ | mechanics 0.32 | 0/1 | 0/0 | `L = \ell + R\theta + h` |
| arxiv-2104.08621.pdf | mechanics | concept_map ✗ | mechanics 0.07 | 0/1 | 1/1 | `T_0 = 2\pi\sqrt{L/g}` |
| arxiv-2410.14172.pdf | mechanics | mechanics | mechanics 0.85 | 0/1 | 0/0 | `F_D = k|v|v` |
| arxiv-2402.07904.pdf | mechanics | concept_map ✗ | mechanics 0.10 | 0/0 | 0/0 |  |
| arxiv-2506.15359.pdf | waves | concept_map ✗ | mechanics 0.18 | 0/1 | 0/0 | `u_r = \exp(ikz)` |
| arxiv-2405.11586.pdf | waves | concept_map ✗ | waves 0.10 | 0/1 | 0/0 | `2d\sin\theta = n\lambda` |
| arxiv-2509.13924.pdf | waves (or concept_map) | concept_map | mechanics 0.10 | 0/0 | 0/0 |  |
| arxiv-2311.07158.pdf | concept_map (or mechanics) | concept_map | mechanics 0.10 | 0/0 | 0/0 |  |
| usgs-earthquakes-m6-2024.csv | data_landscape | data_landscape | data_landscape 0.65 | 0/0 | 0/0 |  |
| usgs-earthquakes-m2.5-2025-06.csv | data_landscape | data_landscape | data_landscape 0.65 | 0/0 | 0/0 |  |
| nasa-exoplanets.csv | data_landscape | data_landscape | data_landscape 0.65 | 0/0 | 0/0 |  |
| jpl-fireballs.csv | data_landscape | data_landscape | data_landscape 0.65 | 0/0 | 0/0 |  |

## Ingest failures

- noaa-co2-mauna-loa-monthly.csv: unreadable: noaa-co2-mauna-loa-monthly.csv: CSV error: record 8 (line: 9, byte: 443): found record with 2 fields, but the previous record has 1 fields
- nasa-gistemp-global.csv: unreadable: nasa-gistemp-global.csv: CSV error: record 1 (line: 2, byte: 25): found record with 19 fields, but the previous record has 1 fields
