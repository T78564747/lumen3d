# Eval corpus report

50 documents labelled; 50 evaluated, 0 skipped (file not fetched), 0 failed to ingest.

## Summary

| Measure | Result |
|---|---|
| Selector accuracy (chosen archetype acceptable; ingest failures count as wrong) | 94% (47/50) |
| Selector accuracy, strict (exactly the expected archetype) | 94% (47/50) |
| Selector accuracy, md | 100% (34/34) |
| Selector accuracy, pdf | 70% (7/10) |
| Selector accuracy, csv | 100% (6/6) |
| Key-equation recall, md | 93% (25/27) |
| Key-equation recall, pdf | 29% (2/7) |
| Stated-value recall | 100% (1/1) |
| Ingest + select time, median / max | 2 ms / 199 ms |

## Precision per chosen archetype

Of the documents the selector put in each archetype, how many belong there (PRD §6.2.2 selector precision).

| Chosen | Precision |
|---|---|
| mechanics | 100% (15/15) |
| waves | 93% (13/14) |
| data_landscape | 100% (8/8) |
| concept_map | 85% (11/13) |

## Confusion (rows: expected, columns: chosen)

| expected \ chosen | mechanics | waves | data_landscape | concept_map |
|---|---|---|---|---|
| mechanics | 15 | 1 | 0 | 2 |
| waves | 0 | 13 | 0 | 0 |
| data_landscape | 0 | 0 | 8 | 0 |
| concept_map | 0 | 0 | 0 | 11 |

## Per document

Best = the top-scoring archetype, shown even when its score fell below the offer threshold and a Concept Map was used.

| File | Expected | Chosen | Best score | Key equations | Values | Missed equations |
|---|---|---|---|---|---|---|
| projectile-motion.md | mechanics | mechanics | mechanics 0.67 | 2/2 | 0/0 |  |
| kinematics.md | mechanics | mechanics | mechanics 0.38 | 0/1 | 0/0 | `x = x_0 + v_0 t + \frac12 a t^2` |
| pendulum-mechanics.md | mechanics | mechanics | mechanics 0.33 | 1/1 | 0/0 |  |
| hooke-s-law.md | mechanics | mechanics | mechanics 0.21 | 1/1 | 0/0 |  |
| free-fall.md | mechanics | mechanics | mechanics 0.75 | 1/1 | 0/0 |  |
| simple-harmonic-motion.md | mechanics | mechanics | mechanics 0.53 | 2/2 | 0/0 |  |
| newton-s-laws-of-motion.md | mechanics | mechanics | mechanics 0.50 | 1/1 | 0/0 |  |
| equations-of-motion.md | mechanics | mechanics | mechanics 0.68 | 1/1 | 0/0 |  |
| terminal-velocity.md | mechanics | mechanics | mechanics 0.55 | 1/1 | 0/0 |  |
| elastic-collision.md | mechanics | mechanics | mechanics 0.45 | 1/1 | 0/0 |  |
| momentum.md | mechanics | mechanics | mechanics 0.75 | 1/1 | 0/0 |  |
| harmonic-oscillator.md | mechanics | mechanics | mechanics 0.58 | 1/1 | 0/0 |  |
| double-slit-experiment.md | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| snell-s-law.md | waves | waves | waves 0.75 | 1/1 | 0/0 |  |
| standing-wave.md | waves | waves | waves 0.71 | 1/1 | 0/0 |  |
| wave-interference.md | waves | waves | waves 0.75 | 0/0 | 0/0 |  |
| refraction.md | waves | waves | waves 0.30 | 0/1 | 0/0 | `\frac{\sin\theta_1}{\sin\theta_2} = \frac{v_1}{v_2} = \frac{n_2}{n_1}` |
| total-internal-reflection.md | waves | waves | waves 0.75 | 1/1 | 0/0 |  |
| string-vibration.md | waves | waves | waves 0.75 | 1/1 | 0/0 |  |
| diffraction-grating.md | waves | waves | waves 0.75 | 1/1 | 0/0 |  |
| young-s-interference-experiment.md | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| wavelength.md | waves | waves | waves 0.75 | 1/1 | 0/0 |  |
| saddle-point.md | data_landscape | data_landscape | data_landscape 0.73 | 1/1 | 0/0 |  |
| paraboloid.md | data_landscape | data_landscape | data_landscape 0.58 | 1/1 | 0/0 |  |
| history-of-physics.md | concept_map | concept_map | waves 0.07 | 0/0 | 0/0 |  |
| philosophy-of-physics.md | concept_map | concept_map | mechanics 0.06 | 0/0 | 0/0 |  |
| isaac-newton.md | concept_map | concept_map | waves 0.03 | 0/0 | 0/0 |  |
| scientific-method.md | concept_map | concept_map | waves 0.02 | 0/0 | 0/0 |  |
| atom.md | concept_map | concept_map | waves 0.04 | 0/0 | 0/0 |  |
| nuclear-fission.md | concept_map | concept_map | data_landscape 0.02 | 0/0 | 0/0 |  |
| ohm-s-law.md | concept_map | concept_map | mechanics 0.17 | 1/1 | 0/0 |  |
| ideal-gas-law.md | concept_map | concept_map | mechanics 0.16 | 1/1 | 0/0 |  |
| photoelectric-effect.md | concept_map | concept_map | waves 0.09 | 1/1 | 0/0 |  |
| entropy.md | concept_map | concept_map | data_landscape 0.02 | 1/1 | 0/0 |  |
| arxiv-2310.01776.pdf | mechanics | mechanics | mechanics 0.37 | 1/1 | 0/0 |  |
| arxiv-1206.6489.pdf | mechanics | concept_map ✗ | mechanics 0.12 | 0/1 | 0/0 | `y = u_y t + \frac12 a_y t^2` |
| arxiv-2103.14752.pdf | mechanics | mechanics | mechanics 0.23 | 0/1 | 0/0 | `L = \ell + R\theta + h` |
| arxiv-2104.08621.pdf | mechanics | concept_map ✗ | mechanics 0.15 | 0/1 | 1/1 | `T_0 = 2\pi\sqrt{L/g}` |
| arxiv-2410.14172.pdf | mechanics | mechanics | mechanics 0.41 | 0/1 | 0/0 | `F_D = k|v|v` |
| arxiv-2402.07904.pdf | mechanics | waves ✗ | waves 0.30 | 0/0 | 0/0 |  |
| arxiv-2506.15359.pdf | waves | waves | waves 0.33 | 1/1 | 0/0 |  |
| arxiv-2405.11586.pdf | waves | waves | waves 0.30 | 0/1 | 0/0 | `2d\sin\theta = n\lambda` |
| arxiv-2509.13924.pdf | waves (or concept_map) | waves | waves 0.30 | 0/0 | 0/0 |  |
| arxiv-2311.07158.pdf | concept_map (or mechanics) | concept_map | mechanics 0.12 | 0/0 | 0/0 |  |
| usgs-earthquakes-m6-2024.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| usgs-earthquakes-m2.5-2025-06.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| noaa-co2-mauna-loa-monthly.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| nasa-gistemp-global.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| nasa-exoplanets.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| jpl-fireballs.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
