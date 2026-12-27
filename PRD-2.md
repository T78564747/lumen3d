# PRD: Lumen3D — Interactive 3D Learning Sessions from Research Papers & Course Material

**Version:** 0.7 (Draft) | **Date:** 27 Dec 2026 | **Language:** Rust-first | **GUI:** Rust-native (no Electron/WebView)

> **Changes from 0.6:** M1 decisions by the project owner (27 Dec 2026): physics first with an introductory-mechanics pilot (Q3, Q6); fully open source, MIT OR Apache-2.0, pending a legal check (Q4); narrated walkthrough video export is a v1 goal for M4 (Q7, goal 7, §6.3.5, §15.4); the engineering physics track starts after v1 (Q10). Eval corpus labels reviewed and accepted (§10.3).
>
> **Changes from 0.5:** engine decided by the M0 spike: custom wgpu renderer in eframe (§8.2, Q1). Spec `Body` gains `position`, `velocity`, `fixed` (§8.6); Markdown locator is `Heading{path, line}` (§8.5); Concept Graph schema published at `schemas/concept-graph.v1.json`; implemented in `crates/lumen-core` with the published schema at `schemas/session-spec.v1.json`.
>
> **Changes from 0.4:** per-object physics settings with world master switches (§6.3.3, §6.8, §8.6); body `settings`, `charge`, `restitution`, `friction` and world `fields` in the Spec.
>
> **Changes from 0.3:** §6.8 now covers the v1 domains (waves/optics, electromagnetism, thermodynamics), names a validation reference and maximum grade per domain (rigid bodies with contacts capped at Simplified preview), fixes the solver per Spec at load, and limits quantum to 20 qubits; physics grade is computed, never authored; `physics` section added to the Spec (§8.6) and to `get_state` (§6.4.2); external-solver input safety rule (§9.3); f64 crate variants and rapier determinism settings (§8.2); goal 6 marked post-v1; selector weights marked as starting values; implementation status moved to `crates/lumen-sim/README.md`.
>
> **Changes from 0.2:** added §6.8 Physics Engine (`lumen-sim`: native solvers plus optional external engineering backends, engineering standard, physics-grade labels); goal 6; external-backend rule in §8.1; physics test requirements in §10; related archetypes, risks and open questions.

> **Changes from 0.1:** defined Concept Graph and Session Spec schemas; specified the archetype selector and no-LLM path; aligned roadmap, priorities and acceptance criteria per milestone; resolved stack contradictions (Rust-first policy, binary budget, symbolica/H.264); specified agent API, security, determinism, accessibility for the 3D scene, telemetry/consent, measurement methods, platforms and open-question owners. Items marked **[Decision]** are proposed defaults — override before M0 ends.

---

## 1. Summary
Lumen3D is a lightweight, native desktop application and agent-connectable tool that converts research papers, course modules and study data into interactive 3D simulation "sessions". Users learn by manipulating objects with the mouse (drag, rotate, scrub, perturb parameters) and watching physics-based, real-world-like behavior respond. AI agents call Lumen3D through MCP (stdio + Streamable HTTP) to generate, edit and launch sessions. Every generated element links back to the source passage it came from.

## 2. Problem
- Papers and course modules are dense, static text, equations and 2D figures.
- Learners struggle to build intuition for dynamic, spatial or multi-variable concepts (physics, chemistry, ML, data-heavy research).
- Existing interactive tools are Electron/browser based: heavy RAM/CPU/GPU use, battery drain, fan noise on modest laptops.
- AI agents can summarize content but cannot produce explorable, source-grounded simulations.

## 3. Goals
1. Ingest documents and data and produce a structured, provenance-linked **Concept Graph** (§6.1, §8.5).
2. Generate interactive 3D sessions from a declarative **Session Spec** (§8.6) — with or without an LLM.
3. Expose a stable agent interface (MCP server, CLI, Rust SDK) so any AI agent can create and control sessions.
4. Be resource-efficient: low idle CPU, adaptive GPU load, quiet and battery friendly on reference hardware (§7.1).
5. Rust-first single native binary; core functionality fully offline (§7.3).
6. **Post-v1 goal** (physics track, §6.8, §12 Later; starts after v1, staffing to be decided, Q10): engineering-grade solvers for electronics, quantum, reaction kinetics, aeronautics, and external engineering backends. v1 itself ships only the physics-grade labels (§6.2.7) and the solvers of the v1 archetypes.
7. Export a guided session as a **narrated walkthrough video** (steps, captions and text-to-speech → MP4), so notes become a shareable video (M4; Q7).

### Non-Goals (v1)
- VR/AR headsets, multiplayer classrooms, a full LMS, training foundation models.
- Anatomy and other domains needing licensed high-detail 3D assets.
- Arbitrary user code inside sessions (scripting is P2, sandboxed).
- Guaranteeing a domain-specific simulation for every document — documents with no matching archetype get the Concept Map fallback (§6.2.2).

## 4. Target Users / Personas
| Persona | Need | v1 primary? |
|---|---|---|
| Student | Grasp a course module visually and quickly | **Yes** |
| Researcher | Explore a paper's model/data, test parameters | **Yes** |
| AI agent developer | Plug-in tool that outputs interactive learning artifacts | **Yes** (from M2) |
| Educator | Turn lecture material into shareable, correctable sessions | Secondary (editor M3, bundles M4) |
| Low-spec hardware user | Smooth experience on integrated GPU / older laptop | Constraint on all of the above |

## 5. User Stories (with acceptance tests)
| ID | Story | Accepted when | Milestone |
|---|---|---|---|
| US1 | As a student, I drop in a PDF and get a 3D session explaining its main ideas, with sliders and draggable objects. | A 20-page text-layer PDF from the eval corpus (§10.3) yields an interactive session in ≤ 60 s on reference hardware, no LLM required. | M1 |
| US2 | As a user, I grab an object, throw it, change gravity/mass and see realistic response. | Mechanics archetype passes analytic tests (§10.2); drag/throw meets latency target (§7.2). | M1 |
| US3 | As a researcher, I load a CSV and view it as an explorable 3D scatter/surface with linked columns. | CSV ≤ 1M rows renders as scatter/surface; hovering a point shows row/column provenance. | M1 |
| US4 | As an agent, I call `create_session` and receive a session ID and preview image. | MCP conformance test in CI creates, patches and captures a session headless (§6.4). | M2 |
| US5 | As a user on battery, the app lowers frame rate and quality without breaking the experience. | On battery: frame cap 30 fps, shadows/particles reduced, simulation results unchanged (determinism §6.2.5). | M3 |
| US6 | As a learner, I ask "why?" on any object and get a source-cited explanation. | Offline: shows the linked source passages (retrieval only). With LLM: generated answer citing ≥ 1 passage; uncited answers are not shown. | M1 (retrieval) / M2 (LLM) |
| US7 | As an educator, I fix a wrongly generated parameter, step text or provenance link and save the session. | Spec editor edits persist and re-validate (§6.3.4). | M3 |

## 6. Functional Requirements

Priority key: **P0** = required for v1.0, **P1** = v1.x, **P2** = later. Every requirement has a milestone in §12.

### 6.1 Ingestion
| Format | Priority | Milestone | Provenance unit |
|---|---|---|---|
| Markdown | P0 | M1 | heading path + line |
| PDF with text layer (text, equations as text/MathML, figure captions) | P0 | M1 | page + bounding box |
| CSV | P0 | M1 | row + column |
| LaTeX source | P0 | M3 | file + line |
| HTML | P0 | M3 | DOM path |
| JSON / Jupyter (`.ipynb`) | P0 | M3 | cell index + line / JSON pointer |
| Parquet, PPTX, DOCX | P1 | M4 | slide/paragraph/row |
| Scanned PDF (OCR), equations inside images | P2 | Later | page + bbox |

- **Extract:** concepts, entities, equations, variables (with units where stated), relationships, datasets, figures (image + caption), citations.
- **Output:** a Concept Graph (§8.5) where every node carries ≥ 1 provenance link.
- **Language:** English is first-class. Non-English documents are ingested best-effort; quality is not guaranteed without an LLM.
- **Failure handling:** a document that yields no extractable text (e.g. scanned) fails with a clear message ("No text layer found — OCR is not yet supported") and never hangs. Partial extraction is surfaced as warnings, not silently dropped.
- **Limits (defaults, configurable):** 500 pages / 200 MB per document, 1M rows / 2 GB per dataset, 60 s parse timeout per file. Exceeding a limit is a user-visible error.
- **Correction UI (P0, M3):** user can fix an extracted equation, variable, unit or provenance link; corrections are stored alongside the source and re-used on re-ingest.
- **URLs:** `ingest_source(url)` downloads only with network permission granted (§9.2); offline it returns `NETWORK_DISABLED`.

### 6.2 Session Generation

#### 6.2.1 Pipeline
Concept Graph → **Archetype Selector** → **Spec Builder** (template fill, optional LLM) → **Validator** → Sim + Render.
On validation failure: LLM path retries up to 2× with validator errors fed back; then falls back to the template-only spec; if that also fails, the Concept Map fallback is produced. A session is always produced unless ingestion itself failed.

#### 6.2.2 Archetype Selector (deterministic, no LLM required)
- Each archetype ships a **match manifest** (data, in `templates/<archetype>/manifest.ron`):
  - equation signatures (e.g. `F = m a`, second-order ODE in one spatial variable, wave equation form),
  - variable/unit patterns (e.g. velocity [m/s], wavelength [m], charge [C]),
  - keyword lexicon with weights,
  - data-shape rules (e.g. ≥ 3 numeric columns → data landscape).
- Score = weighted sum, normalized 0–1, of: **equations 0.45** (matched equations over max(2, 20% of the document's parsed equations); an equation matching several archetypes' signatures is shared between them), **units 0.10**, **data shape 0.15**, **keywords 0.30** (weighted keyword mentions per 1000 words, full at 15). A document with no equations whose dataset meets the manifest's numeric-column minimum gets full equation credit (its columns are its structure).
- *Tuning (M1, 2026-12-27):* the PRD's starting values (0.5/0.25/0.15/0.10, offer at 0.35) scored 58% on the 50-document eval corpus. Keyword presence saturated and equation matches ignored how much of a document they covered, so both became proportional; weights and the offer threshold were then set on the corpus's 34 Markdown documents, with the 10 PDFs and 6 CSVs held out. Keyword density is computed over the whole document (ingest records word and word-pair counts in the Concept Graph's `text` field), not the graph's section summaries. Result: dev set 98% (49/50); holdout-2 75% (15/20). Earlier, after PDF maths reconstruction: dev set 96% (Markdown 100% in-sample, PDFs 80%, CSVs 100%); on 20 further PDFs labelled before their first run (holdout-2), 75%. Holdout misses were all physics papers falling to the Concept Map (two non-English, two with vocabulary outside the keyword lists, one at 0.18); no Concept Map paper was mis-assigned. The offer threshold rests on 11 negative documents (max 0.17 against 0.21 for the weakest positive), so re-check it as the corpus grows toward 150 (M3).
- Score ≥ 0.6 → archetype chosen. 0.20–0.6 → top-3 offered to the user (or returned to the agent) to pick. < 0.20 → **Concept Map 3D** fallback (interactive 3D graph of the Concept Graph itself, with equation-surface plots for any plottable equation).
- With an LLM configured, the LLM may re-rank the top-3 only; it cannot select an archetype the manifests scored 0.
- Selector precision target: ≥ 80% top-1 agreement with human labels on the eval corpus (§10.3), tracked in CI.

#### 6.2.3 Archetypes
| Archetype | Priority | Milestone |
|---|---|---|
| Classical mechanics (rigid bodies, projectiles, springs, pendulums) | P0 | M1 |
| Waves & optics (superposition, interference, refraction) | P0 | M1 |
| Data landscapes & equation-to-surface (3D scatter, surface, f(x,y)) | P0 | M1 |
| Concept Map 3D (universal fallback) | P0 | M1 |
| Electromagnetism (fields, charges, field lines) | P0 | M3 |
| Thermodynamics / particles (ideal gas, diffusion) | P0 | M3 |
| Molecules / chemistry (ball-and-stick from SMILES/PDB) | P0 | M3 |
| Graphs & networks (paper-defined graphs, algorithms stepping) | P0 | M3 |
| Neural net / ML visualizers (layers, loss surfaces, gradient descent) | P0 | M3 |
| Fluids (simplified SPH) | P1 | Later |
| Cell / biology structures | P1 | Later |
| Geospatial / astronomy | P1 | Later |
| Electric circuits (§6.8) | P1 | Later |
| Quantum states (§6.8) | P1 | Later |
| Reaction kinetics (§6.8) | P1 | Later |
| Aeronautics: wings and airfoils (§6.8) | P1 | Later |
| Plasma: charged particles in fields (§6.8) | P2 | Later |
| Soft bodies, fracture & explosions (§6.8) | P2 | Later |

v1.0 = 9 archetypes. Adding an archetype requires only a manifest + template + tests (no core changes) — this is the plugin boundary (§8.3).

#### 6.2.4 Equation-to-Simulation (P0, M3)
- Supported in v1: explicit algebraic expressions (plotted as curves/surfaces) and systems of first/second-order ODEs in time (integrated with fixed-step RK4; adaptive RK45 for stiff warnings). PDEs: only the built-in forms used by archetypes (wave, heat/diffusion 1D/2D). General PDEs are out of scope.
- Variables bind to entities/params through the Spec's `bindings` (§8.6). Unbound variables become sliders with ranges inferred from stated values (±1 order of magnitude) or flagged for the user.
- Initial conditions: from the source if stated, else template defaults, always labeled "assumed".
- Units: dimensional analysis on every equation; mismatches block the equation and show the error.

#### 6.2.5 Determinism
- Fixed timestep (default 1/120 s), seeded RNG stored in the Spec. Same Spec + seed + inputs ⇒ identical results on the same machine/build; across platforms, results agree within 1e-6 relative tolerance on analytic tests.
- Required by A/B overlay, agent `get_state` tests, and battery mode (lower frame rate must not change physics).

#### 6.2.6 LLM Backend (optional)
- Local: `candle` (pure Rust, default local backend). `llama.cpp` via bindings is an optional build feature.
- Remote: OpenAI-compatible and Anthropic-compatible HTTP APIs via `reqwest`. API keys stored in the OS keychain (`keyring`), never in config files.
- Contract: LLM outputs **only** Spec JSON constrained by the published JSON Schema (structured output); free text is rejected.
- Remote use requires explicit opt-in per install and shows what will be sent; per-session token budget (default 50k) with a hard stop.
- Minimum local model: 4k context, quantized ≤ 4 GB. Default model chosen in M2 (§14).

#### 6.2.7 Trust labels
- Every element carries one of: **Sourced** (direct from document), **Template** (archetype default), **Assumed** (inferred value), **AI-generated** (LLM-produced, verify).
- **Physics grade** on every simulation result, in the UI and in agent responses: **Verified engineering** (solver meets the §6.8 engineering standard) or **Simplified preview** (everything else). The grade is computed by the Validator from the solver and its CI test status; a Spec or an LLM cannot set it.
- Results graded Simplified preview carry a "Simplified model" disclosure; Verified engineering results show the solver's validity limits instead. Equations used are viewable from any entity.

### 6.3 Interaction

#### 6.3.1 Input
| Capability | Priority | Milestone |
|---|---|---|
| Orbit / pan / zoom, pick, drag, throw, scrub timeline, scroll-to-change-parameter | P0 | M1 |
| Keyboard shortcuts + full keyboard manipulation (§6.6) | P0 | M1 |
| Trackpad gestures (pinch, two-finger pan) | P0 | M1 |
| Spring-pull, slice/cut plane, brush-select | P1 | M3 |
| Touch screens | P1 | M4 |
| Gamepad | P2 | Later |

#### 6.3.2 Simulation feel
- Rigid bodies and particles (P0, M1); soft bodies via PBD (P1, Later); rope/cloth (P2).
- Materials: PBR with one directional light + shadow map at "High"; degrades per §7.4.

#### 6.3.3 Learning modes
| Feature | Priority | Milestone |
|---|---|---|
| Parameter panel: sliders with units, reset, current value readout | P0 | M1 |
| Physics settings panel: per-object on/off switches (simulate, gravity, drag, damping, rotation, gyroscopic, external forces, collisions, electromagnetism) and world master switches; changes apply on the next step and are saved in the Spec (§8.6) | P0 | M1 |
| Guided mode (narrative steps from Spec) and Free Explore | P0 | M1 |
| "Why?" on any element → source passages (§5 US6) | P0 | M1 |
| Screenshot (PNG) | P0 | M1 |
| Predict-then-reveal | P0 | M3 |
| Compare two runs (A/B ghost overlay) | P0 | M3 |
| Quizzes (multiple choice, numeric with tolerance, predict-outcome) | P0 | M3 |
| Annotations & bookmarks | P1 | M3 |
| GIF export (pure Rust `gif`) | P1 | M3 |
| Narrated walkthrough MP4 export: guided steps + captions + text-to-speech (goal 7; optional `openh264` feature, Cisco-distributed binary for patent coverage) | P0 | M4 |

#### 6.3.4 Session Editor (P0, M3)
- Edit params (range, default, units), step text, quiz items, trust label, provenance links; raw Spec JSON view with live validation.
- Every edit re-runs the Validator; invalid edits cannot be saved.

### 6.4 Agent Interface (P0, M2)

#### 6.4.1 Transports
- **MCP** via `rmcp`: stdio and Streamable HTTP (`StreamableHttpService` on `axum`). Legacy HTTP+SSE is not supported.
- **CLI** `lumen` (same operations, JSON output) and Rust crate **`lumen3d-sdk`**.
- **[Decision]** No separate gRPC or REST/OpenAPI surface in v1. Published artifacts: JSON Schema for every tool input/output and for the Session Spec (generated with `schemars`).

#### 6.4.2 Tools
| Tool | Input | Output | Notable errors |
|---|---|---|---|
| `ingest_source` | `{path} \| {url} \| {text, media_type}` | `{source_id, warnings[]}` | `PERMISSION_DENIED`, `UNSUPPORTED_FORMAT`, `NO_TEXT_LAYER`, `LIMIT_EXCEEDED`, `NETWORK_DISABLED` |
| `build_concept_graph` | `{source_id}` | `{graph_id, node_count, summary}` | `NOT_FOUND` |
| `suggest_archetypes` | `{graph_id}` | `[{archetype, score, reasons[]}]` | — |
| `create_session` | `{graph_id, archetype?, goals?, level: intro\|intermediate\|advanced, style?}` | `{session_id, spec_version, preview_png}` | `VALIDATION_FAILED` (with errors) |
| `update_session` | `{session_id, patch}` — **JSON Patch (RFC 6902)** against the Spec | `{spec_version, validation}` | `VALIDATION_FAILED`, `CONFLICT` (stale `spec_version`) |
| `set_parameter` | `{session_id, name, value}` | `{value_applied, clamped: bool}` | `UNKNOWN_PARAM`, `OUT_OF_RANGE` |
| `control` | `{session_id, action: run\|pause\|step\|reset, steps?}` | `{sim_time, state_hash}` | — |
| `get_state` | `{session_id, entities?}` | `{sim_time, entities[], params[], state_hash, physics: {solver, grade, limits[], error_estimate?}}` (§6.8) | — |
| `capture_view` | `{session_id, width≤1920, height≤1080, camera?}` | PNG (MCP image content) + `{camera, visible_entities[]}` | `NO_RENDERER` |
| `explain_element` | `{session_id, element_id}` | `{passages[{text, provenance}], explanation?}` — passages marked untrusted (§9.3) | — |
| `add_quiz` | `{session_id, quiz}` | `{quiz_id}` | `VALIDATION_FAILED` |
| `export_session` | `{session_id, format: lumen\|spec_json\|png\|gif\|mp4}` | `{path}` | `PERMISSION_DENIED`, `FORMAT_UNAVAILABLE` |

- **Notifications:** server emits MCP notifications for `session/param_changed` and `session/user_event` so agents can react to the user.
- **Sessions:** many sessions per process; each has its own ID; at most one is shown in the GUI window at a time. Headless sessions never open a window.
- **Versioning:** tool schemas follow semver; breaking changes bump the major version and keep the previous major for one release.

#### 6.4.3 Headless
- Offscreen rendering via wgpu. On machines with no usable GPU, falls back to a software adapter (lavapipe on Linux, WARP on Windows); `capture_view` returns `NO_RENDERER` only if no adapter exists.

#### 6.4.4 Permissions
- Default deny. Grants: file read (per path/folder), file write (per folder), network (per host or all), LLM remote use.
- Interactive mode: a native prompt per new grant, with "allow once / always for this agent / deny"; grants listed and revocable in Settings.
- Headless mode: no prompts — grants must be supplied up front (`lumen serve --allow-read ./papers --allow-write ./out`) or in a config file; anything else is denied.

### 6.5 Session Library & Sharing
| Feature | Priority | Milestone |
|---|---|---|
| Local library, tags, full-text search (`tantivy`) | P1 | M3 |
| Progress tracking (steps completed, quiz scores) | P1 | M3 |
| Spaced-repetition prompts (SM-2 algorithm over quiz items) | P1 | M4 |
| Portable `.lumen` bundle (Spec + assets + data + provenance + signature) | P0 | M4 |
| WASM web player (Rust → WASM + wgpu/WebGPU) | P2 | Later |

**Bundles:** zip container with a manifest of SHA-256 hashes, signed with Ed25519 (`ed25519-dalek`). Each install generates a publisher key (stored in OS keychain). Trust model: trust-on-first-use per publisher key, with key fingerprint shown. Unsigned or unknown-key bundles open in **restricted mode** (no network, no file writes, no scripting). Bundles are validated and size-limited before extraction.

### 6.6 Accessibility & Comfort (P0, M3 unless noted)
- Colorblind-safe palettes (default), adjustable font size/contrast, reduced-motion mode, captions for all narrative text (M1).
- UI screen-reader labels via AccessKit (egui integration).
- **3D scene accessibility:** an auto-generated, live-updating **Scene Description panel** (entities, positions relative to each other, current parameter values, what just changed) exposed to screen readers.
- **Keyboard manipulation:** Tab cycles entities; arrow keys / PageUp-Down move the selected entity; `T` + arrows set a throw vector, Enter throws; `[` `]` change the focused parameter. Every mouse interaction has a keyboard equivalent (M1).
- Motion comfort: eased camera (no instant jumps > 30°), FOV clamp 40–90°, no forced camera shake, optional auto-rotate off by default.
- Narration audio / TTS: P2 (captions cover v1).

### 6.7 Settings, Updates, Localization
- Settings: quality preset, battery behavior, LLM backend, permissions, telemetry consent, palette/accessibility.
- Updates: installers via `cargo-dist`; in-app update check is opt-in and only checks a signed release manifest.
- Localization: all UI strings in Fluent (`fluent` crate) from M1; English only in v1; one additional locale as the M4 proof.

### 6.8 Physics Engine: `lumen-sim`
One physics API for every domain (create, step, read state, render), deterministic per §6.2.5 (fixed step, default 1/120 s). Physics state is f64; rendering converts to f32 (§8.2). Implementation status: `crates/lumen-sim/README.md`.

**Solver selection [Decision].** Each Spec names its solver in `physics.solver` (§8.6). The Spec Builder chooses it and it is fixed when the Spec loads:
- `rapier`: every scene with contacts (a floor, walls, stacking, throwing at objects). Default for interactive mechanics.
- `native`: contact-free rigid-body scenes (projectiles, springs, orbits, drag, spin) and all non-rigid domains below.
- `backend:<name>`: external engineering runs.

An edit that changes the required solver (e.g. adding a wall to a `native` scene) re-validates the Spec, switches solver and tells the user that results are not comparable with earlier runs; the A/B overlay is disabled across solvers.

**Physics settings.** Every object has on/off switches: simulate (off freezes it), gravity, drag, damping, rotation, gyroscopic torque, external forces (mouse pushes, blasts), collisions and electromagnetism (Lorentz force on its charge from the world's uniform E and B fields). The world has master switches for gravity, drag, damping, collisions and electromagnetism. An effect acts on an object only when both its own switch and the master switch are on. Collision switches only matter with the `rapier` solver. Agents change switches with `update_session` (JSON Patch on the Spec); no extra tool is needed.

| Domain | Solver | Runs | Validation reference | Max grade | Priority |
|---|---|---|---|---|---|
| Rigid bodies, contact-free | Semi-implicit Euler (ReactPhysics3D-derived) | Native | Closed-form: projectile range, drag terminal velocity, spring period, torque spin-up | Verified engineering | P0, M1 |
| Rigid bodies with contacts | `rapier3d-f64` | Native (library) | None named yet (candidates: Project Chrono comparison, published restitution experiments) | Simplified preview | P0, M1 |
| Waves & optics | Finite-difference wave equation (leapfrog); geometric ray optics (Snell's law, thin lens) | Native | Closed-form: standing-wave modes, interference maxima, refraction angles, thin-lens equation | Verified engineering | P0, M1 |
| Electromagnetism | Coulomb / Biot–Savart superposition; field lines traced by RK4 | Native | Closed-form: point charge, dipole, infinite straight wire | Verified engineering | P0, M3 |
| Thermodynamics / particles | Ideal-gas particles (wall impulses → pressure); diffusion / heat equation by finite differences | Native | Ideal gas law PV = NkT; Gaussian solution of the diffusion equation | Verified engineering | P0, M3 |
| Electronics | SPICE-style modified nodal analysis, Newton iteration, trapezoidal transient | Native | ngspice on the same netlists; closed-form RC/RLC | Verified engineering | P1, Later |
| Quantum | Exact state vector, ≤ 20 qubits (16 MB, within the §7.2 session RAM target); 1D Schrödinger equation by Crank–Nicolson | Native | Exact: Bell/GHZ states, infinite-well eigenstates, free Gaussian packet spreading | Verified engineering | P1, Later |
| Reaction kinetics | Adaptive stiff solver (Rosenbrock), mass-action rates, Arrhenius | Native | Robertson stiff benchmark; Cantera / GRI-Mech 3.0 | Verified engineering | P1, Later |
| Aeronautics | Vortex lattice method: lift, induced drag (incompressible, small angles, no stall or viscous drag) | Native | Lifting-line theory (elliptic wing e = 1, Helmbold lift slope); NACA reports | Verified engineering | P1, Later |
| Fluids | Preview: SPH. Engineering: finite-volume Navier–Stokes (OpenFOAM or SU2) | Preview native; engineering external | Ghia et al. 1982 (backend) | Preview: Simplified preview. Backend: Verified engineering | P1, Later |
| Gases & molecules beyond ideal gas | Molecular dynamics with validated force fields (LAMMPS) | External | Published equation-of-state data | Verified engineering (backend) | P1, Later |
| Soft bodies | Position-based dynamics | Native | None (PBD is not physically calibrated) | Simplified preview | P1, Later |
| Plasma | Preview: charged particles in E/B fields (Boris pusher). Engineering: particle-in-cell code (§14) | Preview native; engineering external | Closed-form single-particle motion: cyclotron radius and frequency, E×B drift | Single particles: Verified engineering. Collective plasma: backend only | P2, Later |
| Fracture & explosions | Preview: blast impulses (1/r² falloff), momentum-conserving fragmentation. Engineering: FEA with fracture (Project Chrono) | Preview native; engineering external | Momentum conservation only (preview); material test data (backend) | Preview: Simplified preview | P2, Later |

**Engineering standard.** A solver gets the **Verified engineering** grade (§6.2.7) only when all of these hold, in CI:
1. **Verification:** tests against exact solutions, plus convergence-order tests (error shrinks at the method's predicted rate as the step or mesh shrinks).
2. **Validation:** results match the domain's validation reference in the table within stated tolerances. A domain with no named reference is capped at Simplified preview.
3. **Precision and error control:** f64; adaptive steps where the method needs them; error estimates returned with results.
4. **Documented limits:** where the model stops being valid, shown in the UI and returned by `get_state` (§6.4.2).

**External backends:** optional, user-installed, never bundled by default; run as separate processes through adapters (§8.1); offline once installed. Inputs are generated only under the §9.3 rule. Runs are batch jobs (minutes to hours), not real-time: the session shows the native preview while a run is in progress, then replays the imported results. Solver name, version and inputs are stored with the results. Backend working folders follow the permission model (§6.4.4).

**Build order:** v1: contact-free rigid bodies → `rapier3d-f64` contact scenes → waves & optics → electromagnetism → thermodynamics. Post-v1: electronics → quantum → reaction kinetics → aeronautics → previews (soft bodies, plasma, fracture) → external backend adapters.

## 7. Non-Functional Requirements

### 7.1 Reference hardware
| Tier | Example | Used for |
|---|---|---|
| Low-spec | Intel i5-8250U, UHD 620, 8 GB RAM, Windows 10 | Floor: must stay usable at 30 fps "Low" |
| Reference | Intel i5-1135G7 Iris Xe, 16 GB / Apple M1 8 GB | All targets below |
| High | Discrete GPU (RTX 3060 class) | 120 fps "High" |

### 7.2 Targets (on Reference tier unless stated)
| Metric | Target | Measured how |
|---|---|---|
| Binary size | < 60 MB installed, default features (excl. LLM models and external solver backends) **[Decision: raised from 40 MB; revisit after M0]** | CI artifact size check, fails build on regression > 5% |
| Idle CPU | < 1% averaged over 60 s | Idle = window open & focused, simulation paused, no input; OS process sampler in perf CI |
| Idle RAM | < 150 MB | Same idle state, RSS |
| Session RAM | < 500 MB typical (eval corpus median), **excluding LLM weights** | RSS during scripted session |
| LLM mode RAM | ≤ model size + 1 GB | RSS with default local model loaded |
| Cold start | < 1.5 s to interactive empty window | Launch to first frame, warm disk cache |
| Frame rate | 60 fps at 1080p "Medium"; adaptive 30/60/120 | Scripted camera path, 1st-percentile frame time |
| Battery mode | Auto-cap 30 fps, reduced shadows/particles; physics unchanged | Unplug test on laptop |
| Input latency | ≤ 2 frames mouse-to-photon at the active refresh rate (≤ 33 ms at 60 Hz); ≤ 16 ms processing time from input event to frame submit | Processing: in-app instrumentation. End-to-end: high-speed camera test per release on Reference tier |
| Time-to-first-session | ≤ 60 s, 20-page paper, template-only; ≤ 60 s with local LLM; ≤ 20 s with remote API | Eval corpus median |
| Crash-free sessions | > 99.5% | Opt-in crash reports (§9.4) + internal test fleet |

### 7.3 Offline matrix
| Capability | Offline | Needs network |
|---|---|---|
| Ingest local files, Concept Graph, archetype selection, template generation, simulation, rendering, "Why?" (retrieval), editor, export, MCP over stdio/localhost | ✅ | — |
| Local LLM generation/explanations | ✅ (if model downloaded) | Model download once |
| `ingest_source(url)`, remote LLM, update check, crash-report upload | — | ✅ (each requires opt-in) |

### 7.4 Efficiency techniques
Render-on-demand (redraw only on state change or running sim), adaptive quality scaler (dynamic resolution, LOD, instancing, shadow-map size, particle count), fixed-timestep physics with sleeping bodies, battery/thermal awareness (Windows `GetSystemPowerStatus`, macOS IOKit power sources, Linux UPower), GPU compute offload where available, SIMD/Rayon, lazy asset loading, ingestion on low-priority background threads.

### 7.5 Platforms
- Windows 10 22H2+ (DX12/Vulkan), macOS 13+ on Apple Silicon and Intel (Metal), Ubuntu 22.04+ / Fedora 39+ on Wayland and X11 (Vulkan; GL ES 3 fallback via wgpu GL backend for older GPUs).

## 8. Technical Architecture

### 8.1 Dependency policy **[Decision]**
- **Rust-first:** all first-party code is Rust. Default build uses pure-Rust dependencies only.
- Native (C/C++) dependencies are allowed only behind **optional cargo features**, statically linked or explicitly bundled, licence-checked by `cargo-deny`, and listed in `docs/native-deps.md`. Current optional natives: `pdfium` (PDF fallback parser), `llama.cpp` (local LLM), `openh264` (MP4). SQLite is not used.
- No dependency with a non-OSI licence (e.g. **`symbolica` is excluded** unless a licence is cleared).
- **External solver backends** (§6.8) are separate programs, not dependencies: never linked, never bundled by default, launched as child processes through an adapter, and licence-reviewed before any bundling (several are GPL).

### 8.2 Stack
- **Rendering:** `wgpu` (Vulkan/Metal/DX12/GL).
- **Engine [Decision, M0 spike 26 Dec 2026]:** Option B, a custom renderer on `wgpu` inside `eframe` (egui + AccessKit built in). Measured against Option A (Bevy 0.20, trimmed) in `docs/m0-engine-spike.md`: B is 17.0 MB vs 84.1 MB, idles at 0.05 % vs 0.8–1.3 % CPU and 116–125 MB vs 215–225 MB RAM, and ties on frame time (1000 objects: 6.5 vs 6.8 ms). Accepted cost: shadow maps, picking, glTF loading and PBR are written in-house. Re-check criterion 3 on the Low-spec tier when hardware is available.
- **GUI:** `egui` panels over the 3D viewport (AccessKit built in). No Electron, no WebView.
- **Physics:** `lumen-sim` (§6.8), all physics state in f64: own native solvers; `rapier3d-f64` for contact scenes with the `enhanced-determinism` feature (cannot be combined with `simd8`; initial values that need `sin`/`cos`/`sqrt` are computed with nalgebra's `ComplexField` functions, per rapier's determinism guide); `glam` f64 types (`DVec3`, `DQuat`) or `nalgebra` for physics math elsewhere; rendering stays f32 (`Vec3`); external backend adapters; own RK4/RK45 integrators.
- **Parsing:** `pdf-extract`/`lopdf` (default), `pdfium-render` (optional fallback), `pulldown-cmark`, `scraper`, `csv`, `polars` (Parquet, M4), own LaTeX subset parser, own expression parser + small CAS for algebraic simplification and differentiation.
- **Units:** own dimension type (7 SI base dimensions) on parsed quantities.
- **AI:** `candle` (local, default), `llama-cpp-rs` (optional), `reqwest` (remote), embeddings via a pure-Rust `candle` model for retrieval.
- **Agent protocol:** `rmcp`, `tokio`, `axum`, `serde`, `schemars`.
- **Storage:** `redb` (embedded KV, pure Rust), `tantivy` (search).
- **Security:** `ed25519-dalek`, `sha2`, `keyring`. **i18n:** `fluent`. **Packaging:** `cargo-dist`.

### 8.3 Module Layout (Cargo workspace)
```
lumen3d/
 ├─ crates/
 │   ├─ lumen-core        # Concept Graph, Session Spec types, units, validator
 │   ├─ lumen-ingest      # document & data parsers
 │   ├─ lumen-gen         # archetype selector, spec builder, LLM adapters
 │   ├─ lumen-sim         # physics/equation/particle simulation (deterministic)
 │   ├─ lumen-render      # wgpu renderer, adaptive quality, headless capture
 │   ├─ lumen-ui          # egui panels, interaction, scene description, editor
 │   ├─ lumen-agent       # MCP server, permissions, CLI plumbing
 │   ├─ lumen-sdk         # public Rust SDK (published as lumen3d-sdk)
 │   ├─ lumen-store       # library, bundles, progress, signing
 │   └─ lumen-app         # binary (GUI + `lumen` CLI subcommands)
 ├─ templates/<archetype>/ # manifest.ron, template spec, assets, tests
 ├─ schemas/              # JSON Schema: Session Spec, Concept Graph, tool I/O
 ├─ corpus/               # evaluation documents + human labels (§10.3)
 └─ docs/
```
Archetype plugin boundary: an archetype = `templates/<name>/` (manifest + template spec + CC0 assets + tests) plus, only if it needs new physics, a `lumen-sim` module behind a trait. v1 archetypes are compiled in; dynamic plugins are P2.

### 8.4 Data Flow
Source → Ingest → Concept Graph → Archetype Selector → Spec Builder (template ± LLM) → Validator → Sim + Render → Interactive Session ⇄ User / Agent events (MCP notifications).

### 8.5 Concept Graph (schema v1)
```
ConceptGraph { version: 1, source_id, nodes: [Node], edges: [Edge] }

Node {
  id, kind: Concept | Entity | Equation | Variable | Dataset | Figure | Citation,
  label, text?,                          // short name + extracted passage
  equation?: { latex, ast, variables: [VarRef] },
  variable?: { symbol, unit?: Dimension, value?, range? },
  dataset?:  { columns: [{name, dtype, unit?}], rows },
  provenance: [Provenance],              // ≥ 1, required
  confidence: 0.0–1.0
}
Edge { from, to, kind: Defines | DependsOn | Uses | PartOf | Illustrates | Cites | Contradicts, provenance? }

Provenance { doc, locator: Page{n, bbox} | Line{file, line} | Heading{path, line} | Cell{idx, line}
             | Row{row, col} | Dom{path} | Pointer{json_pointer}, quote }
```

### 8.6 Session Spec (schema v1)
**[Decision]** JSON is canonical and validated by `schemas/session-spec.v1.json`. RON is accepted as an authoring format and converted to JSON on load.

| Section | Contents |
|---|---|
| `version`, `seed`, `title`, `archetype`, `level` | metadata; `version` drives migrations |
| `source` | `[Provenance]` |
| `entities` | `Body{id, shape: Sphere(radius)\|Box(sx, sy, sz)\|Capsule{radius, length}\|Mesh(asset), mass, material?, position?, velocity?, fixed?, restitution?, friction?, charge?, settings?}` where `settings` holds the per-object switches of §6.8 (all default on) and `fixed` bodies never move, `Particles{id, count, emitter: Point(x, y, z)\|Box{min, max}}` (seeded; world gravity; bounce off the floor at y = 0), `Field{id, kind: Vector\|Scalar, expr}`, `Surface{id, expr \| dataset}`, `Graph{id, nodes: [{id, label, kind?}], edges: [{from, to, label?}]}` (graph node ids may carry trust labels), `Molecule{id, smiles \| pdb}`, `Label{id, text, anchor}`, `Wave{id, setup: String{length, mode, speed} \| TwoSource{wavelength, separation, screen} \| Refraction{n1, n2, angle_deg}}` (params bind to `<id>.<field>`) |
| `physics` | `{solver: native \| rapier \| backend:<name>, settings?: {gravity, drag, damping, collisions, electromagnetism}, fields?: {electric, magnetic}}`; `solver` is fixed at load (§6.8), `settings` are the world master switches (default on). The physics grade is not a Spec field: the Validator computes it (§6.2.7) |
| `rules` | (No `Gravity` rule means no gravity; `Collision` means contacts and the `rapier` solver.) `Gravity(g)`, `Drag(coeff)`, `Spring{a, b, k, rest}`, `Rod{a, b, length}` (rigid link, e.g. a pendulum; bind `<b>.rod_length` / `<b>.rod_angle`), `Coulomb{k}`, `Collision{restitution, friction}`, `Ode{state, rhs: expr}`, `Wave{speed, damping}`, `Diffusion{coeff}` — whitelisted, no code |
| `params` | `Slider{name, unit, range, default, step}`, `Toggle{name, default}`, `Choice{name, options}` |
| `bindings` | `{param or variable → entity.property}` |
| `interactions` | `DragToThrow(id)`, `Drag(id)`, `Orbit`, `Scrub`, `SlicePlane`, `BrushSelect` |
| `steps` | `Step{text, highlight?, set_params?, camera?, wait_for?: Event}` |
| `quizzes` | `MultipleChoice`, `Numeric{answer, tolerance}`, `PredictOutcome{setup, observable}` |
| `labels` | per element: `trust: Sourced\|Template\|Assumed\|AiGenerated`, `provenance` |
| `limits` | entities ≤ 10k, particles ≤ 200k, steps ≤ 100 (validator-enforced) |

Example (RON authoring form):
```ron
Session(
  version: 1, seed: 42, archetype: "mechanics", level: Intro,
  title: "Projectile Motion with Drag",
  source: [Provenance(doc: "paper.pdf", locator: Page(n: 4), quote: "…")],
  entities: [Body(id: "ball", shape: Sphere(0.1), mass: 0.5)],
  rules: [Gravity(9.81), Drag(coeff: 0.47)],
  params: [Slider(name: "angle", unit: "deg", range: (0, 90), default: 45, step: 1)],
  bindings: {"angle": "ball.launch_angle"},
  interactions: [DragToThrow("ball")],
  steps: [Step(text: "Change the angle…", highlight: Some("ball"))],
  labels: {"ball": (trust: Template), "Drag": (trust: Sourced)},
)
```

### 8.7 Assets
- Procedural primitives by default. A built-in CC0 asset pack (glTF, ≤ 10 MB) covers lab props (ramps, pulleys, lenses, magnets). Molecules are generated procedurally from SMILES/PDB. No asset without a recorded licence.

## 9. Security & Privacy

### 9.1 Local-first
Documents never leave the device unless the user enables a remote LLM or URL ingestion; the first remote call shows exactly what will be sent.

### 9.2 Agent sandbox
Permission model per §6.4.4. Local HTTP server binds to `127.0.0.1` only, requires a per-launch bearer token (written to a user-only file), and rejects requests with a non-local `Origin`/`Host` header (DNS-rebinding defense).

### 9.3 Untrusted content
- All document text is data, never instructions — to the LLM (wrapped in delimited, labeled data blocks) and to calling agents (`explain_element` returns passages in a field marked `untrusted: true`).
- Specs are declarative and whitelisted; the Validator rejects unknown fields and enforces `limits`. Scripting (Rhai/WASM) is P2 and sandboxed.
- **External solver inputs (§6.8):** some backend input formats can run code (e.g. OpenFOAM `#codeStream`, `#calc` and coded boundary conditions compile C++; LAMMPS has `shell` and `python` commands). Adapters therefore generate input files only by filling whitelisted templates with validated numbers and enum values, never with document or LLM text. Every generated file is scanned before launch and rejected if it contains a code-execution directive; each adapter keeps its directive list, checked against the backend's own documentation. Backends run only in folders granted under §6.4.4.
- All parsers are fuzzed (`cargo-fuzz`) in CI on PDF, LaTeX, HTML, CSV, `.ipynb`, Spec and bundle inputs; resource limits per §6.1 guard against bombs.
- Signed bundles per §6.5.

### 9.4 Telemetry & consent **[Decision]**
- Off by default. First-run prompt offers two independent opt-ins: (a) crash reports (stack trace, OS/GPU, no document content), (b) anonymous usage metrics (session count, archetype, ratings, perf numbers).
- The "Did this help you understand?" rating is always stored locally; it is only sent with opt-in (b).
- Supply chain: `cargo-audit` + `cargo-deny` (advisories, licences, bans) in CI; reproducible release builds; signed releases from M4.

## 10. Accuracy & Trust
1. **Provenance:** every element links to its source passage or carries a non-Sourced trust label (§6.2.7).
2. **Analytic tests:** each archetype ships tests comparing simulation output with closed-form solutions (e.g. projectile range, pendulum small-angle period, wave interference positions) within stated tolerances (default 1% relative); CI-blocking.
3. **Eval corpus:** `corpus/` holds ≥ 50 documents by M1 (≥ 150 by M3) across target domains, human-labeled with expected archetype and key equations/variables. CI reports selector precision (§6.2.2), equation extraction F1 (target ≥ 0.8 on text-layer PDFs), provenance accuracy (sampled, target ≥ 95% correct passage). *Status (M1, 2026-12-27):* `.github/workflows/ci.yml` runs tests, clippy and `corpus_eval` (not yet run: no remote). Provenance accuracy on sampled citations, checked independently (source line or row; PDF box read with poppler): Markdown 99%, PDF 95%, CSV 100%. Equation extraction is reported as recall of labelled key equations (Markdown 93%, PDF 43%); F1 needs exhaustive equation labels.
4. **Renderer tests:** golden-image tests with perceptual diff on software adapter in CI; GPU matrix (Intel, AMD, NVIDIA, Apple) per release.
5. **Physics grade tests:** every solver claiming Verified engineering carries the verification and validation tests of §6.8 in CI; a failing test drops the grade to Simplified preview until fixed.

## 11. Success Metrics
| Metric | Target | Method |
|---|---|---|
| Time-to-first-session | per §7.2 | Eval corpus, perf CI |
| Helpfulness | ≥ 70% "helped me understand" | In-app rating; opt-in metrics + pilot surveys |
| Comprehension uplift | ≥ 25% vs reading-only | Pilot (M3–M4): ≥ 60 students, randomized two-arm, same module, pre/post quiz; partner course TBD |
| Power draw | ≥ 40% lower than baseline | Baseline: a comparable browser-based 3D physics simulation (named in M0) running the same scene; 10-min scripted interaction; measured with OS power counters (macOS `powermetrics`, Windows Energy Estimation, Linux RAPL) on Reference tier |
| Agent adoption | ≥ 5 third-party agent integrations within 6 months of M2 | Public integrations/listings |
| Stability | > 99.5% crash-free sessions | Opt-in crash reports + internal fleet |

## 12. Roadmap
**Assumed team [Decision]:** 3 engineers (rendering/engine, ingest/AI, agent/platform) + 0.5 designer + 0.25 PM. Durations scale with team size.

| Phase | Scope | Duration | Exit criteria |
|---|---|---|---|
| **M0 Spike** | Bevy vs custom (§8.2 criteria), wgpu+egui+AccessKit prototype, perf baseline on Low-spec & Reference, name power baseline tool, binary-size budget confirmed | 3 wks | Engine decision recorded; §7.2 targets confirmed or revised |
| **M1 MVP** | Spec v1 + Validator, Concept Graph v1, Markdown/PDF/CSV ingest, archetype selector, 4 archetypes (mechanics, waves, data/equation surface, Concept Map), P0 M1 interactions incl. keyboard, guided mode, parameter panel, "Why?" retrieval, screenshots, determinism, eval corpus ≥ 50 | 3 mo | §15.1 |
| **M2 Agent** | MCP (stdio + Streamable HTTP), permissions, CLI, `lumen3d-sdk`, headless + software fallback, LLM adapters (local + remote), JSON Schemas published | 6 wks | §15.2 |
| **M3 Beta** | +5 archetypes, equation-to-sim, LaTeX/HTML/JSON/Jupyter ingest, correction UI, session editor, quizzes, predict-then-reveal, A/B overlay, library/search/progress, accessibility set (§6.6), battery mode, P1 M3 interactions (spring-pull, slice plane, brush-select), annotations & bookmarks, GIF export, pilot starts | 3 mo | §15.3 |
| **M4 v1.0** | `.lumen` signed bundles, spaced repetition, Parquet/PPTX/DOCX, MP4 export, touch, second locale, signed releases, docs, published benchmarks, pilot results | 2 mo | §15.4 |
| **Later** | Fluids, biology, geospatial/astronomy archetypes; engineering physics track (§6.8: native solvers, external backends); OCR; WASM player; soft body/cloth; scripting; VR/AR; collaboration; plugin marketplace | — | — |

## 13. Risks & Mitigations
| Risk | Mitigation |
|---|---|
| PDF/equation extraction unreliable | LaTeX source preferred; pdfium fallback; correction UI; extraction F1 tracked on eval corpus |
| Most documents don't match an archetype | Concept Map fallback always works; selector precision tracked; archetype plugin boundary for fast additions |
| LLM-generated sims physically wrong | Template-first; LLM limited to schema-constrained JSON; validator + unit checks; analytic tests; trust labels |
| Binary size / footprint overrun | Size budget in CI; native deps optional; M0 engine criteria put size first |
| Rust GUI ecosystem immaturity | egui + AccessKit; UI behind `lumen-ui` boundary |
| Local models heavy on hardware | Optional; ≤ 4 GB quantized; remote fallback; low-priority threads; RAM targets exclude weights |
| Cross-GPU bugs | wgpu GPU matrix per release; software adapter fallback; golden-image tests |
| Malicious documents/bundles/agents | Fuzzing, resource limits, default-deny permissions, signed bundles, localhost token auth |
| Pilot partner not secured | Start outreach in M1; fallback: internal user study with ≥ 30 participants |
| Scope vs team size | Per-milestone exit criteria; P1/P2 items cut first, never P0 acceptance |
| Engineering claims outrun evidence | No Verified engineering grade without passing verification + validation tests (§6.8, §10.5) |
| Engineering physics needs a numerics specialist the assumed team (§12) lacks | Physics track staffed separately or sequenced after v1; one native domain at a time; external backends instead of rewrites |
| External backend installs and licences | Optional, user-installed, run as separate processes; licence review before any bundling |

## 14. Open Questions
| # | Question | Owner | Decide by |
|---|---|---|---|
| Q1 | ~~Bevy vs custom engine~~ **Resolved: custom wgpu in eframe** (§8.2, `docs/m0-engine-spike.md`) | Eng lead | Done (26 Dec 2026) |
| Q2 | Final binary-size budget (60 MB proposed) | Eng lead | End of M0 |
| Q3 | ~~First domain focus for eval corpus and pilot~~ **Resolved: physics** | PM | Done (27 Dec 2026) |
| Q4 | ~~Licensing model~~ **Resolved: fully open source, MIT OR Apache-2.0** (all current dependencies are MIT/Apache; legal check before release; `openh264` stays an optional feature) | PM + legal | Done (27 Dec 2026); legal check before M4 |
| Q5 | Default local LLM and size | AI engineer | Mid M2 |
| Q6 | ~~Pilot partner course~~ **Resolved: an introductory mechanics unit**; partner outreach under way (instructor not yet named) | PM | Done (27 Dec 2026); partner named before M3 |
| Q7 | ~~Narrated walkthrough video export as a v1 goal?~~ **Resolved: yes, goal 7, in M4** | PM | Done (27 Dec 2026) |
| Q8 | Name/trademark clearance for "Lumen3D" | PM | Before M4 |
| Q9 | Fluids backend: OpenFOAM or SU2? Plasma backend: which particle-in-cell code? | Physics lead | Before the physics track starts |
| Q10 | ~~When does the engineering physics track start?~~ **Resolved: after v1**; who staffs it is still open | PM + Eng lead | Done (27 Dec 2026); staffing before the track starts |

## 15. Acceptance Criteria (per milestone)

### 15.1 M1 MVP
- Drop a text-layer PDF, Markdown file or CSV → interactive session in the native app within §7.2 time-to-first-session, with no LLM configured.
- A document that matches no archetype yields a Concept Map session, never an error.
- Orbit/pan/zoom, drag, throw and live sliders work; processing latency ≤ 16 ms; every action has a keyboard equivalent.
- Every generated element shows provenance or a trust label; "Why?" shows source passages offline.
- Mechanics, waves and data archetypes pass analytic/golden tests; same seed ⇒ identical `state_hash`.
- Idle CPU < 1% and idle RAM < 150 MB on Reference tier; no Electron/WebView; binary within the M0 budget.

### 15.2 M2 Agent
- An MCP client (CI conformance test + one third-party client) can ingest, create, patch (JSON Patch), control, `get_state` and `capture_view` a session end-to-end, over stdio and Streamable HTTP, including headless on a GPU-less CI runner.
- Requests outside granted permissions return `PERMISSION_DENIED`; localhost HTTP rejects missing tokens and foreign origins.
- LLM-generated specs that fail validation fall back to templates without user-visible errors.

### 15.3 M3 Beta
- 9 archetypes pass analytic tests; selector precision ≥ 80% and equation F1 ≥ 0.8 on the ≥ 150-document corpus.
- Battery mode caps at 30 fps with unchanged simulation results.
- Screen-reader user can complete a guided session using the Scene Description panel and keyboard only (tested with NVDA and VoiceOver).
- Editor and correction UI changes persist and re-validate.

### 15.4 M4 v1.0
- A guided session exports as a narrated MP4: every step shown with its caption and spoken by text-to-speech, deterministic for the same Spec and seed (goal 7).
- `.lumen` bundle round-trips across Windows/macOS/Linux; tampered bundles are rejected; unsigned bundles open in restricted mode.
- Published benchmark shows power-draw target met (or the gap documented).
- Signed release installers for all three platforms; crash-free > 99.5% on internal fleet.
