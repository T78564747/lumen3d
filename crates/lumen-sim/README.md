# lumen-sim

Physics engine for Lumen3D (PRD §6.8). Rust, f64 throughout. One dependency: `rapier3d-f64` (with `enhanced-determinism`) for collisions. Each module's header comment gives its method, sources and validity limits.

Run the tests: `cargo test -p lumen-sim` (107 tests, about 12 s in a debug build).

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
| Waves | `waves` | ✅ | ✅ closed-form | ❌ | Simplified preview |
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

## Still open

- **Aeronautics validation**: needs NACA wind-tunnel or lifting-surface reference data.
- **External solvers**: none installed. LAMMPS (Homebrew, pulls GCC and Open MPI), OpenFOAM, SU2, Project Chrono and a PIC code each need installing before their adapters can be written and tested. The safety layer they must go through (`backends`) is done.
- **Waves** error estimate (leapfrog is a two-level scheme, so step doubling needs care).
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
