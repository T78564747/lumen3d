# Screen reader test script (NVDA and VoiceOver)

PRD-3 requires this script to pass with VoiceOver (macOS) before M3 is accepted, and with NVDA (Windows) before v1.0 (M4). The project owner moved NVDA to M4 on 29 Dec 2026.
Automated tests check that every session type has a complete Scene Description and that it is reachable by
keyboard; this script checks that a person using a screen reader can actually follow a session.

Run it once per screen reader. Record results in the table at the end and keep the filled-in copy with the
release notes. Do not use a mouse at any point.

## Setup

1. Build and start the app: `cargo run --release -p lumen-app examples/projectile.ron`.
2. Start the screen reader:
   - **NVDA**: Ctrl+Alt+N. Use NVDA 2024.1 or later.
   - **VoiceOver**: Cmd+F5. Use the default voice and verbosity.
3. Give the Lumen window focus (Alt+Tab or Cmd+Tab). On a Mac, if the app is on another desktop or the screen is a full-screen app, switch to its desktop first: VoiceOver reads nothing from a window on another Space.
4. The app starts running, and its first guided step moves on after 3 s. Put it back at the start: press **Space** (pause), **R** (the ball returns to launch) and **B** (back to step 1).

## Steps

| # | Do | Expect to hear |
|---|---|---|
| 1 | Press **D**, then **F6** | The panel takes focus. Moving through it (Tab, or VO+arrows) reaches "Scene description", then its lines: the session title and kind, "Step 1 of 3: …", "Paused at t = …" or "Running …", one line per object with its position and motion, and "Physics grade: …" last. |
| 2 | Press **F6** to return to the 3D view, then **Space**, then **Space** again within about one second (the ball lands about 1.6 s after launch) | The simulation runs, then pauses with the ball in the air. Press F6 (not D, which closes the panel): the time reads "Paused at t = …" above 0, and the ball's line says "rising at … m/s" or "falling at … m/s". Press F6 to return to the 3D view. |
| 3 | Press **Tab** in the 3D view | The next object is selected; its line in the description ends "(selected)". |
| 4 | Press **N** | The next guided step; the description's step line changes to "Step 2 of 3: …". |
| 5 | Press **]** twice | The focused parameter changes; the parameter's slider value is announced when the panel is focused. |
| 6 | F6 into the panel, open "Tools", choose **Ruler**; F6 back; Tab to the ball, press **K**, Esc, press **K** | The description gains "Distance: … m". |
| 7 | Press **W**, wait a few seconds, press **W** | The description gains "… s (simulated time)". |
| 8 | Open `examples/pendulum-notes.md` (Cmd/Ctrl+O, type the path, Enter) | The description stays open and reads the pendulum's angle: "… hangs from … at …° from straight down". |
| 9 | Open `corpus/docs/ideal-gas-law.md`, F6 into the panel and answer "Check yourself" with Space on a choice, then "Check" | The question ("At a fixed volume, doubling the temperature…"), then "Right." or "Not quite: …" is read out. (The projectile lesson has no quiz.) |
| 10 | Open `examples/planets.csv` | The description reads the data summary and "Axes: … left to right, … up, … front to back". |
| 11 | Open a document with no physics (`corpus/docs/history-of-physics.md`) | "A concept map of N ideas …"; Tab moves between ideas and the description reads "Selected: …, linked to …". |
| 12 | Open a document with a differential equation (`corpus/docs/lotka-volterra-equations.md`) | The equations are read in words ("dx/dt = alpha x minus beta x y"), never as LaTeX symbols such as "backslash alpha", with their current values. |

## Pass criteria

- Every "Expect to hear" row is read without using the mouse.
- Nothing in the description is read as an unlabelled button, "graphic" or "unknown".
- Values update when the description is read again after the scene changes.

## Results

The automated run, `the_screen_reader_script_reads_through_accesskit` in `crates/lumen-ui`, presses the same keys and
reads the AccessKit tree that VoiceOver and NVDA read. It passes all 12 rows (29 Dec 2026). Writing it found one app bug and
three script errors, all fixed: opening a document closed the description panel; row 2 said to press D again (which closes
the panel) and did not allow "moving at"; and the quiz row used the projectile lesson, which has no quiz. The first manual VoiceOver run (29 Dec 2026) found a fourth: the ball lands about 1.6 s after launch, before "rising" or "falling" can be read, so row 2 now pauses it in the air first. The same day, setup gained Space, R and B (the app starts running and its first guided step moves on after 3 s), and a keyboard run of rows 8 to 12 by Claude found that equations were read as raw LaTeX ("\\alpha x-\\beta xy"); they are now spoken in words, and the automated runs reject a backslash or `$` in any description line. The automated run does not hear speech, so the manual runs below are still required.

| Screen reader | Version | OS | Tester | Date | Rows passed | Notes |
|---|---|---|---|---|---|---|
| NVDA | | Windows | | | /12 | Moved to M4 (v1.0) by the project owner, 29 Dec 2026 |
| VoiceOver | macOS 27.2.1 default | macOS 27.2.1 | Project owner | 29–30 Dec 2026 | 12/12 (reported) | Rows 1–5 and 7 run and heard by the tester. Rows 6 and 8–12 heard while Claude pressed the keys. Row 12 was heard before a225d64, when equations still read as raw LaTeX; the spoken-words version is checked by the automated run, and a re-listen of row 12 is worth doing before v1.0. |
