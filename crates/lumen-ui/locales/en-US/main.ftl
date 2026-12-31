# Lumen3D viewer UI strings (PRD §6.6: Fluent from M1). Spanish is in ../es/main.ftl (M4); keep the two in step.
# Numbers arrive already formatted, so translations keep the same precision.

## Panel: lesson
guided-steps = Guided steps (off = free explore)
step-of = Step { $k } of { $n }
previous = Previous
next = Next
parameters = Parameters
param-keys-hint = Keys [ and ] change this; P picks another
wait-click = Next step when you select { $what } (click it, or press Tab).
wait-param = Next step when you change { $name }.
wait-seconds = Next step after { $seconds } s of simulation.
selected-idea = Selected idea
click-a-node = Click a node to see where it came from.
why = Why?

## Panel: simulation
waves = Waves
simulation = Simulation
run = Run
pause = Pause
step = Step
reset = Reset
add-ball = + Ball
add-crate = + Crate
ball-name = Ball { $n }
crate-name = Crate { $n }
grade-verified = Verified engineering
grade-preview = Simplified preview
physics-grade = Physics grade: { $grade }
physics-grade-solver = Physics grade: { $grade } · solver: { $solver }
numbers-source = Where the numbers come from
timeline = timeline: t = { $t } s (last { $span } s kept)

## Panel: data
surface = Surface
data-landscape = Data landscape
hover-point = Hover over or tap a point to see its values.

## Panel: output and display
screenshot = Screenshot (PNG)
save-session = Save session
save-session-hint = Writes { $path } with your parameter values and switches
saved = Saved { $path }
save-failed = Could not save { $path }: { $error }
export-bundle = Export bundle (.lumen)
export-bundle-hint = Writes { $path }: this session and its data in one file to share, signed with your author key
bundle-author = Author
bundle-author-hint = your name
bundle-exported = Exported { $path } (unsigned)
bundle-exported-signed = Exported { $path }, signed by { $author }
bundle-export-failed = Could not export { $path }: { $error }
bundle-trusted = Signed by { $author } (trusted)
bundle-unsigned = Restricted mode: this bundle is not signed. External solvers are off, and its data comes only from inside the bundle.
bundle-unknown-author = Restricted mode: signed by { $author }, whom you have not trusted. External solvers are off, and its data comes only from inside the bundle.
trust-author = Trust { $author }
trust-author-hint = Adds their key ({ $key }…) to your trusted authors and reopens the bundle fully
author-trusted = { $author } is now trusted
trust-failed = Could not save your trusted authors: { $error }
export-video = Export video (.mp4)
export-video-hint = Writes { $path }: the guided steps narrated by your computer's voice, with captions (needs ffmpeg)
video-progress = Exporting video: frame { $i } of { $n }
video-done = Exported { $path } ({ $seconds } s, narrated, with captions)
video-done-silent = Exported { $path } ({ $seconds } s, with captions; no system voice was found, so it is silent)
video-failed = Could not export { $path }: { $error }
video-busy = A video is already being exported
video-no-ffmpeg = ffmpeg is not installed. Install it (macOS: brew install ffmpeg; Windows: winget install ffmpeg; Linux: your package manager), then export again.
screenshot-saved = Screenshot saved: { $path }
screenshot-failed = Screenshot failed: { $error }
display = Display
text-size = text size
high-contrast = High contrast
reduced-motion = Reduced motion (start paused)
latency = Input to frame: { $p50 } ms median, { $p99 } ms p99 over { $n } input frames (target 16 ms)
latency-none = Input to frame: no input measured yet
language = Language (idioma)

## Panel: physics switches
world-switches = World switches
selected-object = Selected object
click-an-object = Click an object to select it.
sw-simulate = Simulate (off = frozen)
sw-gravity = Gravity
sw-drag = Air drag
sw-damping = Damping
sw-rotation = Rotation
sw-gyroscopic = Gyroscopic torque
sw-external = External forces (throws)
sw-collisions = Collisions
sw-em = Electromagnetism
gravity-slider = gravity m/s²
magnetic-slider = magnetic field By (T)
electric-slider = electric field Ex (V/m)
bounciness = bounciness
friction = friction
charge = charge (C)
linear-damping = linear damping
mass-readout = mass { $kg } kg
position-readout = position ({ $x }, { $y }, { $z }) m
speed-readout = speed { $v } m/s

## Waves and optics readouts
wave-string = Mode { $mode }: wavelength 2L/n = { $lambda } m, frequency n·c/(2L) = { $f } Hz, { $nodes } node(s) between the ends
wave-fringes = Fringe spacing λL/d = { $spacing } mm (λ = { $lambda } nm, d = { $d } mm, L = { $screen } m)
wave-tir = θ1 = { $angle }° is past the critical angle { $critical }°: total internal reflection
wave-snell = Snell: { $n1 } sin { $angle }° = { $n2 } sin θ2, so θ2 = { $out }°
total-internal-reflection = total internal reflection

## Trust labels and sources ("Why?")
trust-sourced = Sourced
trust-template = Template
trust-assumed = Assumed
trust-ai = AI-generated, verify
trust-ocr = From OCR of a scan, verify against the page
why-none = No source recorded for this element.
why-template = A default from the template, not from the document.
why-assumed = Assumed by the generator; the document does not state it.
why-no-passage = No passage recorded.
loc-line = line { $line }
loc-line-path = line { $line } ({ $path })
loc-page = page { $n }
loc-file-line = { $file }, line { $line }
loc-cell = cell { $idx }, line { $line }
loc-row = row { $row }
loc-row-col = row { $row }, column { $col }

## Data landscapes
plot-it = Plot it
back-to-map = Back to the map
plot-summary = { $latex } with its variables from 0.05 to 4; result from { $lo } to { $hi }
not-plottable = Not plottable here: it has { $n } free variables (one or two can be plotted)
surface-summary = { $latex } on x, y in [-2, 2]; z from { $lo } to { $hi }
landscape-summary = { $used } of { $total } rows{ $bins }: across = { $x }, up = { $y }, deep = { $z }{ $colour }
landscape-bins = { " " }in { $n } bins
landscape-colour = , colour = { $name }
log-axis = { $name } (log)
row-info = { $source } row { $row } (line { $line }): { $values }
bin-info = { $n } rows here; e.g. { $source } row { $row } (line { $line }): { $values }
need-3-columns = { $source }: a data landscape needs 3 numeric columns, found { $n }
no-finite-values = { $latex } has no finite values on [-2, 2]²

## Opening documents
open-button = Open…
open-hint = Open a PDF, Word, PowerPoint, Markdown, CSV, .lumen bundle or Spec file (Cmd+O). You can also drop a file on the window.
open-failed = Could not open { $path }: { $error }
drop-to-open = Drop to open
offer-heading = Not sure which simulation fits this document. Pick one:
arch-mechanics = Mechanics
arch-waves = Waves & optics
arch-data = Data landscape
arch-concept-map = Concept Map

## Help
help-mouse = Drag empty space: orbit · Shift/right-drag or two fingers: pan · Pinch or wheel: zoom
    Click: select · Drag an object: move or throw it · Scroll over the selected object: change its parameter
help-touch = Touch: one finger orbits, moves or throws an object, and taps to select · two fingers pan, or over the selected object change its parameter · pinch to zoom · press and hold for a tip
help-keys = Keys: Tab select · arrows/PgUp/PgDn move (or orbit) · Shift+arrows pan · T aim, Enter throw · P, [ ] parameter · Space pause · R reset · , . timeline · N/B step · +/- zoom · F12 screenshot · F6 panel · W stopwatch · K measuring point · D scene description · Cmd+O open · Esc deselect
keys-in-panel = Keyboard: panel (Tab, arrows, Space, Enter). F6 or Esc: back to the 3D view
edit-session = Edit session
edit-session-hint = Fix parameters, step text, quizzes, trust labels and sources, or edit the raw Spec
editor-title = Session editor
editor-form = Form
editor-json = Spec JSON
editor-fix-json-first = The Spec JSON does not parse; fix it in the Spec JSON tab first.
editor-json-error = The Spec JSON does not parse: { $error }
editor-invalid = Fix these before applying:
editor-valid = Valid: ready to apply.
editor-apply = Apply
editor-apply-save = Apply and save
editor-close = Close
editor-applied = Applied your edits
editor-session-title = Title
editor-params = Parameters
editor-min = min
editor-max = max
editor-default = default
editor-unit = unit
editor-steps = Steps
editor-step = Step { $n }
editor-quizzes = Quizzes
editor-question = Question
editor-answer = Answer
editor-tolerance = Tolerance
editor-setup = Setup
editor-observable = Observable
editor-labels = Trust labels and sources
editor-source = Source
editor-quote = Quote
editor-remove-link = Remove source
editor-source-tab = Document
editor-source-note = Corrections are saved next to the document and re-applied every time it is opened.
editor-save-corrections = Save corrections and reopen
editor-remove-node = Remove (extracted by mistake)
editor-latex = LaTeX
editor-latex-unparsed = This equation is outside the supported LaTeX subset, so it cannot be plotted or simulated.
editor-symbol = Symbol
editor-value = value
editor-saved-corrections = Saved corrections
editor-undo = Undo
corrections-save-failed = Could not save the corrections: { $error }
equations = Equations
equation-time = t = { $t } s
equation-diffusion-time = simulated time { $t } s
run-it = Run it
run-it-hint = Run this differential equation as a simulation
arch-equation = Equations, running
model = Model
model-capacitor-voltage = capacitor voltage
model-current = current
model-gas-pressure = Pressure from wall impacts: { $p } Pa (± { $se }); ideal gas law NkT/V: { $ideal } Pa
model-gas-temperature = Temperature from the atoms' speeds: { $t } K
model-circuit-now = t = { $t } s: capacitor { $v } V, current { $i } A
model-circuit-tau = Time constant RC = { $tau } s
model-circuit-period = Natural period 2π√(LC) = { $period } s
model-packet = Total probability { $norm }, mean position { $x }, width { $w } (natural units)
arch-electromagnetism = Electromagnetism
arch-thermodynamics = Gases and heat
arch-circuits = Circuits
arch-kinetics = Reaction kinetics
arch-quantum = Quantum
tools = Tools: ruler, protractor, stopwatch
tool-off = Off
tool-ruler = Ruler
tool-protractor = Protractor
tool-hint = Click objects or the floor to place points (or select with Tab and press K). The protractor's first point is the vertex.
ruler-reading = Distance: { $d } m
protractor-reading = Angle: { $a }°
stopwatch-start = Start stopwatch
stopwatch-stop = Stop stopwatch
stopwatch-reset = Reset
stopwatch-reading = { $t } s (simulated time)
quiz-heading = Check yourself
quiz-check = Check
quiz-right = Right.
quiz-wrong = Not quite: try again, or change a parameter and watch.
quiz-your-answer = Your answer
quiz-right-value = Right: { $answer }.
quiz-not-yet = Not yet: measure it in the scene, or work it out from the equations.
quiz-prediction = Your prediction (write it before you run it)
quiz-reveal = Reveal: run it
quiz-watch = Now watch: { $what }. Was your prediction right?
graph-heading = Change X, watch Y
graph-change = Change
graph-watch = Watch
graph-plot = Plot
graph-nothing = Nothing to plot: that quantity could not be measured across this range.
graph-hint = The yellow line is the current value. Click the graph to set it.
describe-heading = Scene description (for screen readers; D)
describe-title = { $title }: { $kind }.
describe-step = Step { $k } of { $n }: { $text }
describe-paused = Paused at t = { $t } s.
describe-running = Running, t = { $t } s.
describe-at-rest = at rest
describe-rising = rising at { $v } m/s
describe-falling = falling at { $v } m/s
describe-moving = moving at { $v } m/s
describe-selected = (selected)
describe-body = { $name } { $sel }: x { $x } m, height { $y } m, z { $z } m, { $motion }.
describe-more = And { $n } more objects.
describe-rod = { $b } hangs from { $a } at { $deg }° from straight down.
describe-particles = { $n } particles, average height { $h } m.
describe-diffusion = The pulse has spread: its peak is { $peak }% of where it started.
describe-axes = Axes: { $x } left to right, { $y } up, { $z } front to back.
describe-map = A concept map of { $n } ideas with { $links } links, { $eqs } of them equations.
describe-map-selected = Selected: { $label } ({ $kind }), linked to { $linked }.
describe-map-hint = Press Tab to move between ideas.
describe-grade = Physics grade: { $grade }.
library-heading = Library ({ $n })
library-search = Search
library-search-hint = title, topic or equation
library-none = Nothing matches.
library-progress = (step { $step }/{ $steps }, quizzes { $right }/{ $quizzes })
library-missing = { $path } is no longer there.
battery-mode = Battery saver (30 frames a second)
battery-mode-hint = Turned on at start when the computer is on battery.
equation-lagging = Running slower than real time on this computer; the results are unchanged.

## Formulas read aloud (scene description)
math-plus = plus
math-minus = minus
math-over = over
math-squared = squared
math-cubed = cubed
math-power = to the power
math-sqrt = square root of
math-of = of
math-sub = sub
math-pi = pi
