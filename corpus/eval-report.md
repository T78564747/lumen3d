# Eval corpus report

293 documents labelled; 293 evaluated, 0 skipped (file not fetched), 0 failed to ingest.

## Summary

| Measure | Result |
|---|---|
| Documents that become a working session (generate + build) | 100% (293/293) |
| Selector accuracy (chosen archetype acceptable; ingest failures count as wrong) | 92% (270/293) |
| Selector accuracy, strict (exactly the expected archetype) | 82% (239/293) |
| Selector accuracy, dev md | 100% (34/34) |
| Selector accuracy, dev pdf | 85% (41/48) |
| Selector accuracy, dev csv | 100% (6/6) |
| **Selector accuracy, holdout-3 (185 documents, labelled before their first run; md 88, pdf 85, csv 12)** | 94% (173/185) |
| **Selector precision, holdout-3 (macro average over chosen archetypes)** | 93% over 10 archetypes |
| PDF numbered-equation F1, dev | 0.84 (recall 63/75 = 84%, precision 59/70 = 84%) |
| **PDF numbered-equation F1, holdout-3** | 0.82 (recall 39/46 = 85%, precision 33/42 = 79%) |
| **Selector accuracy, holdout-2 (never used for tuning)** | 80% (16/20) |
| Key-equation recall, md | 100% (27/27) |
| Key-equation recall, pdf | 71% (5/7) |
| Stated-value recall | 100% (1/1) |
| Provenance accuracy (sampled citations), md | 99% (1158/1166) |
| Provenance accuracy (sampled citations), pdf | 93% (1261/1353) |
| Provenance accuracy (sampled citations), csv | 100% (124/124) |
| Ingest + select time, median / max | 31 ms / 1166 ms |

## Precision per chosen archetype

Of the documents the selector put in each archetype, how many belong there (PRD §6.2.2 selector precision).

| Chosen | Precision |
|---|---|
| mechanics | 90% (45/50) |
| waves | 88% (29/33) |
| data_landscape | 100% (20/20) |
| electromagnetism | 100% (13/13) |
| thermodynamics | 76% (13/17) |
| circuits | 80% (12/15) |
| kinetics | 100% (8/8) |
| quantum | 100% (7/7) |
| equation | 71% (5/7) |
| concept_map | 96% (118/123) |

## Confusion (rows: expected, columns: chosen)

| expected \ chosen | mechanics | waves | data_landscape | electromagnetism | thermodynamics | circuits | kinetics | quantum | equation | concept_map |
|---|---|---|---|---|---|---|---|---|---|---|
| mechanics | 43 | 2 | 0 | 0 | 1 | 1 | 0 | 0 | 1 | 6 |
| waves | 1 | 24 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 7 |
| data_landscape | 0 | 0 | 20 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| electromagnetism | 3 | 4 | 0 | 13 | 0 | 1 | 0 | 0 | 0 | 6 |
| thermodynamics | 0 | 0 | 0 | 0 | 11 | 0 | 0 | 0 | 0 | 1 |
| circuits | 0 | 0 | 0 | 0 | 0 | 10 | 0 | 0 | 0 | 0 |
| kinetics | 0 | 0 | 0 | 0 | 1 | 0 | 8 | 0 | 0 | 0 |
| quantum | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 7 | 0 | 4 |
| equation | 0 | 1 | 0 | 0 | 1 | 1 | 0 | 0 | 5 | 1 |
| concept_map | 3 | 2 | 0 | 0 | 2 | 1 | 0 | 0 | 1 | 98 |

## Per document

Best = the top-scoring archetype, shown even when its score fell below the offer threshold and a Concept Map was used.

| File | Expected | Chosen | Best score | Key equations | Values | Missed equations |
|---|---|---|---|---|---|---|
| projectile-motion.md | mechanics | mechanics | mechanics 0.75 | 2/2 | 0/0 |  |
| kinematics.md | mechanics | mechanics | mechanics 0.44 | 1/1 | 0/0 |  |
| pendulum-mechanics.md | mechanics | mechanics | mechanics 0.33 | 1/1 | 0/0 |  |
| hooke-s-law.md | mechanics | mechanics | mechanics 0.25 | 1/1 | 0/0 |  |
| free-fall.md | mechanics | mechanics | mechanics 0.75 | 1/1 | 0/0 |  |
| simple-harmonic-motion.md | mechanics | mechanics | mechanics 0.53 | 2/2 | 0/0 |  |
| newton-s-laws-of-motion.md | mechanics | mechanics | mechanics 0.65 | 1/1 | 0/0 |  |
| equations-of-motion.md | mechanics | mechanics | mechanics 0.75 | 1/1 | 0/0 |  |
| terminal-velocity.md | mechanics | mechanics | mechanics 0.68 | 1/1 | 0/0 |  |
| elastic-collision.md | mechanics | mechanics | mechanics 0.51 | 1/1 | 0/0 |  |
| momentum.md | mechanics | mechanics | mechanics 0.75 | 1/1 | 0/0 |  |
| harmonic-oscillator.md | mechanics | mechanics | mechanics 0.50 | 1/1 | 0/0 |  |
| double-slit-experiment.md | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| snell-s-law.md | waves | waves | waves 0.75 | 1/1 | 0/0 |  |
| standing-wave.md | waves | waves | waves 0.70 | 1/1 | 0/0 |  |
| wave-interference.md | waves | waves | waves 0.72 | 0/0 | 0/0 |  |
| refraction.md | waves | waves | waves 0.53 | 1/1 | 0/0 |  |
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
| ideal-gas-law.md | thermodynamics | thermodynamics | thermodynamics 0.61 | 1/1 | 0/0 |  |
| photoelectric-effect.md | concept_map | concept_map | waves 0.14 | 1/1 | 0/0 |  |
| entropy.md | concept_map (or thermodynamics) | thermodynamics | thermodynamics 0.36 | 1/1 | 0/0 |  |
| arxiv-2310.01776.pdf | mechanics | mechanics | mechanics 0.54 | 1/1 | 0/0 |  |
| arxiv-1206.6489.pdf | mechanics | mechanics | mechanics 0.25 | 0/1 | 0/0 | `y = u_y t + \frac12 a_y t^2` |
| arxiv-2103.14752.pdf | mechanics | mechanics | mechanics 0.37 | 0/1 | 0/0 | `L = \ell + R\theta + h` |
| arxiv-2104.08621.pdf | mechanics | mechanics | mechanics 0.43 | 1/1 | 1/1 |  |
| arxiv-2410.14172.pdf | mechanics | mechanics | mechanics 0.78 | 1/1 | 0/0 |  |
| arxiv-2402.07904.pdf | mechanics | waves ✗ | waves 0.30 | 0/0 | 0/0 |  |
| arxiv-2506.15359.pdf | waves | waves | waves 0.33 | 1/1 | 0/0 |  |
| arxiv-2405.11586.pdf | waves | waves | waves 0.53 | 1/1 | 0/0 |  |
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
| arxiv-2212.06949.pdf | mechanics | mechanics | mechanics 0.43 | 0/0 | 0/0 |  |
| arxiv-2308.00604.pdf | mechanics | mechanics | mechanics 0.50 | 0/0 | 0/0 |  |
| arxiv-2408.08938.pdf | mechanics | mechanics | mechanics 0.51 | 0/0 | 0/0 |  |
| arxiv-2409.19114.pdf | mechanics | mechanics | mechanics 0.23 | 0/0 | 0/0 |  |
| arxiv-2205.06231.pdf | mechanics | mechanics | mechanics 0.59 | 0/0 | 0/0 |  |
| arxiv-2202.05669.pdf | mechanics | mechanics | mechanics 0.58 | 0/0 | 0/0 |  |
| arxiv-1308.0822.pdf | waves | concept_map ✗ | waves 0.18 | 0/0 | 0/0 |  |
| arxiv-1608.00537.pdf | waves | concept_map ✗ | waves 0.09 | 0/0 | 0/0 |  |
| arxiv-2504.18159.pdf | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| arxiv-2206.07003.pdf | waves | concept_map ✗ | waves 0.17 | 0/0 | 0/0 |  |
| arxiv-2510.26689.pdf | waves (or concept_map) | waves | waves 0.75 | 0/0 | 0/0 |  |
| arxiv-2507.21368.pdf | waves | concept_map ✗ | waves 0.19 | 0/0 | 0/0 |  |
| arxiv-2401.08933.pdf | concept_map | concept_map | waves 0.06 | 0/0 | 0/0 |  |
| arxiv-2112.15171.pdf | concept_map | concept_map | waves 0.02 | 0/0 | 0/0 |  |
| arxiv-2402.09035.pdf | concept_map | concept_map | waves 0.11 | 0/0 | 0/0 |  |
| arxiv-2407.18638.pdf | concept_map | concept_map | waves 0.09 | 0/0 | 0/0 |  |
| arxiv-2502.08705.pdf | concept_map | concept_map | data_landscape 0.04 | 0/0 | 0/0 |  |
| arxiv-2112.12253.pdf | concept_map | concept_map | mechanics 0.02 | 0/0 | 0/0 |  |
| circular-motion.md | mechanics | mechanics | mechanics 0.73 | 0/0 | 0/0 |  |
| centripetal-force.md | mechanics | mechanics | mechanics 0.75 | 0/0 | 0/0 |  |
| friction.md | mechanics | mechanics | mechanics 0.30 | 0/0 | 0/0 |  |
| inclined-plane.md | mechanics | mechanics | mechanics 0.60 | 0/0 | 0/0 |  |
| work-physics.md | mechanics (or concept_map) | mechanics | mechanics 0.60 | 0/0 | 0/0 |  |
| kinetic-energy.md | mechanics | mechanics | mechanics 0.58 | 0/0 | 0/0 |  |
| potential-energy.md | mechanics (or concept_map) | mechanics | mechanics 0.33 | 0/0 | 0/0 |  |
| conservation-of-energy.md | mechanics (or concept_map) | thermodynamics ✗ | thermodynamics 0.50 | 0/0 | 0/0 |  |
| torque.md | mechanics (or concept_map) | mechanics | mechanics 0.21 | 0/0 | 0/0 |  |
| angular-momentum.md | mechanics (or concept_map) | mechanics | mechanics 0.44 | 0/0 | 0/0 |  |
| inelastic-collision.md | mechanics | mechanics | mechanics 0.30 | 0/0 | 0/0 |  |
| atwood-machine.md | mechanics | mechanics | mechanics 0.30 | 0/0 | 0/0 |  |
| conical-pendulum.md | mechanics | mechanics | mechanics 0.30 | 0/0 | 0/0 |  |
| drag-physics.md | mechanics | mechanics | mechanics 0.28 | 0/0 | 0/0 |  |
| sound.md | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| doppler-effect.md | waves | waves | waves 0.75 | 0/0 | 0/0 |  |
| resonance.md | waves (or mechanics) | circuits ✗ | circuits 0.44 | 0/0 | 0/0 |  |
| diffraction.md | waves | waves | waves 0.75 | 0/0 | 0/0 |  |
| thin-film-interference.md | waves | waves | waves 0.72 | 0/0 | 0/0 |  |
| beat-acoustics.md | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| lens.md | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| michelson-interferometer.md | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| huygens-fresnel-principle.md | waves | waves | waves 0.30 | 0/0 | 0/0 |  |
| lorentz-force.md | electromagnetism | electromagnetism | electromagnetism 0.67 | 0/0 | 0/0 |  |
| cyclotron.md | electromagnetism | electromagnetism | electromagnetism 0.75 | 0/0 | 0/0 |  |
| electric-field.md | electromagnetism | electromagnetism | electromagnetism 0.63 | 0/0 | 0/0 |  |
| magnetic-field.md | electromagnetism | electromagnetism | electromagnetism 0.30 | 0/0 | 0/0 |  |
| coulomb-s-law.md | electromagnetism | electromagnetism | electromagnetism 0.40 | 0/0 | 0/0 |  |
| cyclotron-motion.md | electromagnetism | electromagnetism | electromagnetism 0.75 | 0/0 | 0/0 |  |
| hall-effect.md | electromagnetism (or circuits) | electromagnetism | electromagnetism 0.75 | 0/0 | 0/0 |  |
| electric-charge.md | electromagnetism | electromagnetism | electromagnetism 0.24 | 0/0 | 0/0 |  |
| biot-savart-law.md | electromagnetism | electromagnetism | electromagnetism 0.30 | 0/0 | 0/0 |  |
| kinetic-theory-of-gases.md | thermodynamics | thermodynamics | thermodynamics 0.71 | 0/0 | 0/0 |  |
| boyle-s-law.md | thermodynamics | thermodynamics | thermodynamics 0.30 | 0/0 | 0/0 |  |
| charles-s-law.md | thermodynamics | thermodynamics | thermodynamics 0.30 | 0/0 | 0/0 |  |
| temperature.md | thermodynamics (or concept_map) | thermodynamics | thermodynamics 0.75 | 0/0 | 0/0 |  |
| pressure.md | thermodynamics (or concept_map) | thermodynamics | thermodynamics 0.30 | 0/0 | 0/0 |  |
| maxwell-boltzmann-distribution.md | thermodynamics | thermodynamics | thermodynamics 0.75 | 0/0 | 0/0 |  |
| heat-capacity.md | thermodynamics | thermodynamics | thermodynamics 0.30 | 0/0 | 0/0 |  |
| gas-laws.md | thermodynamics | thermodynamics | thermodynamics 0.62 | 0/0 | 0/0 |  |
| avogadro-s-law.md | thermodynamics | thermodynamics | thermodynamics 0.75 | 0/0 | 0/0 |  |
| rc-circuit.md | circuits | circuits | circuits 0.75 | 0/0 | 0/0 |  |
| rlc-circuit.md | circuits | circuits | circuits 0.62 | 0/0 | 0/0 |  |
| capacitor.md | circuits (or electromagnetism) | circuits | circuits 0.75 | 0/0 | 0/0 |  |
| resistor.md | circuits | circuits | circuits 0.78 | 0/0 | 0/0 |  |
| inductor.md | circuits (or electromagnetism) | circuits | circuits 0.30 | 0/0 | 0/0 |  |
| kirchhoff-s-circuit-laws.md | circuits | circuits | circuits 0.30 | 0/0 | 0/0 |  |
| series-and-parallel-circuits.md | circuits | circuits | circuits 0.59 | 0/0 | 0/0 |  |
| lc-circuit.md | circuits | circuits | circuits 0.38 | 0/0 | 0/0 |  |
| voltage-divider.md | circuits | circuits | circuits 0.30 | 0/0 | 0/0 |  |
| reaction-rate.md | kinetics | kinetics | kinetics 0.64 | 0/0 | 0/0 |  |
| arrhenius-equation.md | kinetics | kinetics | kinetics 0.75 | 0/0 | 0/0 |  |
| chemical-kinetics.md | kinetics | kinetics | kinetics 0.64 | 0/0 | 0/0 |  |
| rate-determining-step.md | kinetics | kinetics | kinetics 0.30 | 0/0 | 0/0 |  |
| half-life.md | kinetics (or equation) | kinetics | kinetics 0.53 | 0/0 | 0/0 |  |
| catalysis.md | kinetics (or concept_map) | kinetics | kinetics 0.30 | 0/0 | 0/0 |  |
| reaction-rate-constant.md | kinetics | kinetics | kinetics 0.78 | 0/0 | 0/0 |  |
| collision-theory.md | kinetics | thermodynamics ✗ | thermodynamics 0.45 | 0/0 | 0/0 |  |
| particle-in-a-box.md | quantum | quantum | quantum 0.70 | 0/0 | 0/0 |  |
| wave-function.md | quantum | quantum | quantum 0.41 | 0/0 | 0/0 |  |
| schr-dinger-equation.md | quantum | quantum | quantum 0.56 | 0/0 | 0/0 |  |
| uncertainty-principle.md | quantum | quantum | quantum 0.57 | 0/0 | 0/0 |  |
| quantum-tunnelling.md | quantum | concept_map ✗ | waves 0.18 | 0/0 | 0/0 |  |
| quantum-harmonic-oscillator.md | quantum | quantum | quantum 0.50 | 0/0 | 0/0 |  |
| matter-wave.md | quantum (or waves) | quantum | quantum 0.47 | 0/0 | 0/0 |  |
| bohr-model.md | quantum (or concept_map) | concept_map | mechanics 0.11 | 0/0 | 0/0 |  |
| exponential-decay.md | equation (or concept_map) | circuits ✗ | circuits 0.23 | 0/0 | 0/0 |  |
| radioactive-decay.md | equation (or kinetics, concept_map) | equation | data_landscape 0.01 | 0/0 | 0/0 |  |
| damping.md | equation (or mechanics) | waves ✗ | waves 0.24 | 0/0 | 0/0 |  |
| newton-s-law-of-cooling.md | equation (or thermodynamics) | thermodynamics | thermodynamics 0.30 | 0/0 | 0/0 |  |
| lotka-volterra-equations.md | equation (or concept_map) | equation | waves 0.01 | 0/0 | 0/0 |  |
| malthusian-growth-model.md | equation (or concept_map) | equation | mechanics 0.00 | 0/0 | 0/0 |  |
| van-der-pol-oscillator.md | equation (or concept_map) | equation | waves 0.06 | 0/0 | 0/0 |  |
| albert-einstein.md | concept_map | concept_map | waves 0.04 | 0/0 | 0/0 |  |
| marie-curie.md | concept_map | concept_map | kinetics 0.00 | 0/0 | 0/0 |  |
| philosophy-of-space-and-time.md | concept_map | concept_map | thermodynamics 0.04 | 0/0 | 0/0 |  |
| physics-education.md | concept_map | concept_map | mechanics 0.00 | 0/0 | 0/0 |  |
| galileo-galilei.md | concept_map | concept_map | mechanics 0.04 | 0/0 | 0/0 |  |
| michael-faraday.md | concept_map | concept_map | electromagnetism 0.06 | 0/0 | 0/0 |  |
| scientific-revolution.md | concept_map | concept_map | mechanics 0.04 | 0/0 | 0/0 |  |
| nobel-prize-in-physics.md | concept_map | concept_map | mechanics 0.00 | 0/0 | 0/0 |  |
| ernest-rutherford.md | concept_map | concept_map | mechanics 0.02 | 0/0 | 0/0 |  |
| speed-of-sound.md | waves | thermodynamics ✗ | thermodynamics 0.27 | 0/0 | 0/0 |  |
| gauss-s-law.md | electromagnetism | electromagnetism | electromagnetism 0.30 | 0/0 | 0/0 |  |
| equipartition-theorem.md | thermodynamics | thermodynamics | thermodynamics 0.60 | 0/0 | 0/0 |  |
| rate-equation.md | kinetics | kinetics | kinetics 0.72 | 0/0 | 0/0 |  |
| wave-packet.md | quantum | quantum | quantum 0.34 | 0/0 | 0/0 |  |
| history-of-thermodynamics.md | concept_map | thermodynamics ✗ | thermodynamics 0.30 | 0/0 | 0/0 |  |
| usgs-earthquakes-m5-2023.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| usgs-earthquakes-japan-m4.5-2024.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| usgs-earthquakes-california-2025-05.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| noaa-co2-mauna-loa-annual.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| noaa-co2-global-monthly.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| noaa-ch4-global-monthly.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| noaa-n2o-global-monthly.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| nasa-gistemp-northern-hemisphere.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| nasa-gistemp-zonal-annual.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| nasa-exoplanets-orbits.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| nasa-exoplanets-insolation.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| jpl-close-approaches-2024.csv | data_landscape | data_landscape | data_landscape 0.60 | 0/0 | 0/0 |  |
| arxiv-2612.39289.pdf | concept_map | concept_map | waves 0.05 | 0/0 | 0/0 |  |
| arxiv-2612.39272.pdf | concept_map | concept_map | waves 0.02 | 0/0 | 0/0 |  |
| arxiv-2612.38430.pdf | concept_map | concept_map | waves 0.05 | 0/0 | 0/0 |  |
| arxiv-2612.37048.pdf | concept_map | concept_map | thermodynamics 0.06 | 0/0 | 0/0 |  |
| arxiv-2612.35954.pdf | concept_map | concept_map | mechanics 0.01 | 0/0 | 0/0 |  |
| arxiv-2612.23411.pdf | concept_map | concept_map | mechanics 0.01 | 0/0 | 0/0 |  |
| arxiv-2612.09119.pdf | concept_map | concept_map | data_landscape 0.01 | 0/0 | 0/0 |  |
| arxiv-2612.08254.pdf | concept_map | concept_map | data_landscape 0.04 | 0/0 | 0/0 |  |
| arxiv-2611.41709.pdf | concept_map | concept_map | data_landscape 0.04 | 0/0 | 0/0 |  |
| arxiv-2611.28951.pdf | concept_map | concept_map | electromagnetism 0.02 | 0/0 | 0/0 |  |
| arxiv-2611.26894.pdf | concept_map | concept_map | data_landscape 0.06 | 0/0 | 0/0 |  |
| arxiv-2611.21228.pdf | concept_map | concept_map | mechanics 0.14 | 0/0 | 0/0 |  |
| arxiv-2611.18903.pdf | concept_map | concept_map | mechanics 0.01 | 0/0 | 0/0 |  |
| arxiv-2611.13404.pdf | concept_map | concept_map | mechanics 0.03 | 0/0 | 0/0 |  |
| arxiv-2612.36935.pdf | concept_map | concept_map | thermodynamics 0.07 | 0/0 | 0/0 |  |
| arxiv-2612.23381.pdf | concept_map (or quantum) | concept_map | waves 0.02 | 0/0 | 0/0 |  |
| arxiv-2611.35894.pdf | concept_map | concept_map | data_landscape 0.03 | 0/0 | 0/0 |  |
| arxiv-2611.22726.pdf | concept_map | concept_map | mechanics 0.06 | 0/0 | 0/0 |  |
| arxiv-2611.21965.pdf | concept_map (or waves) | waves | waves 0.38 | 0/0 | 0/0 |  |
| arxiv-2611.14565.pdf | concept_map (or circuits) | circuits | circuits 0.23 | 0/0 | 0/0 |  |
| arxiv-2610.22949.pdf | concept_map | concept_map | mechanics 0.02 | 0/0 | 0/0 |  |
| arxiv-2610.22154.pdf | concept_map | concept_map | mechanics 0.15 | 0/0 | 0/0 |  |
| arxiv-2610.14311.pdf | concept_map | concept_map | waves 0.00 | 0/0 | 0/0 |  |
| arxiv-2610.04458.pdf | concept_map | concept_map | mechanics 0.08 | 0/0 | 0/0 |  |
| arxiv-2609.34912.pdf | concept_map | concept_map | waves 0.06 | 0/0 | 0/0 |  |
| arxiv-2609.35843.pdf | concept_map | concept_map | mechanics 0.06 | 0/0 | 0/0 |  |
| arxiv-2609.35830.pdf | concept_map | concept_map | mechanics 0.01 | 0/0 | 0/0 |  |
| arxiv-2609.24715.pdf | concept_map | concept_map | waves 0.02 | 0/0 | 0/0 |  |
| arxiv-2609.23887.pdf | concept_map | concept_map | data_landscape 0.01 | 0/0 | 0/0 |  |
| arxiv-2609.22578.pdf | concept_map | concept_map | mechanics 0.00 | 0/0 | 0/0 |  |
| arxiv-2609.21809.pdf | concept_map | concept_map | waves 0.01 | 0/0 | 0/0 |  |
| arxiv-2609.21037.pdf | concept_map | concept_map | thermodynamics 0.01 | 0/0 | 0/0 |  |
| arxiv-2610.40376.pdf | concept_map | concept_map | mechanics 0.04 | 0/0 | 0/0 |  |
| arxiv-2610.08721.pdf | concept_map (or circuits, mechanics, equation) | concept_map | circuits 0.18 | 0/0 | 0/0 |  |
| arxiv-2610.06314.pdf | mechanics (or electromagnetism, circuits, equation) | circuits | circuits 0.23 | 0/0 | 0/0 |  |
| arxiv-2610.00764.pdf | concept_map | concept_map | electromagnetism 0.14 | 0/0 | 0/0 |  |
| arxiv-2609.36401.pdf | quantum (or concept_map) | concept_map | data_landscape 0.26 | 0/0 | 0/0 |  |
| arxiv-2609.28221.pdf | concept_map (or kinetics, circuits) | concept_map | data_landscape 0.06 | 0/0 | 0/0 |  |
| arxiv-2609.28100.pdf | concept_map | concept_map | waves 0.11 | 0/0 | 0/0 |  |
| arxiv-2609.24067.pdf | mechanics (or concept_map) | mechanics | mechanics 0.32 | 0/0 | 0/0 |  |
| arxiv-2609.18817.pdf | concept_map | concept_map | data_landscape 0.03 | 0/0 | 0/0 |  |
| arxiv-2610.00175.pdf | concept_map | concept_map | waves 0.04 | 0/0 | 0/0 |  |
| arxiv-2609.10717.pdf | concept_map | concept_map | waves 0.11 | 0/0 | 0/0 |  |
| arxiv-2609.09584.pdf | concept_map | concept_map | mechanics 0.07 | 0/0 | 0/0 |  |
| arxiv-2608.21618.pdf | concept_map | concept_map | mechanics 0.01 | 0/0 | 0/0 |  |
| arxiv-2608.14459.pdf | concept_map | concept_map | data_landscape 0.05 | 0/0 | 0/0 |  |
| arxiv-2608.12533.pdf | concept_map | concept_map | mechanics 0.01 | 0/0 | 0/0 |  |
| arxiv-2608.12523.pdf | concept_map | concept_map | mechanics 0.00 | 0/0 | 0/0 |  |
| arxiv-2608.12437.pdf | concept_map | concept_map | circuits 0.05 | 0/0 | 0/0 |  |
| arxiv-2608.06200.pdf | concept_map | concept_map | data_landscape 0.02 | 0/0 | 0/0 |  |
| arxiv-2608.00798.pdf | concept_map | concept_map | circuits 0.10 | 0/0 | 0/0 |  |
| arxiv-2609.16243.pdf | mechanics (or data_landscape) | mechanics | mechanics 0.30 | 0/0 | 0/0 |  |
| arxiv-2609.12869.pdf | concept_map | concept_map | mechanics 0.03 | 0/0 | 0/0 |  |
| arxiv-2608.28764.pdf | electromagnetism (or mechanics) | mechanics | mechanics 0.37 | 0/0 | 0/0 |  |
| arxiv-2609.27975.pdf | concept_map | concept_map | mechanics 0.08 | 0/0 | 0/0 |  |
| arxiv-2608.13977.pdf | concept_map (or mechanics) | concept_map | mechanics 0.08 | 0/0 | 0/0 |  |
| arxiv-2608.11157.pdf | mechanics (or concept_map) | mechanics | mechanics 0.39 | 0/0 | 0/0 |  |
| arxiv-2608.09430.pdf | concept_map (or quantum) | concept_map | data_landscape 0.08 | 0/0 | 0/0 |  |
| arxiv-2608.01491.pdf | concept_map (or mechanics) | concept_map | mechanics 0.06 | 0/0 | 0/0 |  |
| arxiv-2607.29385.pdf | concept_map | concept_map | waves 0.01 | 0/0 | 0/0 |  |
| arxiv-2612.38149.pdf | concept_map | concept_map | mechanics 0.10 | 0/0 | 0/0 |  |
| arxiv-2612.22695.pdf | equation (or concept_map) | concept_map | circuits 0.08 | 0/0 | 0/0 |  |
| arxiv-2612.29181.pdf | concept_map (or mechanics) | concept_map | mechanics 0.06 | 0/0 | 0/0 |  |
| arxiv-2612.08951.pdf | concept_map (or circuits) | mechanics ✗ | mechanics 0.29 | 0/0 | 0/0 |  |
| arxiv-2612.01441.pdf | waves (or concept_map) | waves | waves 0.32 | 0/0 | 0/0 |  |
| arxiv-2612.01111.pdf | concept_map (or mechanics) | concept_map | mechanics 0.14 | 0/0 | 0/0 |  |
| arxiv-2611.40005.pdf | concept_map (or mechanics) | mechanics | mechanics 0.51 | 0/0 | 0/0 |  |
| arxiv-2611.38225.pdf | electromagnetism (or concept_map) | mechanics ✗ | mechanics 0.55 | 0/0 | 0/0 |  |
| arxiv-2611.35027.pdf | waves (or concept_map) | concept_map | mechanics 0.17 | 0/0 | 0/0 |  |
| arxiv-2611.21282.pdf | thermodynamics (or concept_map) | concept_map | mechanics 0.15 | 0/0 | 0/0 |  |
| arxiv-2611.13149.pdf | mechanics (or concept_map) | concept_map | mechanics 0.06 | 0/0 | 0/0 |  |
| arxiv-2611.12401.pdf | concept_map | concept_map | kinetics 0.14 | 0/0 | 0/0 |  |
| arxiv-2611.08545.pdf | mechanics (or concept_map) | concept_map | mechanics 0.16 | 0/0 | 0/0 |  |
| arxiv-2611.06243.pdf | concept_map (or mechanics) | concept_map | mechanics 0.15 | 0/0 | 0/0 |  |
| arxiv-2610.41635.pdf | concept_map (or mechanics) | concept_map | mechanics 0.07 | 0/0 | 0/0 |  |
| arxiv-2610.37907.pdf | electromagnetism (or waves, concept_map) | waves | waves 0.23 | 0/0 | 0/0 |  |
| arxiv-2610.36398.pdf | equation (or concept_map) | equation | waves 0.10 | 0/0 | 0/0 |  |
| arxiv-2610.25187.pdf | mechanics (or concept_map) | concept_map | mechanics 0.09 | 0/0 | 0/0 |  |
| arxiv-2610.21826.pdf | waves (or concept_map) | concept_map | mechanics 0.08 | 0/0 | 0/0 |  |
| arxiv-2610.14845.pdf | electromagnetism (or concept_map) | concept_map | electromagnetism 0.15 | 0/0 | 0/0 |  |
| arxiv-2610.11020.pdf | concept_map (or mechanics) | concept_map | mechanics 0.06 | 0/0 | 0/0 |  |
| arxiv-2611.31244.pdf | concept_map | mechanics ✗ | mechanics 0.26 | 0/0 | 0/0 |  |
| arxiv-2610.03776.pdf | waves (or concept_map) | mechanics ✗ | mechanics 0.54 | 0/0 | 0/0 |  |
| arxiv-2609.36320.pdf | mechanics (or concept_map) | concept_map | mechanics 0.19 | 0/0 | 0/0 |  |
| arxiv-2609.35145.pdf | waves (or concept_map) | concept_map | mechanics 0.05 | 0/0 | 0/0 |  |
| arxiv-2312.17671.pdf | mechanics (or equation) | mechanics | mechanics 0.46 | 0/0 | 0/0 |  |
| arxiv-2312.17268.pdf | electromagnetism (or concept_map) | concept_map | data_landscape 0.50 | 0/0 | 0/0 |  |
| arxiv-2312.15800.pdf | mechanics (or concept_map) | concept_map | mechanics 0.07 | 0/0 | 0/0 |  |
| arxiv-2312.14554.pdf | electromagnetism (or concept_map) | concept_map | data_landscape 0.19 | 0/0 | 0/0 |  |
| arxiv-2312.10367.pdf | electromagnetism (or concept_map) | electromagnetism | electromagnetism 0.29 | 0/0 | 0/0 |  |
| arxiv-2312.01132.pdf | electromagnetism (or concept_map) | concept_map | electromagnetism 0.19 | 0/0 | 0/0 |  |
| arxiv-2311.17652.pdf | electromagnetism (or concept_map) | mechanics ✗ | mechanics 0.47 | 0/0 | 0/0 |  |
| arxiv-2311.15877.pdf | electromagnetism (or concept_map) | electromagnetism | electromagnetism 0.21 | 0/0 | 0/0 |  |
| arxiv-2311.14854.pdf | concept_map (or circuits) | concept_map | data_landscape 0.07 | 0/0 | 0/0 |  |
| arxiv-2311.10264.pdf | mechanics (or concept_map) | concept_map | mechanics 0.09 | 0/0 | 0/0 |  |
| arxiv-2311.06935.pdf | concept_map (or mechanics) | concept_map | data_landscape 0.26 | 0/0 | 0/0 |  |
| arxiv-2311.06313.pdf | electromagnetism (or waves, concept_map) | waves | waves 0.36 | 0/0 | 0/0 |  |
| arxiv-2311.01970.pdf | concept_map (or waves) | equation ✗ | mechanics 0.16 | 0/0 | 0/0 |  |
| arxiv-2311.01765.pdf | electromagnetism (or waves, concept_map) | waves | waves 0.23 | 0/0 | 0/0 |  |
| arxiv-2311.02080.pdf | electromagnetism (or concept_map) | waves ✗ | waves 0.30 | 0/0 | 0/0 |  |
| arxiv-2310.12191.pdf | electromagnetism (or concept_map) | circuits ✗ | circuits 0.39 | 0/0 | 0/0 |  |
| arxiv-2310.08734.pdf | mechanics (or waves, concept_map) | equation ✗ | mechanics 0.11 | 0/0 | 0/0 |  |
| arxiv-2310.01223.pdf | concept_map (or mechanics) | concept_map | mechanics 0.03 | 0/0 | 0/0 |  |
| arxiv-2408.05853.pdf | concept_map (or data_landscape) | concept_map | data_landscape 0.04 | 0/0 | 0/0 |  |
| arxiv-2408.04070.pdf | concept_map | concept_map | data_landscape 0.20 | 0/0 | 0/0 |  |
| arxiv-2408.07077.pdf | mechanics (or concept_map) | mechanics | mechanics 0.75 | 0/0 | 0/0 |  |
| arxiv-2407.18464.pdf | electromagnetism (or concept_map) | concept_map | electromagnetism 0.13 | 0/0 | 0/0 |  |
| arxiv-2408.01451.pdf | mechanics (or circuits, concept_map) | mechanics | mechanics 0.30 | 0/0 | 0/0 |  |
| arxiv-2408.01442.pdf | concept_map (or mechanics) | waves ✗ | waves 0.31 | 0/0 | 0/0 |  |
| arxiv-2406.15454.pdf | concept_map (or thermodynamics) | concept_map | thermodynamics 0.02 | 0/0 | 0/0 |  |
| arxiv-2406.00747.pdf | concept_map | concept_map | waves 0.02 | 0/0 | 0/0 |  |
| arxiv-2405.19435.pdf | concept_map (or data_landscape) | concept_map | mechanics 0.12 | 0/0 | 0/0 |  |
| arxiv-2405.03822.pdf | concept_map (or data_landscape) | concept_map | mechanics 0.05 | 0/0 | 0/0 |  |
| arxiv-2404.18643.pdf | quantum (or concept_map) | concept_map | data_landscape 0.12 | 0/0 | 0/0 |  |
| arxiv-2405.10956.pdf | concept_map | concept_map | thermodynamics 0.07 | 0/0 | 0/0 |  |
| arxiv-2403.17355.pdf | concept_map (or quantum) | concept_map | mechanics 0.00 | 0/0 | 0/0 |  |
| arxiv-2403.07190.pdf | concept_map (or data_landscape) | concept_map | mechanics 0.03 | 0/0 | 0/0 |  |
| arxiv-2403.12081.pdf | concept_map (or data_landscape) | concept_map | data_landscape 0.05 | 0/0 | 0/0 |  |
| arxiv-2402.09856.pdf | electromagnetism (or concept_map) | electromagnetism | electromagnetism 0.30 | 0/0 | 0/0 |  |
| arxiv-2401.17453.pdf | concept_map (or mechanics) | concept_map | kinetics 0.08 | 0/0 | 0/0 |  |
| arxiv-2401.17103.pdf | concept_map | concept_map | mechanics 0.03 | 0/0 | 0/0 |  |
| arxiv-2401.15580.pdf | electromagnetism (or concept_map) | concept_map | circuits 0.11 | 0/0 | 0/0 |  |
| arxiv-2401.09676.pdf | concept_map (or mechanics) | concept_map | mechanics 0.02 | 0/0 | 0/0 |  |
