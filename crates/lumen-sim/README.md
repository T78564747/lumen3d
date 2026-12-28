# lumen-sim

Physics engine for Lumen3D (PRD §6.8). Rust, f64 throughout. One dependency: `rapier3d-f64` (with `enhanced-determinism`) for collisions. Each module's header comment gives its method, sources and validity limits.

Run the tests: `cargo test -p lumen-sim` (108 tests, about 12 s in a debug build).

## Physics settings (per object, plus master switches)

Every `RigidBody` has `settings: BodySettings`, and the `World` (the space) has `settings: WorldSettings`. An effect acts on a body only when both its own switch and the world's master switch are on. All switches start on.

| Switch | Per object | World master | Effect when off |
|---|---|---|---|
| `simulate` | ✅ | — | body frozen in place; ignores forces, impulses, collisions |
| `gravity` | ✅ | ✅ | no gravity |
| `drag` | ✅ | ✅ | no air drag (`RigidBody::drag`) |
| `damping` | ✅ | ✅ | no linear/angular damping |
| `rotation` | ✅ | — | body never turns |
| `gyroscopic` | ✅ | — | no gyroscopic torque (lopsided bodies tumble wrongly; native solver) |
| `external_forces` | ✅ | — | `apply_force`, `apply_torque`, `apply_impulse_at_point` ignored |
| `collisions` | ✅ | ✅ | passes through other bodies (rapier solver; needs `shape`) |
| `electromagnetism` | ✅ | ✅ | no Lorentz force from `World::electric_field` / `magnetic_field` on `charge` |

```rust
let mut world = World::new(Solver::Rapier);             // Rapier for collisions, Native otherwise
let ball = world.add_body(RigidBody::with_shape(pose, 1.0, Shape::Sphere { radius: 0.25 }));
world.body_mut(ball).settings.gravity = false;          // this object floats
world.settings.collisions = false;                       // nothing collides
```

## Status (26 Dec 2026)

Grades come from `report::info(domain).grade()`: **Verified engineering** needs verification tests, validation against the PRD §6.8 reference, and error estimates returned with results.

| Domain | Module | Verified | Validated against | Error estimates | Grade |
|---|---|---|---|---|---|
| Rigid bodies, contact-free | `dynamics` | ✅ analytic + convergence | ✅ closed-form | ✅ `step_with_error` | Verified engineering |
| Rigid bodies with contacts | `contacts` | behaviour tests only (rest height, bounce, stacking, switches) | ❌ no reference named | ❌ | Simplified preview |
| Waves | `waves` | ✅ | ✅ closed-form | ✅ Richardson (coarse companion) | Verified engineering |
| Optics | `optics` | ✅ | ✅ closed-form | ✅ exact formulas | Verified engineering |
| Electromagnetism | `em` | ✅ | ✅ closed-form | ✅ exact formulas (field lines: none) | Verified engineering |
| Thermodynamics | `gas`, `diffusion` | ✅ | ✅ PV = NkT, Gaussian | ✅ standard error, step doubling | Verified engineering |
| Electronics | `circuit` | ✅ | ✅ **ngspice-47**, 5 netlists | ✅ `transient_adaptive` | Verified engineering |
| Quantum | `quantum` | ✅ | ✅ exact solutions | ✅ step doubling | Verified engineering |
| Reaction kinetics | `kinetics` | ✅ | ✅ **Cantera 3.2**, 2 mechanisms | ✅ accumulated local error | Verified engineering |
| Aeronautics | `aero` | ✅ | ❌ NACA data not supplied | ❌ | Simplified preview |
| Plasma, single particles | `plasma` | ✅ | ✅ closed-form | ✅ step doubling | Verified engineering |
| Fluids | `sph` | preview | — | — | Simplified preview |
| Soft bodies | `softbody` | preview | — | — | Simplified preview |
| Fracture & explosions | `destruction` | preview | — | — | Simplified preview |
| External backends | `backends` | input templates, directive scanner, sandboxed runner | — | — | no solver adapters yet |

Reference data lives in `tests/fixtures/`: `ngspice/` (netlists + `generate.sh`, ngspice-47) and `cantera/` (`mechanisms.yaml` + `generate.py`, Cantera 3.2). Tests read the stored data, so neither tool is needed to run them.

## Deferred domains (PRD-3 §7)

Nine of the fourteen domains are Verified engineering. The other five stay **Simplified preview**: sessions that use
them show that grade, and they are deferred, not hidden. Each is listed with why, and what would move it to Verified.

| Domain | Why it is deferred | What would make it Verified |
|---|---|---|
| Rigid bodies with contacts (`contacts`, rapier3d) | A game-style contact model (sequential impulses, position correction). Bounces and friction follow the restitution and Coulomb models, but contact-rich scenes (stacks, many bodies) have no engineering reference, and contacts return no error estimate. | Validation against a reference DEM or multibody code (e.g. Project Chrono) or measured bounce and sliding data, plus a per-contact error estimate. Physics track, after v1 (PRD Q10). |
| Aeronautics (`aero`) | The vortex-lattice solver is verified against exact thin-wing results, but not validated: no wind-tunnel data has been supplied. | NACA wind-tunnel or lifting-surface reference data (offered by the project owner), and an error estimate from lattice refinement. |
| Fluids (`sph`) | A weakly compressible SPH preview: no convergence study, no reference, viscosity above water's. Engineering-grade flow is meant to come from an external solver. | An OpenFOAM or SU2 adapter (backend choice is open, PRD Q9) validated on a standard case such as the dam break. |
| Soft bodies (`softbody`) | Position-based dynamics: stiffness is not a material modulus, so results are not physical quantities. | An FEM formulation with material moduli, checked against beam theory (e.g. cantilever deflection) and convergence under refinement. |
| Fracture and explosions (`destruction`) | Blast impulses and equal box fragments: no material strength or crack paths. | A fracture model with material toughness, validated against experiments. Outside the intro-mechanics pilot's scope; after v1. |

## Still open

- **Aeronautics validation**: needs NACA wind-tunnel or lifting-surface reference data.
- **External solvers**: none installed. LAMMPS (Homebrew, pulls GCC and Open MPI), OpenFOAM, SU2, Project Chrono and a PIC code each need installing before their adapters can be written and tested. The safety layer they must go through (`backends`) is done.
- **Contact validation reference** for rapier scenes.
- **Kinetics**: no third-body, falloff or equilibrium reverse rates, so GRI-Mech 3.0 itself cannot run yet.
- **Electronics**: no BJTs, MOSFET body effect or device capacitances.

## Known limits worth remembering

- `circuit`: Newton limiting for MOSFETs is a simple clamp (0.5 V gate, 2 V drain per iteration), not SPICE's `fetlim`.
- `sph`: grid neighbour search (about 6.6 ms per step for 8,000 particles, release build); viscosity far above water's; pressure clamped at zero.
- `quantum`: 20 qubits max (16 MB); 1D Schrödinger only, hard walls.
- `backends`: the code-execution directive lists come from memory of each tool's docs; re-check them against current documentation.
- Cross-platform determinism: native solvers use `std` `sin`/`cos`/`exp`, which can differ in the last bits between platforms; PRD §6.2.5 allows 1e-6 relative across platforms.

## Licence

`dynamics` and the math types in `lib.rs` are an altered Rust port of ReactPhysics3D (zlib licence, © 2010–2024 Daniel Chappuis); see `LICENSE-reactphysics3d`. The original C++ source is kept for reference in `../../reference/reactphysics3d`.
