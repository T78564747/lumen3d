# PRD-3: Lumen

Status: Draft v1.0 (supersedes PRD-2 v0.7) | Date: 2026-12-27
Items marked **[Proposed]** are targets I added to make the PRD testable. Confirm or change them before sign-off.

---

## 1. Summary

Lumen turns study material (Markdown, PDF, CSV and more) into interactive, physically computed sessions. A learner can orbit, drag, scrub time and change parameters. Every value links back to its source, and every grade is computed, not claimed. PRD-3 records what M0 and M1 built, then defines M2 (agent interface), M3 (beta) and M4 (v1.0). Ideas for after v1 are listed separately.

## 2. Goals

1. Convert a document into a correct, interactive session in under a minute, with every value traceable to its page, line or row.
2. Use computed physics only. Results come from the `lumen-sim` engine and are never asserted by a model.
3. Make every action reachable by keyboard, and meet the accessibility requirements in section 8.
4. Stay light: low idle CPU, small binary, fast cold start.
5. Be safe by default: validated Specs, sandboxed external solvers, permissioned agents.
6. Let agents drive Lumen through a stable, permissioned interface (MCP, CLI, SDK).
7. **(New)** Export a narrated walkthrough as MP4 (steps, captions, text-to-speech).

## 3. Non-goals

- General-purpose CAD or arbitrary 3D modelling.
- Cloud accounts or mandatory network access. Remote LLMs are optional and opt-in.
- **VR/AR in v1.0.** Out of scope until the decision in Open Question Q-VR. If accepted, it moves to the post-v1 roadmap (section 11).
- Engineering-grade CFD, MD or plasma solving inside v1.0 (post-v1 track).

## 4. Users

- Students and instructors (first pilot: intro mechanics course).
- Agent developers and CI pipelines (M2 onward).
- Later: classroom teams on smart boards (post-v1).

## 5. Baseline: built in M0 and M1 (done)

| Area | What exists |
|---|---|
| Ingest | Markdown; PDF with a text layer (maths rebuilt from page layout); CSV. Every value is linked to its page, line or row. |
| Archetype selector | 98% correct on the tuning set; 75% on unseen papers. Offers the top 3 when unsure; falls back to a Concept Map. |
| Session types | Mechanics; waves and optics; data landscape or equation surface; Concept Map. |
| Engine | `lumen-sim`: 9 of 14 domains verified. Grades are computed. |
| Interaction | Orbit, pan, zoom; drag and throw; trackpad gestures; scrubbable timeline; scroll over an object to change a parameter; keyboard equivalent for every action. |
| Lessons | Guided steps (including steps that wait for an action); "Why?" source panels; trust labels; screenshots; session saving. |
| Accessibility | Colour-blind-safe colours; text size; high contrast; reduced motion; Fluent UI strings. |
| Measured performance | Idle CPU 0.03%; RAM about 120 MB; binary 21 MB; cold start under 1 s; 1M-row CSVs handled. |

Known gap: unseen-paper selector accuracy (75%) is well below tuning accuracy (98%). This is the main quality risk and is addressed in M3.

## 6. M2: Agent interface

### Features
- **MCP server tools:** `ingest`, `create_session`, `patch_session` (JSON Patch), `control` (play, pause, step, set a parameter), `get_state` (returns `state_hash`), `capture_view` (PNG), `suggest_archetypes`, `validate_spec`.
- **Transports:** stdio, and Streamable HTTP on localhost with token and origin checks.
- **Permissions:** per-agent grants. Anything outside a grant returns `PERMISSION_DENIED`.
- **Headless mode:** CPU rendering on CI machines with no GPU.
- **CLI and Rust SDK** wrapping the same operations as the MCP tools.
- **LLM adapters:** local and remote models write Specs. A template fallback is used when validation fails. An LLM may re-rank the top 3 archetypes.
- **"Why?" with an LLM:** the generated answer must cite at least one source passage.

### Acceptance criteria
- Every tool has a JSON schema, and the schemas are covered by contract tests.
- `get_state` returns an identical `state_hash` for identical inputs and steps (deterministic replay test).
- HTTP transport rejects requests with a missing or wrong token or a wrong origin (negative tests).
- 100% of calls outside a grant return `PERMISSION_DENIED`, and nothing is changed.
- No LLM-produced Spec reaches a session without passing `validate_spec`. On failure the template fallback is used and logged.
- A "Why?" answer with no citation is rejected and not shown.
- Headless `capture_view` works on a GPU-less CI runner. **[Proposed]** Output is within a set pixel tolerance of the GPU render on a reference scene. *Set during M2:* the two renderers shade differently by design, so the tolerance is on silhouettes: each object's pixel area overlaps the GPU render's by IoU ≥ 0.9 and its centre is within 1.5 px (measured on an Apple M4 Pro: IoU 0.97 to 0.98, within 0.5 px; test `headless_software_render_matches_the_gpu_render`).
- CLI, SDK and MCP produce the same results for the same operations (parity test).
- Agent-ingested files follow the same trust rules as section 10 (untrusted input is treated as restricted).

## 7. M3: Beta

### Features
- **Five new archetypes:** electromagnetism; thermodynamics or gases; circuits; chemistry or kinetics; quantum.
- **Equation-to-simulation:** an ODE or PDE in a document runs directly.
- **More ingest:** LaTeX, HTML, JSON, Jupyter; OCR for scanned PDFs.
- **Session editor and correction UI:** fix labels and values; raw Spec view with live validation.
- **Learning tools:** quizzes; predict-then-reveal practicals; in-scene stopwatch, ruler and protractor.
- **Proportionality graphs:** "change X, watch Y" live plots, with links between parts of the same system.
- **Accessibility:** a Scene Description panel for screen readers, tested with VoiceOver (NVDA in M4).
- **Library, search and progress tracking; battery mode.**
- **Non-English documents:** multilingual keyword lists.

### Acceptance criteria
- Selector precision is at least 80%, and PDF equation F1 is at least 0.8. Both are measured on a test set of 150 or more documents that is disjoint from the tuning data. *Measured during M3:* on holdout-3 (185 documents, labelled before their first run, never tuned on), selector precision 93% and PDF numbered-equation F1 0.82 (recall 85%, precision 79%); see corpus/README.md for how F1 rose from 0.36 using development PDFs only.
- All 14 `lumen-sim` domains are verified, or the remaining ones are explicitly listed as deferred with reasons. *Set during M3:* 9 are verified; contacts, aeronautics, fluids, soft bodies and fracture are listed as deferred with reasons and the work that would verify each, in `crates/lumen-sim/README.md` (Deferred domains). *Approved by the project owner on 29 Dec 2026.*
- Each new archetype ships with at least one verified reference scenario and a computed-grade test.
- Equation-to-simulation runs only through a restricted expression evaluator (no arbitrary code). It has resource limits (time, memory, step count) and fuzz tests.
- The editor cannot save a Spec that fails validation.
- Scene Description is complete for all session types, and a manual VoiceOver test script passes (the NVDA run moved to M4 by the project owner's decision, 29 Dec 2026). *Checked during M3:* an automated run of the script's 12 rows through the AccessKit tree that both screen readers read passes (`the_screen_reader_script_reads_through_accesskit`); it found and fixed one bug (opening a document closed the description) and three script errors. The project owner ran it with VoiceOver on 29–30 Dec 2026 and reported all 12 rows passing; the run found four script errors and one app bug (equations read as raw LaTeX, now spoken in words), all fixed (see the script's Results).
- Performance budgets still hold: idle CPU at or below 0.1%, RAM at or below 200 MB for a standard session, binary at or below 40 MB (OCR models may be an optional download), cold start under 1.5 s. *Measured during M3:* idle CPU 0.05–0.067%, RAM 122–125 MB, binary 22.5 MB on macOS and 32.8 MB on Linux (with link-time optimisation; CI checks the limit), cold start 0.21–0.24 s (docs/m0-engine-spike.md); OCR uses the system's tesseract, so no models ship in the binary. *Approved by the project owner on 29 Dec 2026.*
- OCR results carry a visible lower trust label.

## 8. M4: v1.0

### Features
- **Narrated walkthrough video export** (steps, captions, text-to-speech; MP4). This is goal 7.
- **Signed `.lumen` bundles,** with restricted mode for unsigned ones.
- **Ingest** PPTX, DOCX and Parquet. *Done during M4:* Word and PowerPoint files read with their headings, bold terms, values, tables and Office Math equations (provenance by paragraph or slide); Parquet tables (snappy, gzip or zstd) read as CSV would be.
- **Touch support** and a second UI language. *Done during M4:* Spanish (`es`) next to English: every interface string, the Scene Description and spoken formulas ("menos", "al cuadrado"); chosen by `LUMEN_LANG` or the system language, switchable in Display; a test keeps the two files message-for-message with the same variables. Lesson text from documents and templates stays in its own language.
- **Signed releases** for Windows, macOS and Linux, tested on the PRD's reference hardware.
- **Published benchmarks** and pilot results from the intro mechanics course.

### Acceptance criteria
- Exported MP4 plays in common players. Captions match the on-screen steps, and the export is reproducible from the same session. *Done during M4:* "Export video (.mp4)" in the panel, or `lumen-app LESSON --export-video OUT.mp4`, renders each guided step with the CPU renderer and the fixed-step simulation, narrated by the system voice (`say`, `espeak-ng`, Windows speech) and shown for its narration plus a pause; ffmpeg encodes H.264 (yuv420p) + AAC in MP4 with faststart. Captions are the step texts, on screen in each frame, as an MP4 timed-text track and as an `.srt` file. Bit-exact settings make two exports of the same session byte-identical (tested, with ffprobe checks of the streams and duration; CI installs ffmpeg and espeak-ng). Without ffmpeg the export says what to install; without a voice it is captioned and silent. Building it fixed the CPU renderer, which drew a fixed 16 m grid instead of the real floor and dropped faces reaching behind the camera, and taught it to draw text.
- Unsigned bundles open only in restricted mode (no external solvers, no network, no scripts). A tampered signed bundle is rejected. *Done during M4:* a `.lumen` bundle is a zip of the Spec and its data with a manifest of SHA-256 hashes, signed with Ed25519 by its author (`lumen_core::bundle`). A bundle opens fully only when its author's key is trusted (the user's own key, or one added with "Trust …"); unsigned or unknown-author bundles open restricted: external solvers are removed, data comes only from inside the bundle, and Specs hold no scripts or network calls. A changed, added or removed file, or a bad signature, rejects the bundle; unsafe file names and oversized parts are refused. Each author makes their key on their own machine (`~/.lumen/author.json`, readable by them only).
- Installers pass signature checks on all three platforms.
- Touch covers every gesture that has a trackpad equivalent, and the keyboard parity rule still holds. *Done during M4:* drag on empty space orbits (one finger); dragging an object moves or throws it (one finger, and a second finger cancels a throw); two-finger scroll pans (two-finger drag), and over the selected object changes its parameter (decided where the gesture starts); pinch zooms; click selects (tap); hover shows a data point's values (tap pins them); hover tooltips (press and hold, by egui). After the first touch gesture ends, controls become finger-sized (36-point rows) and the help lists the touch gestures. Tested with touch events sent as egui-winit sends them; not yet tried on a physical touch screen. Keyboard paths are unchanged and their tests pass.
- Benchmarks are published with method and reference hardware. *Done during M4:* [docs/benchmarks.md](docs/benchmarks.md) gives the method and reference hardware (Apple M4 Pro, the machine of every earlier measurement), and `bench/run.sh` reproduces it: binary 24.2 MB, cold start 0.19 s, idle 0.067 % CPU and 117–120 MB, a 1M-row table in 0.79 s, frame time 8.4 ms with 1000 moving objects (paced to the 120 Hz display), all within budget.
- The screen-reader test script (`docs/accessibility-test-script.md`) passes with NVDA on Windows (moved from M3).
- Pilot report published. **[Proposed]** It includes a minimum cohort size and a learning-outcome measure agreed with the course lead.

## 9. Accessibility (cross-cutting)

Colour-blind-safe palettes, adjustable text size, high contrast, reduced motion, localisable Fluent UI strings and full keyboard parity are required in every milestone. Screen-reader support (Scene Description) lands in M3. New features cannot ship without a keyboard path.

## 10. Security

- **Kept:** Spec validation on every load and every patch; external-solver sandboxing and safety rules.
- **New (M2):** MCP permissions with per-agent grants, `PERMISSION_DENIED` default, localhost-only HTTP with token and origin checks.
- **New (M3):** restricted evaluator and resource limits for equation-to-simulation.
- **New (M4):** bundle signing and restricted mode for unsigned content.
- **Principle:** content from documents, agents and LLMs is untrusted until validated.

## 11. Performance targets

| Metric | Measured (M1) | Target through v1.0 |
|---|---|---|
| Idle CPU | 0.03% | at or below 0.1% |
| RAM | about 120 MB | at or below 200 MB typical session |
| Binary size | 21 MB | at or below 40 MB core |
| Cold start | under 1 s | under 1.5 s |
| CSV size | 1M rows | 1M rows or more, no regression |

## 12. After v1 (roadmap, not committed)

- Computer-vision smart board: camera and projector track a laser, pen or finger and turn it into touch input. It depends on M4 touch support.
- Classroom smart-board support, Windows-based boards first.
- Digital logic and computer-internals archetype (bits through gates, registers and memory), built on the electronics engine. It depends on the M3 circuits archetype.
- VR or AR mode for 3D practicals (see Q-VR).
- Engineering physics track: OpenFOAM or SU2, LAMMPS, Project Chrono and a PIC code (decided in Q10 to come after v1).
- Agent-authored lesson libraries: agents write and validate Specs in bulk, using the M2 interface.

## 13. Risks

| Risk | Mitigation |
|---|---|
| Selector accuracy drops on unseen papers (75% today) | Disjoint 150+ document test set; top-3 offer; Concept Map fallback; correction UI |
| LLM output is wrong or unsafe | Validation gate; template fallback; mandatory citations |
| Scope growth in M3 | Archetypes ship in priority order; unverified domains are labelled |
| Footprint growth (OCR, languages) | Hard budgets; optional downloads |
| Agent misuse of ingest or control | Default-deny grants; untrusted-input rules |

## 14. Open questions

- Q2, Q8, Q9: carried over from PRD-2 and still open (see PRD-2 v0.7 for wording).
- Q5 decided (M2): no bundled local model. Bring your own key: remote models only, through the user's own Claude API account, off unless the `llm_remote` grant is given. Everything works without a model (templates).
- Q-VR: Does VR/AR stay a non-goal, or become a post-v1 roadmap item?
- Q-Board: Is smart-board support a product commitment, and which hardware first?
- Q-Logic: Is the digital-logic archetype in scope, and does it need its own engine rather than extending the electronics engine?
- Q-Domains: Must all 14 engine domains be verified for v1.0?
- Q-Pilot: What outcome measure and cohort size define a successful pilot?

## 15. Milestone summary

| Milestone | Status | Exit |
|---|---|---|
| M0, M1 | Done | Baseline in section 5 |
| M2 | Done | Section 6 criteria (CI green on Linux, 2026-12-27) |
| M3 | Done | Section 7 criteria (VoiceOver run reported 12/12, 2026-12-30) |
| M4 | Planned | Section 8 criteria |
