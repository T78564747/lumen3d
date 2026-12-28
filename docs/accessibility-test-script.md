# Screen reader test script (NVDA and VoiceOver)

PRD-3 §7 requires this script to pass with NVDA (Windows) and VoiceOver (macOS) before M3 is accepted.
Automated tests check that every session type has a complete Scene Description and that it is reachable by
keyboard; this script checks that a person using a screen reader can actually follow a session.

Run it once per screen reader. Record results in the table at the end and keep the filled-in copy with the
release notes. Do not use a mouse at any point.

## Setup

1. Build and start the app: `cargo run --release -p lumen-app examples/projectile.ron`.
2. Start the screen reader:
   - **NVDA**: Ctrl+Alt+N. Use NVDA 2024.1 or later.
   - **VoiceOver**: Cmd+F5. Use the default voice and verbosity.
3. Give the Lumen window focus (Alt+Tab or Cmd+Tab).

## Steps

| # | Do | Expect to hear |
|---|---|---|
| 1 | Press **D**, then **F6** | The panel takes focus. Moving through it (Tab, or VO+arrows) reaches "Scene description", then its lines: the session title and kind, "Step 1 of 3: …", "Paused at t = …" or "Running …", one line per object with its position and motion, and "Physics grade: …" last. |
| 2 | Press **F6** to return to the 3D view, then **Space** | The simulation starts. Press D and F6 again: the ball's line now says "rising" or "falling" with a speed, and the time has advanced. |
| 3 | Press **Tab** in the 3D view | The next object is selected; its line in the description ends "(selected)". |
| 4 | Press **N** | The next guided step; the description's step line changes to "Step 2 of 3: …". |
| 5 | Press **]** twice | The focused parameter changes; the parameter's slider value is announced when the panel is focused. |
| 6 | F6 into the panel, open "Tools", choose **Ruler**; F6 back; Tab to the ball, press **K**, Esc, press **K** | The description gains "Distance: … m". |
| 7 | Press **W**, wait a few seconds, press **W** | The description gains "… s (simulated time)". |
| 8 | F6 into the panel and answer "Check yourself" with Space on a choice, then "Check" | "Right." or "Not quite: …" is read out. |
| 9 | Open `examples/pendulum-notes.md` (Cmd/Ctrl+O, type the path, Enter) | The description reads the pendulum's angle: "… hangs from … at …° from straight down". |
| 10 | Open `examples/planets.csv` | The description reads the data summary and "Axes: … left to right, … up, … front to back". |
| 11 | Open a document with no physics (for example a corpus essay) | "A concept map of N ideas …"; Tab moves between ideas and the description reads "Selected: …, linked to …". |
| 12 | Open a document with a differential equation (for example `d^2x/dt^2 = -k/m x`) | The equations ("dx/dt = …") and their current values are read. |

## Pass criteria

- Every "Expect to hear" row is read without using the mouse.
- Nothing in the description is read as an unlabelled button, "graphic" or "unknown".
- Values update when the description is read again after the scene changes.

## Results

| Screen reader | Version | OS | Tester | Date | Rows passed | Notes |
|---|---|---|---|---|---|---|
| NVDA | | Windows | | | /12 | |
| VoiceOver | | macOS | | | /12 | |
