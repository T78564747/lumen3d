//! lumen-ui (PRD §8.3): the session viewer. Loads a Session Spec, builds it with lumen-core, and shows it
//! through lumen-render with an orbit camera, click-to-select, drag-to-throw, the Spec's params and guided
//! steps, and the physics settings panel (PRD §6.3, §6.8).

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};
use lumen_render::{bounding_radius, Camera, Drawable};
use std::time::Instant;
use lumen_core::build::{build, defaults, ParamValue, Scene};
use lumen_core::equation::RunKind;
use lumen_core::model::{sample_at, ModelKind};
use lumen_core::spec::{Entity, Event, Interaction, Quiz, Label, Locator, Param, Rule, Session, SolverChoice, Trust, WaveSetup};
use std::sync::{Arc, Mutex};

#[macro_use]
mod i18n;
pub mod bundles;
pub use i18n::{language, set_language, LANGUAGES};
pub mod video;
mod landscape;
mod map;
mod editor;
pub mod library;
pub mod sweep;
pub mod tools;
use lumen_sim::report::Grade;
use lumen_sim::{BodyHandle, BodyType, Quat, RigidBody, Shape, Transform, Vec3};
use std::collections::BTreeMap;

/// The built-in sandbox Spec (`examples/sandbox.ron`).
pub const DEFAULT_SPEC: &str = include_str!("../../../examples/sandbox.ron");

/// Read a Spec from a file (RON or JSON by extension), or the built-in sandbox.
pub fn load_spec(path: Option<&str>) -> Result<Session, String> {
    let Some(path) = path else { return Session::from_ron(DEFAULT_SPEC).map_err(|e| e.to_string()) };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let parsed = if path.ends_with(".json") { Session::from_json(&text) } else { Session::from_ron(&text) };
    parsed.map_err(|e| format!("{path}: {e}"))
}

/// Frame-time measurement for `LUMEN_BENCH`.
struct Bench { objects: usize, last: Option<Instant>, frames: Vec<f64>, physics: Vec<f64> }
const BENCH_WARMUP: usize = 120;
const BENCH_FRAMES: usize = 600;

/// A document or Spec loaded by the app (the viewer does not depend on ingest or generation).
pub struct Loaded {
    pub spec: Session,
    /// A table for a `Surface(source: Dataset(..))`.
    pub table: Option<LoadedTable>,
    /// When the selector was unsure (PRD §6.2.2): the archetypes to offer, best first, with scores.
    pub offer: Vec<(String, f64)>,
    /// The archetype the session was generated as ("" for a Spec file).
    pub archetype: String,
    /// What was extracted from a document (with the user's corrections applied); None for a Spec file.
    pub graph: Option<lumen_core::graph::ConceptGraph>,
    /// For a `.lumen` bundle: who signed it. Untrusted bundles arrive restricted (external solvers removed).
    pub bundle: Option<lumen_core::bundle::Trust>,
}

#[derive(Clone, Debug)]
pub struct LoadedTable { pub source: String, pub columns: Vec<String>, pub rows: Vec<Vec<String>>, pub header_line: u64 }

/// The open document: where it is, the archetype offer (when the selector was unsure) and the one shown.
#[derive(Clone)]
struct OpenDoc { path: std::path::PathBuf, offer: Vec<(String, f64)>, archetype: String, graph: Option<lumen_core::graph::ConceptGraph> }

/// Load `path`, optionally as a given archetype.
pub type Loader = Box<dyn Fn(&std::path::Path, Option<&str>) -> Result<Loaded, String> + Send>;
/// Ask the user for a file (a native dialog in the app).
pub type Picker = Box<dyn Fn() -> Option<std::path::PathBuf> + Send>;

/// The simulation at one rendered frame, for the timeline (PRD §6.3.2 scrub).
struct Snapshot {
    time: f64,
    bodies: Vec<(Transform, Vec3, Vec3)>,
    waves: Vec<lumen_core::build::WaveRun>,
    particles: Vec<lumen_core::build::ParticleRun>,
    equations: Vec<lumen_core::equation::EquationRun>,
    models: Vec<lumen_core::model::ModelRun>,
}

/// The timeline keeps at most this many numbers (about 32 MB), so big particle clouds get a shorter history.
const HISTORY_BUDGET: usize = 4_000_000;

/// An object being moved with the pointer: plane depth along the camera's forward axis, grab offset, and
/// the last two positions (for the release velocity).
struct Grab { object: usize, depth: f64, offset: Vec3, last: Vec3, velocity: Vec3 }

/// One object in the scene, as the viewer knows it.
struct Object { handle: BodyHandle, name: String, color: Color32 }

/// The interactive session viewer (an eframe app).
pub struct Viewer {
    spec: Session,
    params: BTreeMap<String, ParamValue>,
    /// Current guided step (PRD §6.3.3).
    step: usize,
    scene: Scene,
    objects: Vec<Object>,
    camera: Camera,
    selected: Option<usize>,
    /// Concept Map nodes and links (PRD §6.2.2), laid out once per Spec.
    map: map::Map,
    selected_node: Option<usize>,
    /// Data landscape or equation surface (PRD §6.2.3), if the Spec has one.
    landscape: Option<landscape::Landscape>,
    /// Simulation paused (no repaints while paused, PRD §7.4).
    pub paused: bool,
    /// Screen drag that started on the selected object, for drag-to-throw.
    throw_drag: Option<egui::Vec2>,
    /// Throw being aimed with the keyboard (T, arrows, Enter), in screen pixels like a drag.
    key_throw: Option<egui::Vec2>,
    /// Parameter that `[` and `]` change (P cycles it).
    focused_param: usize,
    /// Guided mode shows the Spec's steps; Free Explore hides them (PRD §6.3.3).
    pub guided: bool,
    grab: Option<Grab>,
    /// Scroll over the selected object, in points, not yet turned into parameter steps.
    scroll_acc: f32,
    history: std::collections::VecDeque<Snapshot>,
    /// The timeline frame being shown after scrubbing; later frames are dropped only when the run continues.
    cursor: Option<usize>,
    sim_time: f64,
    /// F6: keyboard drives the side panel's widgets instead of the 3D view (PRD §6.6).
    pub keys_in_panel: bool,
    /// Opening documents from inside the app (drop, Open…, Cmd+O); set by the app.
    pub loader: Option<Loader>,
    pub picker: Option<Picker>,
    /// The open document, the archetype offer (if the selector was unsure) and the archetype shown.
    doc: Option<OpenDoc>,
    /// What the user did this frame, for guided steps that wait (Spec `Step.wait_for`).
    clicked: Option<String>,
    /// What the user did, for an agent watching this session (`take_events`).
    events: Vec<ViewerEvent>,
    changed_param: Option<String>,
    /// A Concept Map equation being plotted in place of the map.
    plotting: Option<String>,
    /// Input latency instrumentation (PRD §7: <= 16 ms from input event to frame submit): CPU time of frames
    /// that handled input, as eframe reports it on the following frame.
    input_frame_secs: std::collections::VecDeque<f32>,
    last_frame_had_input: bool,
    /// Where Save session and screenshots go (the app sets it next to the opened file).
    pub save_path: std::path::PathBuf,
    /// Last save / screenshot message, filled in by the screenshot callback too.
    status: Arc<Mutex<String>>,
    /// Accessibility (PRD §6.6): text size factor, high contrast, start paused.
    text_size: f32,
    high_contrast: bool,
    reduced_motion: bool,
    alpha: f64,
    gpu: bool,
    /// Where the 3D view was drawn last frame (used by interaction tests to aim at objects).
    view_rect: Rect,
    bench: Option<Bench>,
    /// The session editor, while open.
    editor: Option<editor::Editor>,
    /// Ruler, protractor and stopwatch (PRD-3 §7 learning tools).
    pub tools: tools::Tools,
    /// The learner's answers to the Spec's quizzes, one per quiz.
    quiz: Vec<QuizState>,
    /// "Change X, watch Y": the chosen slider, the chosen quantity, and the last plot.
    graph: GraphState,
    /// The Scene Description panel is open (D toggles it).
    pub describe_open: bool,
    /// Documents opened before, with progress (set by the app).
    pub library: Option<library::Library>,
    library_query: String,
    /// Battery saver: at most 30 frames a second while running.
    pub battery: bool,
    /// The user's author key and trusted authors (set by the app); None disables signing.
    pub bundle_keys: Option<bundles::BundleKeys>,
    /// The open bundle's signer, shown as restricted mode unless trusted; None when not a bundle.
    trust: Option<lumen_core::bundle::Trust>,
    /// The author name typed for export; read from the author key on first use.
    author_name: Option<String>,
    /// The table behind a data landscape, exported with the session (bundle, video).
    table: Option<LoadedTable>,
    /// A touch screen was used: larger hit targets and the touch help line (PRD-3 §8).
    touch_mode: bool,
    touch_seen: bool,
    /// The current two-finger gesture (by start time): the parameter it changes, or None to pan.
    touch_target: Option<(f64, Option<usize>)>,
    /// A video export running in the background.
    video_job: Option<std::thread::JoinHandle<()>>,
    /// `LUMEN_STARTUP_TIME=1` (benchmarks): when the process started; the first drawn frame prints the time since
    /// and closes the window.
    pub startup_from: Option<Instant>,
    /// The landscape point tapped or clicked last, whose values stay shown (touch has no hover).
    pinned_point: Option<(Vec3, String)>,
}

#[derive(Clone, Debug, Default)]
struct GraphState { x: Option<String>, y: usize, points: Vec<(f64, f64)>, plotted: Option<(String, String)> }

/// A quiz being answered: the choice or typed answer, whether it was checked and right, and for a
/// predict-then-reveal practical whether the run was revealed.
#[derive(Clone, Debug, Default)]
struct QuizState { choice: Option<usize>, text: String, result: Option<bool>, revealed: bool }

fn at(x: f64, y: f64, z: f64) -> Transform { Transform { position: Vec3::new(x, y, z), orientation: Quat::IDENTITY } }

impl Viewer {
    /// `gpu`: draw with lumen-render's wgpu renderer (call `lumen_render::gpu::init` first) instead of the CPU fallback.
    pub fn new(spec: Session, gpu: bool) -> Self {
        let params = defaults(&spec);
        let scene = build(&spec, &params).expect("callers check the Spec builds");
        let map = map::layout(&spec);
        let mut v = Self { spec, params, step: 0, scene, objects: Vec::new(), selected: None, map, selected_node: None, landscape: None, paused: false, throw_drag: None, key_throw: None, focused_param: 0, guided: true, grab: None, scroll_acc: 0.0, history: Default::default(), cursor: None, sim_time: 0.0, keys_in_panel: false, loader: None, picker: None, doc: None, clicked: None, events: Vec::new(), changed_param: None, plotting: None, input_frame_secs: Default::default(), last_frame_had_input: false,
            save_path: "lumen-session.ron".into(), status: Default::default(), text_size: 1.0, high_contrast: false, reduced_motion: false, alpha: 0.0, gpu, bench: None, view_rect: Rect::NOTHING, editor: None, tools: Default::default(), quiz: Vec::new(), graph: Default::default(), describe_open: false, library: None, library_query: String::new(), battery: false, bundle_keys: None, trust: None, author_name: None, table: None, touch_mode: false, touch_seen: false, touch_target: None, video_job: None, startup_from: None, pinned_point: None,
            camera: Camera { yaw: 0.6, pitch: 0.45, distance: 14.0, target: Vec3::new(0.0, 1.0, 0.0), fov_y: 50f32.to_radians() } };
        v.quiz = vec![QuizState::default(); v.spec.quizzes.len()];
        if v.spec.steps.is_empty() { v.reset(); } else { v.go_to_step(0); }
        v.landscape = v.spec.entities.iter().find_map(|e| match e {
            lumen_core::spec::Entity::Surface { source: lumen_core::spec::SurfaceSource::Expr(l), .. } =>
                landscape::from_expr(l).map_err(|e| eprintln!("lumen-app: surface: {e}")).ok(),
            _ => None,
        });
        v
    }

    /// Open a document (or Spec) through the app's loader, as `archetype` if given, keeping the display
    /// settings. Errors are shown in the panel and the current session stays.
    pub fn open(&mut self, path: &std::path::Path, archetype: Option<&str>) {
        let Some(loader) = self.loader.as_ref() else { return };
        match loader(path, archetype) {
            Ok(loaded) => self.show(path, loaded),
            Err(e) => *self.status.lock().expect("status lock") = tr!("open-failed", path = path.display(), error = e),
        }
    }

    /// Replace the session with a loaded one.
    pub fn show(&mut self, path: &std::path::Path, loaded: Loaded) {
        let mut v = Viewer::new(loaded.spec, self.gpu);
        if let Some(t) = &loaded.table && let Err(e) = v.set_table(&t.source, &t.columns, &t.rows, t.header_line) {
            *v.status.lock().expect("status lock") = e;
        }
        v.loader = self.loader.take();
        v.picker = self.picker.take();
        (v.text_size, v.high_contrast, v.reduced_motion, v.battery, v.describe_open) = (self.text_size, self.high_contrast, self.reduced_motion, self.battery, self.describe_open);
        if v.reduced_motion { v.paused = true; }
        v.library = self.library.take();
        (v.bundle_keys, v.author_name, v.trust, v.touch_mode) = (self.bundle_keys.take(), self.author_name.take(), loaded.bundle.clone(), self.touch_mode);
        if let Some(lib) = v.library.as_mut() {
            let terms = loaded.graph.as_ref().map(|g| g.nodes.iter().filter(|n| matches!(n.kind, lumen_core::graph::NodeKind::Concept | lumen_core::graph::NodeKind::Equation)).take(30).map(|n| n.label.clone()).collect()).unwrap_or_default();
            lib.record_open(path, &v.spec.title, &v.spec.archetype, terms, v.spec.steps.len(), v.spec.quizzes.len());
            if let Err(e) = lib.save() { eprintln!("lumen-app: library: {e}"); }
        }
        let stem = path.file_stem().map(|s| s.to_string_lossy().trim_end_matches(".session").to_string()).unwrap_or_default();
        v.save_path = path.with_file_name(format!("{stem}.session.ron"));
        v.doc = Some(OpenDoc { path: path.to_path_buf(), offer: loaded.offer, archetype: loaded.archetype, graph: loaded.graph });
        *self = v;
    }

    /// Give a `Surface(source: Dataset(..))` its table (the Spec references the file; the app reads it).
    pub fn set_table(&mut self, source: &str, columns: &[String], rows: &[Vec<String>], header_line: u64) -> Result<(), String> {
        self.landscape = Some(landscape::from_table(source, columns, rows, header_line)?);
        self.table = Some(LoadedTable { source: source.to_string(), columns: columns.to_vec(), rows: rows.to_vec(), header_line });
        Ok(())
    }

    /// The landscape point under a screen position, within 10 px.
    fn pick_point(&self, s: Pos2, rect: Rect) -> Option<&landscape::Point> {
        self.landscape.as_ref()?.points.iter().filter_map(|p| self.camera.project(p.pos, rect).map(|(at, _)| (p, at.distance(s))))
            .filter(|(_, d)| *d <= 10.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(p, _)| p)
    }

    fn add(&mut self, body: RigidBody, name: &str, color: Color32) -> usize {
        let handle = self.scene.world.add_body(body);
        self.objects.push(Object { handle, name: name.into(), color });
        self.objects.len() - 1
    }

    /// Rebuild the scene from the Spec with the current param values.
    fn reset(&mut self) {
        match build(&self.spec, &self.params) {
            Ok(scene) => self.scene = scene,
            Err(e) => { eprintln!("lumen-app: {e}"); return; } // keep the old scene; params are range-checked by the sliders
        }
        let materials: BTreeMap<&str, &str> = self.spec.entities.iter().filter_map(|e| match e {
            lumen_core::spec::Entity::Body(b) => Some((b.id.as_str(), b.material.as_deref().unwrap_or(""))),
            _ => None,
        }).collect();
        self.objects = self.scene.bodies.iter().map(|(id, h)| Object { handle: *h, name: id.clone(), color: material_color(id, materials.get(id.as_str()).copied().unwrap_or("")) }).collect();
        self.selected = None;
        self.alpha = 0.0;
        self.grab = None;
        self.history.clear();
        self.cursor = None;
        self.sim_time = 0.0;
        if self.reduced_motion { self.paused = true; }
    }

    /// Rebuild with new param values, keeping the same object selected.
    fn reset_keeping_selection(&mut self) {
        let name = self.selected.map(|i| self.objects[i].name.clone());
        self.reset();
        self.selected = name.and_then(|n| self.objects.iter().position(|o| o.name == n));
    }

    /// The slider bound to this object (e.g. `ball.launch_speed`), else the focused slider.
    fn param_for(&self, object: usize) -> Option<usize> {
        let prefix = format!("{}.", self.objects[object].name);
        let slider = |k: &usize| matches!(self.spec.params[*k], Param::Slider { .. });
        (0..self.spec.params.len()).filter(slider).find(|&k| self.spec.bindings.get(self.spec.params[k].name()).is_some_and(|p| p.starts_with(&prefix)))
            .or(Some(self.focused_param).filter(|k| *k < self.spec.params.len() && slider(k)))
    }

    /// Move slider `k` by `steps` of its step size and rebuild.
    fn nudge_param(&mut self, k: usize, steps: f64) {
        if let Param::Slider { name, range: (lo, hi), step, .. } = &self.spec.params[k] {
            let inc = if *step > 0.0 { *step } else { (hi - lo) / 50.0 };
            if let Some(ParamValue::Number(x)) = self.params.get_mut(name) { *x = (*x + inc * steps).clamp(*lo, *hi); }
            self.focused_param = k;
            self.changed_param = Some(name.clone());
            if let Some(v) = self.params.get(name) { self.events.push(ViewerEvent::ParamChanged { name: name.clone(), value: *v }); }
            self.reset_keeping_selection();
        }
    }

    fn record_input_frame(&mut self, secs: f32) {
        if self.input_frame_secs.len() == 600 { self.input_frame_secs.pop_front(); }
        self.input_frame_secs.push_back(secs);
    }

    /// Median and 99th-percentile processing time (ms) of recent frames that handled input, and how many.
    pub fn input_latency_ms(&self) -> Option<(f64, f64, usize)> {
        if self.input_frame_secs.is_empty() { return None; }
        let mut v: Vec<f64> = self.input_frame_secs.iter().map(|s| *s as f64 * 1e3).collect();
        v.sort_by(f64::total_cmp);
        Some((v[v.len() / 2], v[((v.len() * 99) / 100).min(v.len() - 1)], v.len()))
    }

    /// Id of the selected object or map node.
    fn selection_id(&self) -> Option<String> {
        self.selected.map(|i| self.objects[i].name.clone()).or_else(|| self.selected_node.map(|i| self.map.nodes[i].id.clone()))
    }

    /// Guided steps that wait (Spec `Step.wait_for`): move on once the user has done what the step asks.
    fn check_wait(&mut self) {
        let (clicked, changed) = (self.clicked.take(), self.changed_param.take());
        if !self.guided || self.step + 1 >= self.spec.steps.len() { return; }
        let done = match &self.spec.steps[self.step].wait_for {
            Some(Event::Click(id)) => clicked.as_ref() == Some(id),
            Some(Event::ParamChanged(name)) => changed.as_ref() == Some(name),
            Some(Event::Seconds(t)) => self.sim_time >= *t,
            None => false,
        };
        if done { self.go_to_step(self.step + 1); }
    }

    /// Record the current frame on the timeline.
    fn record(&mut self) {
        if let Some(k) = self.cursor.take() { self.history.truncate(k + 1); } // running on from a scrubbed frame
        let snap = Snapshot {
            time: self.sim_time,
            bodies: self.objects.iter().map(|o| { let b = self.scene.world.body(o.handle); (b.transform, b.linear_velocity, b.angular_velocity) }).collect(),
            waves: self.scene.waves.clone(),
            particles: self.scene.particles.clone(),
            equations: self.scene.equations.clone(),
            models: self.scene.models.clone(),
        };
        let size = 20 * snap.bodies.len() + snap.waves.iter().map(|w| w.string.as_ref().map_or(4, |s| 2 * s.displacement().len())).sum::<usize>()
            + 6 * snap.particles.iter().map(|p| p.positions.len()).sum::<usize>()
            + snap.equations.iter().map(|e| match &e.kind { RunKind::Ode(r) => r.history.len() * (r.names.len() + 2), RunKind::Diffusion(_) => 200 }).sum::<usize>()
            + snap.models.iter().map(|m| m.state().len()).sum::<usize>() + 1;
        let cap = (HISTORY_BUDGET / size).clamp(60, 3600);
        if self.history.front().is_some_and(|f| f.bodies.len() != snap.bodies.len()) { self.history.clear(); } // objects were added
        while self.history.len() >= cap { self.history.pop_front(); }
        self.history.push_back(snap);
    }

    /// Show timeline frame `k` (the frames after it stay until the run continues).
    fn rewind(&mut self, k: usize) {
        let Some(snap) = self.history.get(k) else { return };
        for (o, (t, v, w)) in self.objects.iter().zip(&snap.bodies) {
            let b = self.scene.world.body_mut(o.handle);
            b.teleport(*t);
            b.linear_velocity = *v;
            b.angular_velocity = *w;
        }
        self.scene.waves = snap.waves.clone();
        self.scene.particles = snap.particles.clone();
        self.scene.equations = snap.equations.clone();
        self.scene.models = snap.models.clone();
        self.sim_time = snap.time;
        self.alpha = 1.0;
        self.cursor = Some(k);
    }

    /// The Spec with what the user changed: param values become defaults, and the world and object
    /// switches, fields and gravity are written into it (PRD §6.8: settings are saved in the Spec).
    pub fn current_spec(&self) -> Session {
        let mut s = self.spec.clone();
        for p in &mut s.params {
            let value = self.params.get(p.name()).copied();
            match (p, value) {
                (Param::Slider { default, .. }, Some(ParamValue::Number(x))) => *default = x,
                (Param::Toggle { default, .. }, Some(ParamValue::Switch(on))) => *default = on,
                _ => {}
            }
        }
        let w = &self.scene.world;
        let ws = w.settings;
        // A toggle bound to a switch saves the switch's current state (it may have been changed in the panel).
        for p in &mut s.params {
            let Param::Toggle { name, default } = p else { continue };
            let Some(path) = self.spec.bindings.get(name.as_str()) else { continue };
            *default = match lumen_core::validate::parse_target(path, &self.spec) {
                Ok(lumen_core::validate::Target::World(lumen_core::validate::WorldProp::Switch(sw))) => match sw.as_str() {
                    "gravity" => ws.gravity, "drag" => ws.drag, "damping" => ws.damping, "collisions" => ws.collisions, _ => ws.electromagnetism,
                },
                Ok(lumen_core::validate::Target::Body { id, prop: lumen_core::validate::BodyProp::Switch(sw) }) => {
                    let Some(o) = self.objects.iter().find(|o| o.name == id) else { continue };
                    let st = w.body(o.handle).settings;
                    match sw.as_str() {
                        "simulate" => st.simulate, "gravity" => st.gravity, "drag" => st.drag, "damping" => st.damping, "rotation" => st.rotation,
                        "gyroscopic" => st.gyroscopic, "external_forces" => st.external_forces, "collisions" => st.collisions, _ => st.electromagnetism,
                    }
                }
                _ => continue,
            };
        }
        s.physics.settings = Some(lumen_core::spec::WorldSwitches { gravity: ws.gravity, drag: ws.drag, damping: ws.damping, collisions: ws.collisions, electromagnetism: ws.electromagnetism });
        let f3 = |v: Vec3| [v.x, v.y, v.z];
        s.physics.fields = Some(lumen_core::spec::Fields { electric: f3(w.electric_field), magnetic: f3(w.magnetic_field) });
        if !self.gravity_is_a_param() {
            let g = -w.gravity.y;
            match s.rules.iter_mut().find(|r| matches!(r, Rule::Gravity(_))) { Some(r) => *r = Rule::Gravity(g), None => s.rules.push(Rule::Gravity(g)) }
        }
        for e in &mut s.entities {
            let Entity::Body(b) = e else { continue };
            let Some(o) = self.objects.iter().find(|o| o.name == b.id) else { continue };
            let body = w.body(o.handle);
            let st = body.settings;
            b.settings = Some(lumen_core::spec::BodySwitches { simulate: st.simulate, gravity: st.gravity, drag: st.drag, damping: st.damping, rotation: st.rotation,
                gyroscopic: st.gyroscopic, external_forces: st.external_forces, collisions: st.collisions, electromagnetism: st.electromagnetism });
            if !b.fixed { b.restitution = Some(body.restitution); b.friction = Some(body.friction); b.charge = body.charge; }
        }
        s
    }

    /// A param already drives world gravity, so the World panel must not offer a second slider.
    fn gravity_is_a_param(&self) -> bool { self.spec.bindings.values().any(|p| p == "world.gravity") }

    fn save_session(&mut self) {
        let msg = match std::fs::write(&self.save_path, self.current_spec().to_ron()) {
            Ok(()) => tr!("saved", path = self.save_path.display()),
            Err(e) => tr!("save-failed", path = self.save_path.display(), error = e),
        };
        *self.status.lock().expect("status lock") = msg;
    }

    /// Write this session and its data as a `.lumen` bundle next to the save path, signed with the user's author key.
    fn export_bundle(&mut self) {
        let stem = self.save_path.file_name().map(|n| n.to_string_lossy().trim_end_matches(".ron").trim_end_matches(".session").to_string()).unwrap_or_default();
        let path = self.save_path.with_file_name(format!("{stem}.lumen"));
        let result = (|| -> Result<Option<String>, String> {
            let author = match &self.bundle_keys { Some(k) => Some(k.author_named(self.author_name.as_deref().unwrap_or_default())?), None => None };
            let spec = self.current_spec();
            let mut files = std::collections::BTreeMap::new();
            if let (Some(d), Some(t)) = (bundles::dataset_name(&spec), &self.table) { files.insert(d, bundles::csv(&t.columns, &t.rows)); }
            std::fs::write(&path, lumen_core::bundle::write(&spec, &files, author.as_ref())?).map_err(|e| e.to_string())?;
            Ok(author.map(|a| a.name))
        })();
        *self.status.lock().expect("status lock") = match result {
            Ok(Some(author)) => { self.author_name = Some(author.clone()); tr!("bundle-exported-signed", path = path.display(), author = author) }
            Ok(None) => tr!("bundle-exported", path = path.display()),
            Err(e) => tr!("bundle-export-failed", path = path.display(), error = e),
        };
    }

    /// Export the guided lesson as a narrated MP4 next to the save path, in the background; progress and the
    /// result appear in the status line.
    fn export_video(&mut self, ctx: &egui::Context) {
        if self.video_job.as_ref().is_some_and(|j| !j.is_finished()) { *self.status.lock().expect("status lock") = tr!("video-busy"); return; }
        let stem = self.save_path.file_name().map(|n| n.to_string_lossy().trim_end_matches(".ron").trim_end_matches(".session").to_string()).unwrap_or_default();
        let out = self.save_path.with_file_name(format!("{stem}.mp4"));
        let (spec, table, status, ctx, lang) = (self.current_spec(), self.table.clone(), self.status.clone(), ctx.clone(), language());
        self.video_job = Some(std::thread::spawn(move || {
            set_language(lang);
            let say = |m: String| { *status.lock().expect("status lock") = m; ctx.request_repaint(); };
            let r = video::export(spec, table, &out, &video::VideoOptions::default(), &|i, n| if i % 15 == 0 || i == n { say(tr!("video-progress", i = i, n = n)); });
            say(match r {
                Ok(r) if r.narrated => tr!("video-done", path = r.video.display(), seconds = format!("{:.0}", r.seconds)),
                Ok(r) => tr!("video-done-silent", path = r.video.display(), seconds = format!("{:.0}", r.seconds)),
                Err(e) => tr!("video-failed", path = out.display(), error = e),
            });
        }));
    }

    /// Restricted-mode notice for an open bundle, with a way to trust its author (the bundle then reopens fully).
    fn bundle_notice(&mut self, ui: &mut egui::Ui) {
        use lumen_core::bundle::Trust;
        let Some(trust) = self.trust.clone() else { return };
        let warn = |ui: &mut egui::Ui, text: String| { ui.label(egui::RichText::new(text).strong().color(ui.visuals().warn_fg_color)); };
        match trust {
            Trust::Trusted { author } => { ui.label(egui::RichText::new(tr!("bundle-trusted", author = author.as_str())).small()); }
            Trust::Unsigned => warn(ui, tr!("bundle-unsigned")),
            Trust::UnknownAuthor { author, key } => {
                warn(ui, tr!("bundle-unknown-author", author = author.as_str()));
                if let Some(keys) = &self.bundle_keys && ui.button(tr!("trust-author", author = author.as_str())).on_hover_text(tr!("trust-author-hint", key = &key[..16.min(key.len())])).clicked() {
                    match keys.trust(&author, &key) {
                        Ok(()) => if let Some(doc) = self.doc.as_ref().map(|d| d.path.clone()) { self.open(&doc, None); *self.status.lock().expect("status lock") = tr!("author-trusted", author = author.as_str()); },
                        Err(e) => *self.status.lock().expect("status lock") = tr!("trust-failed", error = e),
                    }
                }
            }
        }
        ui.separator();
    }

    /// Replace the Spec with an edited one (it must validate and build), keeping the file, display settings,
    /// camera and a table-backed landscape.
    fn apply_spec(&mut self, spec: Session) {
        let mut v = Viewer::new(spec, self.gpu);
        v.loader = self.loader.take();
        v.picker = self.picker.take();
        v.library = self.library.take();
        (v.bundle_keys, v.author_name, v.trust, v.touch_mode) = (self.bundle_keys.take(), self.author_name.take(), self.trust.take(), self.touch_mode);
        (v.text_size, v.high_contrast, v.reduced_motion, v.camera, v.battery, v.describe_open) = (self.text_size, self.high_contrast, self.reduced_motion, self.camera, self.battery, self.describe_open);
        if v.reduced_motion { v.paused = true; }
        if v.landscape.is_none() { (v.landscape, v.table) = (self.landscape.take(), self.table.take()); }
        v.save_path = std::mem::take(&mut self.save_path);
        v.doc = self.doc.take();
        v.status = self.status.clone();
        *v.status.lock().expect("status lock") = tr!("editor-applied");
        *self = v;
    }

    /// The scene in words, for screen readers (PRD-3 §7 Scene Description): what is shown, where things are and how
    /// they move, every readout, and the tools' readings. Covers every session type.
    pub fn scene_description(&self) -> Vec<String> {
        let mut out = vec![tr!("describe-title", title = self.spec.title.as_str(), kind = archetype_name(&self.spec.archetype))];
        if self.guided && let Some(st) = self.spec.steps.get(self.step) { out.push(tr!("describe-step", k = self.step + 1, n = self.spec.steps.len(), text = st.text.as_str())); }
        out.push(if self.paused { tr!("describe-paused", t = format!("{:.2}", self.sim_time)) } else { tr!("describe-running", t = format!("{:.2}", self.sim_time)) });
        let shown = self.objects.iter().enumerate().filter(|(_, o)| self.scene.world.body(o.handle).body_type == lumen_sim::BodyType::Dynamic);
        let dynamic: Vec<(usize, &Object)> = shown.collect();
        for (i, o) in dynamic.iter().take(12) {
            let b = self.scene.world.body(o.handle);
            let (p, v) = (b.transform.position, b.linear_velocity);
            let motion = if v.length() < 0.01 { tr!("describe-at-rest") } else if v.y > 0.05 { tr!("describe-rising", v = format!("{:.2}", v.length())) } else if v.y < -0.05 { tr!("describe-falling", v = format!("{:.2}", v.length())) } else { tr!("describe-moving", v = format!("{:.2}", v.length())) };
            let sel = if self.selected == Some(*i) { tr!("describe-selected") } else { String::new() };
            out.push(tr!("describe-body", name = o.name.as_str(), x = format!("{:.2}", p.x), y = format!("{:.2}", p.y), z = format!("{:.2}", p.z), motion = motion, sel = sel));
        }
        if dynamic.len() > 12 { out.push(tr!("describe-more", n = dynamic.len() - 12)); }
        for r in &self.spec.rules {
            let Rule::Rod { a, b, .. } = r else { continue };
            let pos = |id: &str| self.objects.iter().find(|o| o.name == id).map(|o| self.scene.world.body(o.handle).transform.position);
            if let (Some(pa), Some(pb)) = (pos(a), pos(b)) { let d = pb - pa; out.push(tr!("describe-rod", b = b.as_str(), a = a.as_str(), deg = format!("{:.1}", d.x.atan2(-d.y).to_degrees()))); }
        }
        for p in &self.scene.particles {
            let n = p.positions.len().max(1) as f64;
            out.push(tr!("describe-particles", n = p.positions.len(), h = format!("{:.2}", p.positions.iter().map(|q| q.y).sum::<f64>() / n)));
        }
        for w in &self.scene.waves { out.push(wave_readout(&w.setup)); }
        for e in &self.scene.equations {
            match &e.kind {
                RunKind::Ode(r) => {
                    out.push(r.names.iter().zip(&r.sources).map(|(n, s)| format!("d{n}/dt = {}", lumen_core::expr::speak_in(s, &i18n::math_words()))).collect::<Vec<_>>().join("; "));
                    out.push(r.names.iter().zip(e.state()).map(|(n, v)| format!("{n} = {v:.4}")).collect::<Vec<_>>().join(", "));
                    if let Some(why) = &r.stopped { out.push(why.clone()); }
                }
                RunKind::Diffusion(d) => out.push(tr!("describe-diffusion", peak = format!("{:.0}", 100.0 * d.solver.values().iter().copied().fold(0.0, f64::max) / d.peak0))),
            }
        }
        for m in &self.scene.models { out.extend(model_readout(m)); }
        if let Some(l) = &self.landscape { out.push(l.summary.clone()); out.push(tr!("describe-axes", x = l.axes[0].as_str(), y = l.axes[1].as_str(), z = l.axes[2].as_str())); }
        if dynamic.is_empty() && !self.map.nodes.is_empty() && self.plotting.is_none() {
            let eqs = self.map.nodes.iter().filter(|n| n.kind == "Equation").count();
            out.push(tr!("describe-map", n = self.map.nodes.len(), links = self.map.edges.len(), eqs = eqs));
            if let Some(i) = self.selected_node {
                let n = &self.map.nodes[i];
                // Equation labels are LaTeX: read them as words.
                let said = |l: &str| if l.contains('\\') { lumen_core::expr::speak_in(l, &i18n::math_words()) } else { l.to_string() };
                let linked: Vec<String> = self.map.edges.iter().filter_map(|&(a, b)| if a == i { Some(b) } else if b == i { Some(a) } else { None }).map(|k| said(&self.map.nodes[k].label)).take(8).collect();
                out.push(tr!("describe-map-selected", label = said(&n.label), kind = n.kind.as_str(), linked = linked.join(", ")));
            } else { out.push(tr!("describe-map-hint")); }
        }
        if let Some(r) = self.tools.reading() {
            out.push(match self.tools.measure { tools::Measure::Ruler => tr!("ruler-reading", d = format!("{r:.3}")), _ => tr!("protractor-reading", a = format!("{r:.1}")) });
        }
        if self.tools.stopwatch(self.sim_time) > 0.0 { out.push(tr!("stopwatch-reading", t = format!("{:.3}", self.tools.stopwatch(self.sim_time)))); }
        out.push(tr!("describe-grade", grade = match self.scene.grade { Grade::VerifiedEngineering => tr!("grade-verified"), Grade::SimplifiedPreview => tr!("grade-preview") }));
        let words = i18n::math_words();
        out.into_iter().map(|l| lumen_core::expr::speak_text_in(&l, &words)).collect() // `$...$` maths from documents (step text) in words
    }

    /// Save the learner's progress in the open document (furthest step, quizzes right) to the library.
    fn record_progress(&mut self) {
        let (Some(lib), Some(doc)) = (self.library.as_mut(), self.doc.as_ref()) else { return };
        let right = self.quiz.iter().filter(|q| q.result == Some(true)).count();
        let step = if self.spec.steps.is_empty() { 0 } else { self.step + 1 };
        if lib.record_progress(&doc.path, step, right) && let Err(e) = lib.save() { eprintln!("lumen-app: library: {e}"); }
    }

    /// The library: search documents opened before and reopen one, with progress shown.
    fn library_panel(&mut self, ui: &mut egui::Ui) {
        let Some(lib) = self.library.as_ref() else { return };
        let mut open = None;
        egui::CollapsingHeader::new(tr!("library-heading", n = lib.entries.len())).show(ui, |ui| {
            let l = ui.label(tr!("library-search"));
            ui.add(egui::TextEdit::singleline(&mut self.library_query).hint_text(tr!("library-search-hint"))).labelled_by(l.id);
            let hits = lib.search(&self.library_query);
            if hits.is_empty() { ui.label(tr!("library-none")); }
            for e in hits.iter().take(30) {
                let progress = if e.steps > 0 || e.quizzes > 0 { tr!("library-progress", step = e.step, steps = e.steps, right = e.quiz_right, quizzes = e.quizzes) } else { String::new() };
                let here = self.doc.as_ref().is_some_and(|d| d.path == e.path);
                let r = ui.add_enabled(!here, egui::Button::new(format!("{} · {} {progress}", e.title, archetype_name(&e.archetype)))).on_hover_text(e.path.display().to_string());
                if r.clicked() { open = Some(e.path.clone()); }
            }
        });
        if let Some(p) = open {
            if p.exists() { self.open(&p, None); } else { *self.status.lock().expect("status lock") = tr!("library-missing", path = p.display()); }
        }
    }

    /// "Check yourself": the Spec's quizzes, checked here; a predict-then-reveal practical restarts the run once the
    /// learner has written a prediction.
    fn quiz_panel(&mut self, ui: &mut egui::Ui) {
        if self.spec.quizzes.is_empty() { return; }
        if self.quiz.len() != self.spec.quizzes.len() { self.quiz = vec![QuizState::default(); self.spec.quizzes.len()]; }
        ui.separator();
        ui.heading(tr!("quiz-heading"));
        let mut reveal = false;
        for (i, (q, st)) in self.spec.quizzes.iter().zip(self.quiz.iter_mut()).enumerate() {
            ui.push_id(("quiz", i), |ui| match q {
                Quiz::MultipleChoice { question, options, answer } => {
                    ui.label(question);
                    for (k, o) in options.iter().enumerate() { if ui.radio_value(&mut st.choice, Some(k), o).changed() { st.result = None; } }
                    if ui.add_enabled(st.choice.is_some(), egui::Button::new(tr!("quiz-check"))).clicked() { st.result = Some(st.choice == Some(*answer)); }
                    match st.result {
                        Some(true) => { ui.colored_label(Color32::from_rgb(0, 158, 115), tr!("quiz-right")); }
                        Some(false) => { ui.colored_label(Color32::from_rgb(230, 159, 0), tr!("quiz-wrong")); }
                        None => {}
                    }
                }
                Quiz::Numeric { question, answer, tolerance } => {
                    ui.label(question);
                    ui.horizontal(|ui| {
                        let l = ui.label(tr!("quiz-your-answer"));
                        if ui.add(egui::TextEdit::singleline(&mut st.text).desired_width(90.0)).labelled_by(l.id).changed() { st.result = None; }
                        if ui.button(tr!("quiz-check")).clicked() { st.result = Some(st.text.trim().parse::<f64>().is_ok_and(|x| (x - answer).abs() <= *tolerance)); }
                    });
                    match st.result {
                        Some(true) => { ui.colored_label(Color32::from_rgb(0, 158, 115), tr!("quiz-right-value", answer = format!("{answer:.3}"))); }
                        Some(false) => { ui.colored_label(Color32::from_rgb(230, 159, 0), tr!("quiz-not-yet")); }
                        None => {}
                    }
                }
                Quiz::PredictOutcome { setup, observable } => {
                    ui.label(setup);
                    let l = ui.label(tr!("quiz-prediction"));
                    ui.add_enabled(!st.revealed, egui::TextEdit::multiline(&mut st.text).desired_rows(2).desired_width(f32::INFINITY)).labelled_by(l.id);
                    if !st.revealed && ui.add_enabled(!st.text.trim().is_empty(), egui::Button::new(tr!("quiz-reveal"))).clicked() { st.revealed = true; reveal = true; }
                    if st.revealed { ui.label(egui::RichText::new(tr!("quiz-watch", what = observable.as_str())).strong()); }
                }
            });
        }
        if reveal { self.reset_keeping_selection(); self.paused = false; }
        self.record_progress();
    }

    /// "Change X, watch Y" (PRD-3 §7): pick a slider and a quantity; Plot runs the session across the slider's range.
    /// The marker is the slider's current value; clicking the graph sets the slider (the link back to the scene).
    fn graph_panel(&mut self, ui: &mut egui::Ui) {
        let sliders: Vec<String> = self.spec.params.iter().filter(|p| matches!(p, Param::Slider { .. })).map(|p| p.name().to_string()).collect();
        let obs = sweep::observables(&self.scene);
        if sliders.is_empty() || obs.is_empty() { return; }
        egui::CollapsingHeader::new(tr!("graph-heading")).show(ui, |ui| {
            let g = &mut self.graph;
            if g.x.as_ref().is_none_or(|x| !sliders.contains(x)) { g.x = sliders.first().cloned(); }
            g.y = g.y.min(obs.len() - 1);
            ui.horizontal(|ui| {
                ui.label(tr!("graph-change"));
                egui::ComboBox::from_id_salt("graph_x").selected_text(g.x.clone().unwrap_or_default()).show_ui(ui, |ui| {
                    for s in &sliders { ui.selectable_value(&mut g.x, Some(s.clone()), s); }
                });
            });
            ui.horizontal(|ui| {
                ui.label(tr!("graph-watch"));
                egui::ComboBox::from_id_salt("graph_y").selected_text(obs[g.y].name()).show_ui(ui, |ui| {
                    for (i, o) in obs.iter().enumerate() { ui.selectable_value(&mut g.y, i, o.name()); }
                });
            });
            let x = g.x.clone().expect("set above");
            if ui.button(tr!("graph-plot")).clicked() {
                g.points = sweep::sweep(&self.spec, &self.params, &x, &obs[g.y]);
                g.plotted = Some((x.clone(), obs[g.y].name()));
            }
        });
        let Some((x, y)) = self.graph.plotted.clone() else { return };
        if self.graph.points.len() < 2 { ui.label(tr!("graph-nothing")); return; }
        let pts = self.graph.points.clone();
        let (xlo, xhi) = (pts[0].0, pts[pts.len() - 1].0);
        let (ylo, yhi) = pts.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
        let (yl, yh) = if yhi - ylo < 1e-12 { (ylo - 1.0, yhi + 1.0) } else { (ylo, yhi) };
        let (response, painter) = ui.allocate_painter(egui::vec2(ui.available_width().min(320.0), 170.0), Sense::click());
        let r = response.rect.shrink2(egui::vec2(8.0, 14.0));
        let at = |(px, py): (f64, f64)| egui::pos2(r.left() + ((px - xlo) / (xhi - xlo).max(1e-12)) as f32 * r.width(), r.bottom() - ((py - yl) / (yh - yl)) as f32 * r.height());
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_gray(90)), egui::StrokeKind::Inside);
        painter.add(egui::Shape::line(pts.iter().map(|p| at(*p)).collect(), Stroke::new(2.0, PLOT_COLORS[0])));
        for p in &pts { painter.circle_filled(at(*p), 2.5, PLOT_COLORS[0]); }
        if let Some(ParamValue::Number(cur)) = self.params.get(&x) {
            let px = at((*cur, yl)).x;
            painter.line_segment([egui::pos2(px, r.top()), egui::pos2(px, r.bottom())], Stroke::new(1.0, Color32::from_rgb(255, 230, 80)));
        }
        let font = egui::FontId::proportional(11.0);
        painter.text(egui::pos2(r.left(), r.bottom() + 2.0), egui::Align2::LEFT_TOP, format!("{x}: {xlo:.3} … {xhi:.3}"), font.clone(), Color32::from_gray(200));
        painter.text(egui::pos2(r.left(), r.top() - 2.0), egui::Align2::LEFT_BOTTOM, format!("{y}: {yl:.3} … {yh:.3}"), font, Color32::from_gray(200));
        if response.clicked() && let Some(p) = response.interact_pointer_pos() {
            let v = xlo + ((p.x - r.left()) / r.width()).clamp(0.0, 1.0) as f64 * (xhi - xlo);
            let _ = self.set_param(&x, ParamValue::Number(v), true);
        }
        response.on_hover_text(tr!("graph-hint"));
    }

    /// Open the editor; for a document, with its extracted graph and saved corrections (the Source tab).
    fn open_editor(&mut self) {
        let mut ed = editor::Editor::new(self.current_spec());
        if let Some(OpenDoc { path, graph: Some(g), .. }) = &self.doc {
            let saved = lumen_ingest::load_corrections(path).unwrap_or_else(|e| { eprintln!("lumen-app: {e}"); Vec::new() });
            ed.set_source(g.clone(), saved);
        }
        self.editor = Some(ed);
    }

    /// Run the editor window for this frame.
    fn editor_ui(&mut self, ctx: &egui::Context) {
        let Some(mut ed) = self.editor.take() else { return };
        let action = ed.ui(ctx);
        if matches!(action, editor::Action::Apply | editor::Action::ApplyAndSave) && ed.is_valid() {
            self.apply_spec(ed.draft().clone());
            if action == editor::Action::ApplyAndSave { self.save_session(); }
        }
        if action == editor::Action::SaveCorrections && let Some(doc) = &self.doc {
            // Saved beside the document, then the document is opened again: re-ingest applies them.
            let (path, archetype) = (doc.path.clone(), doc.archetype.clone());
            match lumen_ingest::save_corrections(&path, ed.corrections()) {
                Ok(()) => { self.open(&path, Some(&archetype).filter(|a| !a.is_empty()).map(String::as_str)); return; }
                Err(e) => *self.status.lock().expect("status lock") = tr!("corrections-save-failed", error = e),
            }
        }
        if action != editor::Action::Close { self.editor = Some(ed); }
    }

    /// Open… / Cmd+O: the app's file dialog, then the loader.
    fn pick_and_open(&mut self) {
        if let Some(path) = self.picker.as_ref().and_then(|p| p()) { self.open(&path, None); }
    }

    /// Save the 3D view as a PNG next to the session file (PRD §6.3.5).
    fn screenshot(&self, ctx: &egui::Context) {
        let dir = self.save_path.parent().map(|d| d.to_path_buf()).unwrap_or_default();
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let path = dir.join(format!("lumen-screenshot-{secs}.png"));
        let (rect, ppp, status) = (self.view_rect, ctx.pixels_per_point(), self.status.clone());
        ctx.request_screenshot(move |image| {
            let msg = match write_png(&path, &image.region(&rect, Some(ppp))) {
                Ok(()) => tr!("screenshot-saved", path = path.display()),
                Err(e) => tr!("screenshot-failed", error = e),
            };
            *status.lock().expect("status lock") = msg;
        });
        ctx.request_repaint();
    }

    /// Show a guided step: apply its param values, rebuild, and select what it highlights.
    fn go_to_step(&mut self, k: usize) {
        self.step = k;
        self.record_progress();
        let st = self.spec.steps[k].clone();
        for (name, v) in st.set_params { self.params.insert(name, ParamValue::Number(v)); }
        if let Some(c) = st.camera {
            self.camera = Camera { yaw: c.yaw_deg.to_radians() as f32, pitch: (c.pitch_deg.to_radians() as f32).clamp(0.05, 1.5),
                distance: (c.distance as f32).clamp(3.0, 60.0), target: Vec3::new(c.target[0], c.target[1], c.target[2]), fov_y: self.camera.fov_y };
        }
        if !self.map.nodes.is_empty() && self.objects.is_empty() {
            // Frame the whole map, however large it grew.
            self.camera.target = Vec3::ZERO;
            self.camera.distance = (self.map.radius * 3.0).clamp(8.0, 60.0) as f32;
        }
        self.reset();
        self.selected = st.highlight.as_ref().and_then(|h| self.objects.iter().position(|o| &o.name == h));
        self.selected_node = st.highlight.as_ref().and_then(|h| self.map.nodes.iter().position(|n| &n.id == h));
    }

    /// Add `n` objects in a grid above the floor and start timing frames.
    pub fn start_bench(&mut self, n: usize) {
        let side = (n as f64).cbrt().ceil() as usize;
        for k in 0..n {
            let (x, y, z) = (k % side, k / (side * side), (k / side) % side);
            let p = at(-0.4 * side as f64 + 0.8 * x as f64, 6.0 + 0.8 * y as f64, -0.4 * side as f64 + 0.8 * z as f64);
            let body = if k % 2 == 0 { RigidBody::with_shape(p, 1.0, Shape::Sphere { radius: 0.3 }) }
                else { RigidBody::with_shape(p, 1.0, Shape::Cuboid { half_extents: Vec3::new(0.3, 0.3, 0.3) }) };
            self.add(body, &format!("Bench {k}"), Color32::from_rgb(120 + (k * 37 % 120) as u8, 140, 200 - (k * 53 % 120) as u8));
        }
        self.camera.distance = 30.0;
        self.bench = Some(Bench { objects: n, last: None, frames: Vec::new(), physics: Vec::new() });
    }

    /// Nearest object hit by a screen ray (bounding-sphere test).
    fn pick(&self, s: Pos2, rect: Rect) -> Option<usize> {
        let (o, d) = self.camera.ray(s, rect);
        self.objects.iter().enumerate().filter(|(_, ob)| self.scene.world.body(ob.handle).body_type == BodyType::Dynamic).filter_map(|(i, ob)| {
            let b = self.scene.world.body(ob.handle);
            let radius = bounding_radius(b.shape?);
            let c = b.transform.position - o;
            let t = c.dot(d);
            let miss2 = c.dot(c) - t * t;
            (t > 0.0 && miss2 <= radius * radius).then_some((i, t))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    /// Nearest Concept Map node under a screen position.
    fn pick_node(&self, s: Pos2, rect: Rect) -> Option<usize> {
        if self.plotting.is_some() { return None; } // the map is hidden behind a plot
        let (o, d) = self.camera.ray(s, rect);
        self.map.nodes.iter().enumerate().filter_map(|(i, n)| {
            let c = n.pos - o;
            let t = c.dot(d);
            (t > 0.0 && c.dot(c) - t * t <= node_radius(&n.kind).powi(2) * 1.5).then_some((i, t))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    fn view(&mut self, ui: &mut egui::Ui) {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        self.view_rect = rect;
        painter.rect_filled(rect, 0.0, Color32::from_rgb(28, 32, 40));

        // Camera: drag on empty space (or right-drag anywhere) orbits; scroll zooms.
        // A drag is only recognised after the pointer has moved a little, so pick where the press began.
        let (pressed_at, shift) = ui.ctx().input(|i| (i.pointer.press_origin(), i.modifiers.shift));
        // Touch screens (PRD-3 §8): one finger is the pointer (orbit, drag, throw, tap); two or more fingers pan, or
        // over the selected object change its parameter, as two-finger scrolling does on a trackpad; a pinch zooms
        // (zoom_delta, below). A second finger cancels a throw in progress.
        let multi = ui.ctx().input(|i| i.multi_touch()).filter(|_| response.contains_pointer() || response.dragged());
        if multi.is_some() { self.throw_drag = None; }
        let on_object = pressed_at.and_then(|p| self.pick(p, rect)).filter(|_| !shift);
        if response.drag_started_by(egui::PointerButton::Primary) && multi.is_none() {
            if on_object.is_some() { self.selected = on_object; }
            match on_object {
                // Spec `Drag(id)` objects follow the pointer; others are thrown (`DragToThrow`, sandbox).
                Some(i) if self.spec.interactions.iter().any(|x| matches!(x, Interaction::Drag(id) if *id == self.objects[i].name)) => {
                    let p = self.scene.world.body(self.objects[i].handle).transform.position;
                    let (_, _, f) = self.camera.basis();
                    let (o, d) = self.camera.ray(pressed_at.expect("pressed"), rect);
                    let depth = (p - o).dot(f);
                    let hit = o + d * (depth / d.dot(f));
                    self.grab = Some(Grab { object: i, depth, offset: p - hit, last: p, velocity: Vec3::ZERO });
                }
                Some(_) => self.throw_drag = Some(egui::Vec2::ZERO),
                None => {}
            }
        }
        let pan = |cam: &mut Camera, d: egui::Vec2| {
            let (r, u, _) = cam.basis();
            let k = cam.distance as f64 * 0.0015;
            cam.target = cam.target - r * (d.x as f64 * k) + u * (d.y as f64 * k);
        };
        if let Some(g) = self.grab.as_mut() {
            if let Some(s) = response.interact_pointer_pos() {
                let (_, _, f) = self.camera.basis();
                let (o, d) = self.camera.ray(s, rect);
                let target = o + d * (g.depth / d.dot(f)) + g.offset;
                let dt = ui.ctx().input(|i| i.stable_dt).max(1e-3) as f64;
                // Held still, the speed fades; moving, it follows the pointer.
                g.velocity = if (target - g.last).length() > 1e-9 { (target - g.last) * (1.0 / dt) } else { g.velocity * 0.5 };
                g.last = target;
                let b = self.scene.world.body_mut(self.objects[g.object].handle);
                b.teleport(Transform { position: target, orientation: b.transform.orientation });
                b.linear_velocity = Vec3::ZERO;
                b.angular_velocity = Vec3::ZERO;
            }
        } else if let Some(acc) = self.throw_drag.as_mut() { *acc += response.drag_delta(); }
        else if let Some(t) = multi {
            // Decided once, where the gesture began: the fingers travel, and the view may move under them.
            let target = match self.touch_target { Some((start, k)) if start == t.start_time => k, _ => {
                let k = self.selected.filter(|&i| self.pick(t.start_pos, rect) == Some(i)).and_then(|i| self.param_for(i));
                self.touch_target = Some((t.start_time, k));
                k
            } };
            match target {
                Some(k) => {
                    self.scroll_acc += t.translation_delta.y;
                    let steps = (self.scroll_acc / 40.0).trunc();
                    if steps != 0.0 { self.scroll_acc -= steps * 40.0; self.nudge_param(k, steps as f64); }
                }
                None => pan(&mut self.camera, t.translation_delta),
            }
        }
        else if response.dragged_by(egui::PointerButton::Secondary) || response.dragged_by(egui::PointerButton::Middle) || (response.dragged() && shift) {
            pan(&mut self.camera, response.drag_delta());
        } else if response.dragged() {
            let d = response.drag_delta();
            self.camera.yaw -= d.x * 0.008;
            self.camera.pitch = (self.camera.pitch + d.y * 0.008).clamp(0.05, 1.5);
        }
        if response.drag_stopped() {
            if let Some(g) = self.grab.take() {
                // Let go with the speed it was moving at (capped), so a dragged pendulum swings on.
                let v = g.velocity;
                self.scene.world.body_mut(self.objects[g.object].handle).linear_velocity = if v.length() > 20.0 { v * (20.0 / v.length()) } else { v };
            }
            if let (Some(drag), Some(i)) = (self.throw_drag.take(), self.selected) { self.throw(i, drag); }
        }
        if response.clicked() && self.tools.measure != tools::Measure::Off {
            // Measuring: a click places a point on the object under it, or on the floor.
            if let Some(at) = response.interact_pointer_pos() {
                let p = match self.pick(at, rect) {
                    Some(i) => Some(self.scene.world.body(self.objects[i].handle).transform.position),
                    None => { let (o, d) = self.camera.ray(at, rect); tools::on_floor(o, d) }
                };
                if let Some(p) = p { self.tools.add_point(p); }
            }
        } else if response.clicked() {
            let at = response.interact_pointer_pos();
            self.pinned_point = at.and_then(|p| self.pick_point(p, rect)).map(|pt| (pt.pos, pt.info.clone()));
            self.selected = at.and_then(|p| self.pick(p, rect));
            self.selected_node = if self.selected.is_some() { None } else { at.and_then(|p| self.pick_node(p, rect)) };
            self.clicked = self.selection_id();
            if let Some(id) = &self.clicked { self.events.push(ViewerEvent::Selected { id: id.clone() }); }
        }
        if response.hovered() {
            // Pinch (or Ctrl/Cmd+scroll) zooms; a mouse wheel zooms; two fingers on a trackpad pan;
            // scrolling over the selected object changes its parameter (PRD §6.3.2).
            let (events, zoom) = ui.ctx().input(|i| (i.events.clone(), i.zoom_delta()));
            if zoom != 1.0 { self.camera.distance = (self.camera.distance / zoom).clamp(3.0, 60.0); }
            let over_selected = self.selected.filter(|&i| response.hover_pos().and_then(|p| self.pick(p, rect)) == Some(i));
            for e in events {
                let egui::Event::MouseWheel { unit, delta, source, modifiers, .. } = e else { continue };
                if modifiers.ctrl || modifiers.command { continue; } // already counted in zoom_delta
                let px = match unit { egui::MouseWheelUnit::Point => delta, egui::MouseWheelUnit::Line => delta * 40.0, egui::MouseWheelUnit::Page => delta * 400.0 };
                if let Some(k) = over_selected.and_then(|i| self.param_for(i)) {
                    self.scroll_acc += px.y;
                    let steps = (self.scroll_acc / 40.0).trunc();
                    if steps != 0.0 { self.scroll_acc -= steps * 40.0; self.nudge_param(k, steps as f64); }
                    continue;
                }
                let finger = matches!(source, egui::MouseWheelSource::Trackpad | egui::MouseWheelSource::Momentum)
                    || (source == egui::MouseWheelSource::Unknown && unit == egui::MouseWheelUnit::Point);
                if finger { pan(&mut self.camera, px); }
                else { self.camera.distance = (self.camera.distance * (1.0 - px.y * 0.002)).clamp(3.0, 60.0); }
            }
        }

        let items = self.drawables();
        if self.gpu {
            painter.add(egui::Shape::Callback(eframe::egui_wgpu::Callback::new_paint_callback(rect, lumen_render::gpu_frame(&self.camera, rect, &items))));
        } else {
            lumen_render::draw_cpu(&painter, &self.camera, rect, &items);
        }
        // Map labels over the 3D view: all of them for small maps; otherwise the best-connected concepts,
        // plus the selected and hovered nodes.
        let hovered = response.hover_pos().and_then(|p| self.pick_node(p, rect)).filter(|_| self.plotting.is_none());
        let mut shown: Vec<usize> = if self.plotting.is_some() { Vec::new() } else { (0..self.map.nodes.len()).collect() };
        if shown.len() > 30 {
            shown.retain(|&i| self.map.nodes[i].kind == "Concept");
            shown.sort_by_key(|&i| std::cmp::Reverse(self.map.nodes[i].degree));
            shown.truncate(25);
        }
        shown.extend(self.selected_node.into_iter().chain(hovered).filter(|i| !shown.contains(i)).collect::<Vec<_>>());
        for i in shown {
            let n = &self.map.nodes[i];
            let chosen = self.selected_node == Some(i) || hovered == Some(i);
            if let Some((at, _)) = self.camera.project(n.pos, rect) {
                let color = if chosen { Color32::YELLOW } else { Color32::from_gray(225) };
                painter.text(at + egui::vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, &n.label, egui::FontId::proportional(if chosen { 15.0 } else { 12.0 }), color);
            }
        }
        for w in &self.scene.waves {
            if let WaveSetup::Refraction { n1, n2, angle_deg } = w.setup {
                let (inc, out) = refraction_rays(n1, n2, angle_deg);
                let font = egui::FontId::proportional(14.0);
                if let Some((at, _)) = self.camera.project(-inc * 2.0, rect) { painter.text(at, egui::Align2::RIGHT_CENTER, format!("θ1 = {angle_deg:.0}°  (n = {n1:.2})"), font.clone(), Color32::WHITE); }
                if let Some((at, _)) = self.camera.project(out.0 * 2.0, rect) {
                    let t = if out.1 { tr!("total-internal-reflection") } else { format!("θ2 = {:.1}°  (n = {n2:.2})", (-out.0.y).acos().to_degrees()) };
                    painter.text(at, egui::Align2::LEFT_CENTER, t, font, Color32::WHITE);
                }
            }
        }
        for e in &self.scene.equations {
            let RunKind::Ode(r) = &e.kind else { continue };
            let scales = ode_scales(r);
            for (k, (name, v)) in r.names.iter().zip(e.state()).enumerate().take(PLOT_COLORS.len()) {
                if let Some((at, _)) = self.camera.project(Vec3::new(5.3, 2.5 + 1.8 * v / scales[k], 0.0), rect) {
                    painter.text(at, egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(14.0), PLOT_COLORS[k]);
                }
            }
            if let Some((at, _)) = self.camera.project(Vec3::new(-5.0, 4.9, 0.0), rect) {
                painter.text(at, egui::Align2::LEFT_BOTTOM, tr!("equation-time", t = format!("{:.2}", r.t)), egui::FontId::proportional(13.0), Color32::from_gray(220));
            }
        }
        if let (Some(r), Some(p)) = (self.tools.reading(), self.tools.points.last()) && let Some((at, _)) = self.camera.project(*p, rect) {
            let text = match self.tools.measure { tools::Measure::Ruler => tr!("ruler-reading", d = format!("{r:.3}")), _ => tr!("protractor-reading", a = format!("{r:.1}")) };
            painter.text(at + egui::vec2(12.0, -12.0), egui::Align2::LEFT_BOTTOM, text, egui::FontId::proportional(15.0), Color32::from_rgb(255, 230, 80));
        }
        for m in &self.scene.models {
            let names: Vec<String> = match &m.kind {
                ModelKind::Circuit { .. } => vec![tr!("model-capacitor-voltage"), tr!("model-current")],
                ModelKind::Reaction { species, .. } => species.clone(),
                _ => continue,
            };
            for (k, name) in names.iter().enumerate().take(PLOT_COLORS.len()) {
                if let Some((at, _)) = self.camera.project(Vec3::new(5.3, 4.4 - 0.45 * k as f64, 0.0), rect) {
                    painter.text(at, egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(14.0), PLOT_COLORS[k]);
                }
            }
        }
        if let Some(l) = &self.landscape {
            let font = egui::FontId::proportional(13.0);
            let (lo, hi) = if l.surface { (Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, 4.0, 4.0)) } else { (Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, 6.0, 4.0)) };
            for (k, end) in [Vec3::new(hi.x, lo.y, lo.z), Vec3::new(lo.x, hi.y, lo.z), Vec3::new(lo.x, lo.y, hi.z)].into_iter().enumerate() {
                if let Some((at, _)) = self.camera.project(end, rect) { painter.text(at, egui::Align2::LEFT_CENTER, &l.axes[k], font.clone(), Color32::from_gray(220)); }
            }
            if let Some(p) = response.hover_pos() && let Some(pt) = self.pick_point(p, rect) {
                painter.text(p + egui::vec2(14.0, -14.0), egui::Align2::LEFT_BOTTOM, &pt.info, font, Color32::YELLOW);
            } else if let Some((pos, info)) = &self.pinned_point && let Some((at, _)) = self.camera.project(*pos, rect) {
                painter.circle_stroke(at, 7.0, Stroke::new(2.0, Color32::YELLOW));
                painter.text(at + egui::vec2(14.0, -14.0), egui::Align2::LEFT_BOTTOM, info, font, Color32::YELLOW);
            }
        }
        if let Some(drag) = self.throw_drag && let Some(start) = response.interact_pointer_pos() {
            painter.arrow(start - drag, drag, Stroke::new(2.0, Color32::YELLOW));
        }
        if let (Some(aim), Some(i)) = (self.key_throw, self.selected)
            && let Some((at, _)) = self.camera.project(self.scene.world.body(self.objects[i].handle).transform.position, rect) {
            painter.arrow(at, aim, Stroke::new(2.0, Color32::YELLOW));
        }
    }

    /// Throw (PRD DragToThrow): impulse along a screen-space vector in the camera plane, plus a little lift.
    fn throw(&mut self, i: usize, drag: egui::Vec2) {
        let (r, u, _) = self.camera.basis();
        let b = self.scene.world.body_mut(self.objects[i].handle);
        let dir = r * drag.x as f64 - u * drag.y as f64 + Vec3::new(0.0, 0.3 * drag.length() as f64, 0.0);
        let p = b.transform.position;
        let m = b.mass();
        b.apply_impulse_at_point(dir * (0.02 * m), p);
    }

    /// Keyboard equivalents for every mouse action (PRD §6.6). Handled keys are consumed before the
    /// panels are drawn, so they don't also move egui's widget focus or press a focused button.
    fn keyboard(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        // F6 moves the keyboard between the 3D view and the side panel, where Tab, arrows, Space and Enter
        // work egui's own widgets (sliders, buttons, switches). F6 or Esc comes back.
        let leave = |ctx: &egui::Context| ctx.memory_mut(|m| if let Some(id) = m.focused() { m.surrender_focus(id) });
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F6)) {
            self.keys_in_panel = !self.keys_in_panel;
            if self.keys_in_panel { ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::Next)); } else { leave(ctx); }
        }
        if self.keys_in_panel {
            if ctx.input(|i| i.key_pressed(Key::Escape)) { self.keys_in_panel = false; leave(ctx); }
            return;
        }
        if ctx.text_edit_focused() { return; } // typing into a field (e.g. a slider's number)
        // The viewer owns Tab and the arrows (PRD §6.6); drop egui's widget focus so they don't also hop
        // between widgets. Screen readers still reach every widget through AccessKit actions.
        ctx.memory_mut(|m| if let Some(id) = m.focused() { m.surrender_focus(id) });
        let shift = ctx.input(|i| i.modifiers.shift);
        let pressed = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let (tab, esc, enter, t, space, r) = (pressed(Key::Tab), pressed(Key::Escape), pressed(Key::Enter), pressed(Key::T), pressed(Key::Space), pressed(Key::R));
        let (left, right, up, down) = (pressed(Key::ArrowLeft), pressed(Key::ArrowRight), pressed(Key::ArrowUp), pressed(Key::ArrowDown));
        let (pgup, pgdn, open, close, p, n, b) = (pressed(Key::PageUp), pressed(Key::PageDown), pressed(Key::OpenBracket), pressed(Key::CloseBracket), pressed(Key::P), pressed(Key::N), pressed(Key::B));
        let (plus, minus) = (pressed(Key::Plus) || pressed(Key::Equals), pressed(Key::Minus));
        let (back, forward) = (pressed(Key::Comma), pressed(Key::Period));
        // W starts and stops the stopwatch; K places a measuring point at the selected object (or the view's centre).
        if pressed(Key::W) { self.tools.toggle_stopwatch(self.sim_time); }
        if pressed(Key::D) { self.describe_open = !self.describe_open; }
        if pressed(Key::K) && self.tools.measure != tools::Measure::Off {
            let p = self.selected.map_or(self.camera.target, |i| self.scene.world.body(self.objects[i].handle).transform.position);
            self.tools.add_point(p);
        }
        // , and . step through the timeline (pausing), like a video player.
        if (back || forward) && self.history.len() > 1 {
            let cur = self.cursor.unwrap_or(self.history.len() - 1);
            let k = if back { cur.saturating_sub(1) } else { (cur + 1).min(self.history.len() - 1) };
            self.paused = true;
            self.rewind(k);
        }

        if space { self.paused = !self.paused; }
        if r { self.reset(); }
        if esc { self.selected = None; self.selected_node = None; self.key_throw = None; }
        if plus { self.camera.distance = (self.camera.distance * 0.9).max(3.0); }
        if minus { self.camera.distance = (self.camera.distance * 1.1).min(60.0); }
        if self.guided && !self.spec.steps.is_empty() {
            if n && self.step + 1 < self.spec.steps.len() { self.go_to_step(self.step + 1); }
            if b && self.step > 0 { self.go_to_step(self.step - 1); }
        }
        if tab {
            // Cycle movable objects, or map nodes when there are none.
            let movable: Vec<usize> = (0..self.objects.len()).filter(|&i| self.scene.world.body(self.objects[i].handle).body_type == BodyType::Dynamic).collect();
            let step = |cur: Option<usize>, list: &[usize]| -> Option<usize> {
                if list.is_empty() { return None; }
                let pos = cur.and_then(|c| list.iter().position(|&x| x == c));
                Some(list[match (pos, shift) { (None, false) => 0, (None, true) => list.len() - 1, (Some(k), false) => (k + 1) % list.len(), (Some(k), true) => (k + list.len() - 1) % list.len() }])
            };
            if !movable.is_empty() { self.selected = step(self.selected, &movable); self.selected_node = None; }
            else { let all: Vec<usize> = (0..self.map.nodes.len()).collect(); self.selected_node = step(self.selected_node, &all); }
            self.clicked = self.selection_id(); // selecting by keyboard counts as a click
            if let Some(id) = &self.clicked { self.events.push(ViewerEvent::Selected { id: id.clone() }); }
            self.key_throw = None;
        }
        if t && self.selected.is_some() { self.key_throw = if self.key_throw.is_some() { None } else { Some(egui::Vec2::ZERO) }; }
        let (dx, dy) = ((right as i32 - left as i32) as f32, (down as i32 - up as i32) as f32);
        if shift && (dx != 0.0 || dy != 0.0) {
            // Shift+arrows pan the camera, whatever is selected.
            let (r, u, _) = self.camera.basis();
            let k = self.camera.distance as f64 * 0.05;
            self.camera.target = self.camera.target + r * (dx as f64 * k) - u * (dy as f64 * k);
            return;
        }
        match (self.selected, self.key_throw.as_mut()) {
            (Some(_), Some(aim)) => *aim += egui::vec2(dx, dy) * 20.0, // aim the throw
            (Some(i), None) => {
                // Move the selected object (world x/z with arrows, y with PageUp/PageDown).
                let d = Vec3::new(dx as f64, (pgup as i32 - pgdn as i32) as f64, dy as f64) * 0.25;
                if d.length() > 0.0 {
                    let body = self.scene.world.body_mut(self.objects[i].handle);
                    body.teleport(Transform { position: body.transform.position + d, orientation: body.transform.orientation });
                    body.linear_velocity = Vec3::ZERO;
                    body.angular_velocity = Vec3::ZERO;
                }
            }
            (None, _) => {
                self.camera.yaw -= dx * 0.1;
                self.camera.pitch = (self.camera.pitch - dy * 0.08).clamp(0.05, 1.5);
                if pgup { self.camera.distance = (self.camera.distance * 0.9).max(3.0); }
                if pgdn { self.camera.distance = (self.camera.distance * 1.1).min(60.0); }
            }
        }
        if enter && let (Some(aim), Some(i)) = (self.key_throw.take(), self.selected) { self.throw(i, aim); }
        // Parameters: P picks one, [ and ] change it by a step.
        let sliders: Vec<usize> = (0..self.spec.params.len()).filter(|&k| matches!(self.spec.params[k], Param::Slider { .. })).collect();
        if !sliders.is_empty() {
            if p { self.focused_param = sliders[(sliders.iter().position(|&k| k == self.focused_param).map_or(0, |x| x + 1)) % sliders.len()]; }
            if !sliders.contains(&self.focused_param) { self.focused_param = sliders[0]; }
            if open || close { self.nudge_param(self.focused_param, if close { 1.0 } else { -1.0 }); }
        }
    }

    /// What lumen-render should draw this frame.
    pub fn drawables(&self) -> Vec<Drawable> {
        let show_map = self.plotting.is_none(); // a plotted equation replaces the map
        let mut out: Vec<Drawable> = self.map.edges.iter().filter(|_| show_map).map(|&(a, b)| {
            let (pa, pb) = (self.map.nodes[a].pos, self.map.nodes[b].pos);
            let d = pb - pa;
            Drawable { shape: Shape::Capsule { half_height: d.length() / 2.0, radius: 0.025 },
                transform: Transform { position: (pa + pb) * 0.5, orientation: rotation_from_y(d) }, color: Color32::from_gray(120), fixed: true, selected: false }
        }).collect();
        out.extend(self.map.nodes.iter().enumerate().filter(|_| show_map).map(|(i, n)| Drawable {
            shape: Shape::Sphere { radius: node_radius(&n.kind) }, transform: at(n.pos.x, n.pos.y, n.pos.z),
            color: map::color(&n.kind), fixed: true, selected: self.selected_node == Some(i),
        }));
        for w in &self.scene.waves { out.extend(wave_drawables(w)); }
        for e in &self.scene.equations { out.extend(equation_drawables(e)); }
        // Charged bodies leave a trail (the last 3 s of the timeline), so circular and drifting orbits show.
        let charged: Vec<usize> = self.objects.iter().enumerate().filter(|(_, o)| self.scene.world.body(o.handle).charge != 0.0).map(|(i, _)| i).collect();
        if !charged.is_empty() {
            let since = self.sim_time - 3.0;
            let recent: Vec<&Snapshot> = self.history.iter().filter(|s| s.time >= since && s.time <= self.sim_time).collect();
            let stride = (recent.len() / 120).max(1);
            for &i in &charged {
                let pts: Vec<Vec3> = recent.iter().step_by(stride).filter_map(|s| s.bodies.get(i).map(|b| b.0.position)).collect();
                for pair in pts.windows(2) { out.push(segment(pair[0], pair[1], 0.02, Color32::from_rgba_unmultiplied(240, 220, 90, 255))); }
            }
        }
        for m in &self.scene.models { out.extend(model_drawables(m)); }
        let tool_color = Color32::from_rgb(255, 230, 80);
        for p in &self.tools.points { out.push(ball(*p, 0.07, tool_color)); }
        match (self.tools.measure, self.tools.points.as_slice()) {
            (tools::Measure::Ruler, [a, b]) => out.push(segment(*a, *b, 0.02, tool_color)),
            (tools::Measure::Protractor, [v, rest @ ..]) => for p in rest { out.push(segment(*v, *p, 0.02, tool_color)); },
            _ => {}
        }
        for r in &self.spec.rules {
            let Rule::Rod { a, b, .. } = r else { continue };
            let pos = |id: &str| self.objects.iter().find(|o| o.name == id).map(|o| self.scene.world.interpolated_transform(o.handle, self.alpha).position);
            if let (Some(pa), Some(pb)) = (pos(a), pos(b)) { out.push(segment(pa, pb, 0.015, Color32::from_gray(200))); }
        }
        for p in &self.scene.particles {
            let r = if p.positions.len() > 2000 { 0.03 } else { 0.05 };
            out.extend(p.positions.iter().map(|x| ball(*x, r, Color32::from_rgb(86, 180, 233))));
        }
        if let Some(l) = &self.landscape {
            let (lo, hi) = (Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, if l.surface { 4.0 } else { 6.0 }, 4.0));
            for end in [Vec3::new(hi.x, lo.y, lo.z), Vec3::new(lo.x, hi.y, lo.z), Vec3::new(lo.x, lo.y, hi.z)] { out.push(segment(lo, end, 0.02, Color32::from_gray(170))); }
            let r = if l.points.len() < 200 { 0.15 } else { 0.08 }; // few rows: bigger points, easier to hover
            out.extend(l.points.iter().map(|p| if l.surface { slab(p.pos, Vec3::new(0.1, 0.04, 0.1), p.color) } else { ball(p.pos, r, p.color) }));
        }
        out.extend(self.objects.iter().enumerate().map(|(i, o)| {
            let b = self.scene.world.body(o.handle);
            Drawable {
                shape: b.shape.expect("Spec bodies always have shapes"),
                transform: self.scene.world.interpolated_transform(o.handle, self.alpha),
                color: if b.settings.simulate { o.color } else { Color32::from_gray(150) },
                fixed: b.body_type == BodyType::Static,
                selected: self.selected == Some(i),
            }
        }));
        out
    }

    fn panel(&mut self, ui: &mut egui::Ui) {
        if self.loader.is_some() {
            ui.horizontal(|ui| {
                if ui.button(tr!("open-button")).on_hover_text(tr!("open-hint")).clicked() { self.pick_and_open(); }
                if let Some(d) = &self.doc { ui.label(egui::RichText::new(d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).small().weak()); }
            });
        }
        // The selector was unsure: offer its top archetypes (PRD §6.2.2).
        // Clone only the small fields (not the graph): this runs every frame.
        if let Some((path, offer, shown)) = self.doc.as_ref().map(|d| (d.path.clone(), d.offer.clone(), d.archetype.clone())) && !offer.is_empty() {
            ui.label(egui::RichText::new(tr!("offer-heading")).strong());
            ui.horizontal_wrapped(|ui| {
                for (arch, score) in offer.iter().map(|(a, s)| (a.as_str(), Some(*s))).chain([("concept_map", None)]) {
                    let name = archetype_name(arch);
                    let text = match score { Some(s) => format!("{name} ({s:.2})"), None => name };
                    if ui.selectable_label(shown == arch, text).clicked() && shown != arch { self.open(&path, Some(arch)); }
                }
            });
            ui.separator();
        }
        ui.heading(&self.spec.title);
        self.bundle_notice(ui);
        if !self.spec.steps.is_empty() { ui.checkbox(&mut self.guided, tr!("guided-steps")); }
        if self.guided && !self.spec.steps.is_empty() {
            let n = self.spec.steps.len();
            ui.label(egui::RichText::new(tr!("step-of", k = self.step + 1, n = n)).small());
            ui.label(&self.spec.steps[self.step].text);
            if self.step + 1 < n && let Some(w) = &self.spec.steps[self.step].wait_for {
                let hint = match w {
                    Event::Click(id) => tr!("wait-click", what = id),
                    Event::ParamChanged(name) => tr!("wait-param", name = name),
                    Event::Seconds(t) => tr!("wait-seconds", seconds = format!("{t:.0}")),
                };
                ui.label(egui::RichText::new(hint).italics());
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(self.step > 0, egui::Button::new(tr!("previous"))).clicked() { self.go_to_step(self.step - 1); }
                if ui.add_enabled(self.step + 1 < n, egui::Button::new(tr!("next"))).clicked() { self.go_to_step(self.step + 1); }
            });
        }
        if !self.spec.params.is_empty() {
            ui.separator();
            ui.heading(tr!("parameters"));
            let mut changed = false;
            let mut changed_name = None;
            for (k, p) in self.spec.params.clone().into_iter().enumerate() {
                let focused = k == self.focused_param && matches!(p, Param::Slider { .. });
                let value = self.params.get_mut(p.name()).expect("defaults cover every param");
                match (&p, value) {
                    (Param::Slider { name, unit, range: (lo, hi), step, .. }, ParamValue::Number(x)) => {
                        let mut slider = egui::Slider::new(x, *lo..=*hi).text(format!("{name} ({unit})"));
                        if *step > 0.0 { slider = slider.step_by(*step); }
                        ui.horizontal(|ui| {
                            if ui.add(slider).changed() { changed = true; changed_name = Some(name.clone()); }
                            trust_badge(ui, self.spec.labels.get(name));
                            if focused { ui.label(egui::RichText::new("[ ]").small().weak()).on_hover_text(tr!("param-keys-hint")); }
                        });
                    }
                    (Param::Toggle { name, .. }, ParamValue::Switch(on)) => { ui.horizontal(|ui| { if ui.checkbox(on, name.as_str()).changed() { changed = true; changed_name = Some(name.clone()); } trust_badge(ui, self.spec.labels.get(name)); }); }
                    _ => {}
                }
            }
            if changed {
                if let Some(n) = &changed_name && let Some(v) = self.params.get(n) { self.events.push(ViewerEvent::ParamChanged { name: n.clone(), value: *v }); }
                self.changed_param = changed_name;
                self.reset_keeping_selection();
            } // params set starting conditions, so the scene restarts
        }
        if self.plotting.is_some() && ui.button(tr!("back-to-map")).clicked() {
            self.plotting = None;
            self.landscape = None;
            self.camera.target = Vec3::ZERO;
            self.camera.distance = (self.map.radius * 3.0).clamp(8.0, 60.0) as f32;
        }
        if !self.map.nodes.is_empty() {
            ui.separator();
            ui.heading(tr!("selected-idea"));
            match self.selected_node {
                None => { ui.label(tr!("click-a-node")); }
                Some(i) => {
                    let n = &self.map.nodes[i];
                    ui.label(egui::RichText::new(&n.label).strong());
                    ui.label(egui::RichText::new(&n.kind).small());
                    // Equations that can be plotted (one or two free variables) get a plot (PRD §6.2.2).
                    if n.kind == "Equation" && self.plotting.is_none() {
                        let latex = self.spec.labels.get(&n.id).and_then(|l| l.provenance.first()).map_or(n.label.clone(), |p| p.quote.clone());
                        // A differential equation can run (PRD-3 §7): the document is generated again as `equation`.
                        if [r"\frac{d", r"\dot", r"\partial", "'"].iter().any(|m| latex.contains(m)) && let Some(path) = self.doc.as_ref().map(|d| d.path.clone())
                            && ui.button(tr!("run-it")).on_hover_text(tr!("run-it-hint")).clicked() { self.open(&path, Some("equation")); return; }
                        match landscape::from_function(&latex) {
                            Ok(l) => if ui.button(tr!("plot-it")).clicked() { self.landscape = Some(l); self.plotting = Some(n.id.clone()); self.camera.target = Vec3::new(0.0, 2.0, 0.0); self.camera.distance = 16.0; },
                            Err(e) => { ui.label(egui::RichText::new(e).small().weak()); }
                        }
                    }
                    ui.label(egui::RichText::new(tr!("why")).strong());
                    for line in why_lines(self.spec.labels.get(&n.id)) { ui.label(line); }
                }
            }
        }
        if !self.scene.equations.is_empty() {
            ui.separator();
            ui.heading(tr!("equations"));
            ui.horizontal(|ui| {
                if ui.button(if self.paused { tr!("run") } else { tr!("pause") }).clicked() { self.paused = !self.paused; }
                if ui.button(tr!("reset")).clicked() { self.reset(); }
            });
            for e in &self.scene.equations {
                match &e.kind {
                    RunKind::Ode(r) => {
                        for (name, src) in r.names.iter().zip(&r.sources) { ui.monospace(format!("d{name}/dt = {src}")); }
                        let values: Vec<String> = r.names.iter().zip(e.state()).map(|(n, v)| format!("{n} = {v:.4}")).collect();
                        ui.label(format!("{}   ({})", values.join(", "), tr!("equation-time", t = format!("{:.2}", r.t))));
                        if let Some(why) = &r.stopped { ui.colored_label(ui.visuals().warn_fg_color, why); }
                        if r.lagging { ui.label(egui::RichText::new(tr!("equation-lagging")).small()); }
                    }
                    RunKind::Diffusion(d) => {
                        ui.monospace(format!("∂u/∂t = {:.3e} ∂²u/∂x²", d.solver.diffusivity));
                        ui.label(tr!("equation-diffusion-time", t = format!("{:.3e}", d.t)));
                    }
                }
                ui.label(egui::RichText::new(tr!("why")).strong());
                for line in why_lines(self.spec.labels.get(&e.id)) { ui.label(line); }
            }
        }
        if !self.scene.models.is_empty() {
            ui.separator();
            ui.heading(tr!("model"));
            ui.horizontal(|ui| {
                if ui.button(if self.paused { tr!("run") } else { tr!("pause") }).clicked() { self.paused = !self.paused; }
                if ui.button(tr!("reset")).clicked() { self.reset(); }
            });
            for m in &self.scene.models {
                for line in model_readout(m) { ui.label(line); }
                ui.label(egui::RichText::new(tr!("why")).strong());
                for line in why_lines(self.spec.labels.get(&m.id)) { ui.label(line); }
            }
        }
        if !self.scene.waves.is_empty() {
            ui.separator();
            ui.heading(tr!("waves"));
            ui.horizontal(|ui| {
                if ui.button(if self.paused { tr!("run") } else { tr!("pause") }).clicked() { self.paused = !self.paused; }
                if ui.button(tr!("reset")).clicked() { self.reset(); }
            });
            for w in &self.scene.waves {
                ui.label(wave_readout(&w.setup));
                ui.label(egui::RichText::new(tr!("why")).strong());
                for line in why_lines(self.spec.labels.get(&w.id)) { ui.label(line); }
            }
            let grade = match self.scene.grade { Grade::VerifiedEngineering => tr!("grade-verified"), Grade::SimplifiedPreview => tr!("grade-preview") };
            ui.label(tr!("physics-grade", grade = grade));
        }
        if let Some(l) = &self.landscape {
            ui.separator();
            ui.heading(if l.surface { tr!("surface") } else { tr!("data-landscape") });
            ui.label(&l.summary);
            ui.label(egui::RichText::new(tr!("hover-point")).small().weak());
            if let Some(id) = self.spec.entities.iter().find_map(|e| matches!(e, Entity::Surface { .. }).then(|| e.id().to_string())) {
                ui.label(egui::RichText::new(tr!("why")).strong());
                for line in why_lines(self.spec.labels.get(&id)) { ui.label(line); }
            }
        }
        ui.separator();
        let header = egui::CollapsingHeader::new(tr!("describe-heading")).open(Some(self.describe_open)).show(ui, |ui| {
            for line in self.scene_description() { ui.label(line); }
        });
        if header.header_response.clicked() { self.describe_open = !self.describe_open; }
        self.quiz_panel(ui);
        self.graph_panel(ui);
        egui::CollapsingHeader::new(tr!("tools")).show(ui, |ui| {
            ui.horizontal(|ui| {
                for (m, label) in [(tools::Measure::Off, tr!("tool-off")), (tools::Measure::Ruler, tr!("tool-ruler")), (tools::Measure::Protractor, tr!("tool-protractor"))] {
                    if ui.selectable_label(self.tools.measure == m, label).clicked() { self.tools.set_measure(m); }
                }
            });
            if self.tools.measure != tools::Measure::Off {
                ui.label(egui::RichText::new(tr!("tool-hint")).small());
                match self.tools.reading() {
                    Some(r) if self.tools.measure == tools::Measure::Ruler => { ui.label(tr!("ruler-reading", d = format!("{r:.3}"))); }
                    Some(r) => { ui.label(tr!("protractor-reading", a = format!("{r:.1}"))); }
                    None => {}
                }
            }
            ui.horizontal(|ui| {
                let label = if self.tools.stopwatch_running() { tr!("stopwatch-stop") } else { tr!("stopwatch-start") };
                if ui.button(label).on_hover_text("W").clicked() { self.tools.toggle_stopwatch(self.sim_time); }
                if ui.button(tr!("stopwatch-reset")).clicked() { self.tools.reset_stopwatch(); }
                ui.label(tr!("stopwatch-reading", t = format!("{:.3}", self.tools.stopwatch(self.sim_time))));
            });
        });
        ui.horizontal(|ui| {
            if ui.button(tr!("screenshot")).on_hover_text("F12").clicked() { self.screenshot(ui.ctx()); }
            if ui.button(tr!("save-session")).on_hover_text(tr!("save-session-hint", path = self.save_path.display())).clicked() { self.save_session(); }
            if ui.button(tr!("edit-session")).on_hover_text(tr!("edit-session-hint")).clicked() { self.open_editor(); }
        });
        ui.horizontal(|ui| {
            if self.author_name.is_none() { self.author_name = Some(self.bundle_keys.as_ref().and_then(|k| k.author()).map(|a| a.name).unwrap_or_default()); }
            let l = ui.label(tr!("bundle-author"));
            if let Some(name) = self.author_name.as_mut() { ui.add(egui::TextEdit::singleline(name).desired_width(110.0).hint_text(tr!("bundle-author-hint"))).labelled_by(l.id); }
            let stem = self.save_path.file_name().map(|n| n.to_string_lossy().trim_end_matches(".ron").trim_end_matches(".session").to_string()).unwrap_or_default();
            if ui.button(tr!("export-bundle")).on_hover_text(tr!("export-bundle-hint", path = self.save_path.with_file_name(format!("{stem}.lumen")).display())).clicked() { self.export_bundle(); }
        });
        let stem = self.save_path.file_name().map(|n| n.to_string_lossy().trim_end_matches(".ron").trim_end_matches(".session").to_string()).unwrap_or_default();
        let busy = self.video_job.as_ref().is_some_and(|j| !j.is_finished());
        if ui.add_enabled(!busy, egui::Button::new(tr!("export-video"))).on_hover_text(tr!("export-video-hint", path = self.save_path.with_file_name(format!("{stem}.mp4")).display())).clicked() { self.export_video(&ui.ctx().clone()); }
        let status = self.status.lock().expect("status lock").clone();
        if !status.is_empty() { ui.label(egui::RichText::new(status).small()); }
        self.library_panel(ui);
        egui::CollapsingHeader::new(tr!("display")).show(ui, |ui| {
            ui.horizontal(|ui| {
                let l = ui.label(tr!("language"));
                let mut lang = language();
                egui::ComboBox::from_id_salt("language").selected_text(LANGUAGES.iter().find(|(c, _)| *c == lang).map_or("English", |(_, n)| n)).show_ui(ui, |ui| {
                    for (code, name) in LANGUAGES { ui.selectable_value(&mut lang, code, name); }
                }).response.labelled_by(l.id);
                if lang != language() { set_language(lang); }
            });
            ui.checkbox(&mut self.battery, tr!("battery-mode")).on_hover_text(tr!("battery-mode-hint"));
            ui.add(egui::Slider::new(&mut self.text_size, 0.8..=2.0).text(tr!("text-size")));
            ui.checkbox(&mut self.high_contrast, tr!("high-contrast"));
            ui.checkbox(&mut self.reduced_motion, tr!("reduced-motion"));
            match self.input_latency_ms() {
                Some((p50, p99, n)) => ui.label(egui::RichText::new(tr!("latency", p50 = format!("{p50:.1}"), p99 = format!("{p99:.1}"), n = n)).small()),
                None => ui.label(egui::RichText::new(tr!("latency-none")).small()),
            };
        });
        if !self.objects.is_empty() || !self.scene.waves.is_empty() || !self.scene.particles.is_empty() {
            // Always laid out (disabled until there is history) so the panel doesn't jump when it appears.
            ui.separator();
            let last = self.history.len().max(1) - 1;
            let mut k = self.cursor.unwrap_or(last);
            let span = self.history.back().zip(self.history.front()).map_or(0.0, |(b, f)| b.time - f.time);
            let slider = egui::Slider::new(&mut k, 0..=last.max(1)).show_value(false).text(tr!("timeline", t = format!("{:.2}", self.sim_time), span = format!("{span:.1}")));
            if ui.add_enabled(self.history.len() > 1, slider).changed() { self.paused = true; self.rewind(k.min(last)); }
        }
        if self.objects.is_empty() { return; } // nothing more to show (a Concept Map or a wave demo)
        ui.separator();
        ui.heading(tr!("simulation"));
        ui.horizontal(|ui| {
            if ui.button(if self.paused { tr!("run") } else { tr!("pause") }).clicked() { self.paused = !self.paused; }
            if ui.button(tr!("step")).clicked() { let dt = self.scene.world.fixed_dt; self.scene.step(dt); self.sim_time += dt; self.alpha = 1.0; self.record(); }
            if ui.button(tr!("reset")).clicked() { self.reset(); }
        });
        ui.horizontal(|ui| {
            if ui.button(tr!("add-ball")).clicked() {
                let mut b = RigidBody::with_shape(at(0.0, 6.0, 0.0), 1.0, Shape::Sphere { radius: 0.35 });
                b.restitution = 0.5;
                let n = self.objects.len();
                self.selected = Some(self.add(b, &tr!("ball-name", n = n), Color32::from_rgb(200, 90, 200)));
            }
            if ui.button(tr!("add-crate")).clicked() {
                let b = RigidBody::with_shape(at(0.0, 6.0, 0.0), 1.0, Shape::Cuboid { half_extents: Vec3::new(0.4, 0.4, 0.4) });
                let n = self.objects.len();
                self.selected = Some(self.add(b, &tr!("crate-name", n = n), Color32::from_rgb(170, 120, 70)));
            }
        });
        let grade = match self.scene.grade { Grade::VerifiedEngineering => tr!("grade-verified"), Grade::SimplifiedPreview => tr!("grade-preview") };
        let solver = match &self.scene.solver { SolverChoice::Native => "native".to_string(), SolverChoice::Rapier => "rapier".to_string(), SolverChoice::Backend(b) => b.clone() };
        ui.label(tr!("physics-grade-solver", grade = grade, solver = solver));
        let rule_labels: Vec<(&String, &Label)> = self.spec.labels.iter().filter(|(k, _)| self.spec.rules.iter().any(|r| r.kind() == k.as_str())).collect();
        if !rule_labels.is_empty() {
            ui.label(egui::RichText::new(tr!("numbers-source")).strong());
            for (k, l) in rule_labels {
                let first = why_lines(Some(l));
                ui.label(format!("{k}: {}", first.join(" ")));
            }
        }
        ui.separator();

        ui.heading(tr!("world-switches"));
        let s = &mut self.scene.world.settings;
        ui.checkbox(&mut s.gravity, tr!("sw-gravity"));
        ui.checkbox(&mut s.drag, tr!("sw-drag"));
        ui.checkbox(&mut s.damping, tr!("sw-damping"));
        ui.checkbox(&mut s.collisions, tr!("sw-collisions"));
        ui.checkbox(&mut s.electromagnetism, tr!("sw-em"));
        if !self.gravity_is_a_param() { // otherwise the Parameters slider owns gravity
            let mut g = -self.scene.world.gravity.y;
            ui.add(egui::Slider::new(&mut g, 0.0..=25.0).text(tr!("gravity-slider")));
            self.scene.world.gravity.y = -g;
        }
        ui.add(egui::Slider::new(&mut self.scene.world.magnetic_field.y, -20.0..=20.0).text(tr!("magnetic-slider")));
        ui.add(egui::Slider::new(&mut self.scene.world.electric_field.x, -50.0..=50.0).text(tr!("electric-slider")));
        ui.separator();

        ui.heading(tr!("selected-object"));
        let Some(i) = self.selected else { ui.label(tr!("click-an-object")); return; };
        ui.label(egui::RichText::new(&self.objects[i].name).strong());
        let b = self.scene.world.body_mut(self.objects[i].handle);
        let st = &mut b.settings;
        ui.checkbox(&mut st.simulate, tr!("sw-simulate"));
        ui.checkbox(&mut st.gravity, tr!("sw-gravity"));
        ui.checkbox(&mut st.drag, tr!("sw-drag"));
        ui.checkbox(&mut st.damping, tr!("sw-damping"));
        ui.checkbox(&mut st.rotation, tr!("sw-rotation"));
        ui.checkbox(&mut st.gyroscopic, tr!("sw-gyroscopic"));
        ui.checkbox(&mut st.external_forces, tr!("sw-external"));
        ui.checkbox(&mut st.collisions, tr!("sw-collisions"));
        ui.checkbox(&mut st.electromagnetism, tr!("sw-em"));
        ui.add(egui::Slider::new(&mut b.restitution, 0.0..=1.0).text(tr!("bounciness")));
        ui.add(egui::Slider::new(&mut b.friction, 0.0..=1.5).text(tr!("friction")));
        ui.add(egui::Slider::new(&mut b.charge, -5.0..=5.0).text(tr!("charge")));
        ui.add(egui::Slider::new(&mut b.linear_damping, 0.0..=5.0).text(tr!("linear-damping")));
        let (p, v) = (b.transform.position, b.linear_velocity);
        ui.label(tr!("mass-readout", kg = format!("{:.2}", b.mass())));
        ui.label(tr!("position-readout", x = format!("{:.2}", p.x), y = format!("{:.2}", p.y), z = format!("{:.2}", p.z)));
        ui.label(tr!("speed-readout", v = format!("{:.2}", v.length())));
        let name = self.objects[i].name.clone();
        ui.label(egui::RichText::new(tr!("why")).strong());
        for line in why_lines(self.spec.labels.get(&name)) { ui.label(line); }
    }
}

/// Something the user did in a session, reported to an agent that shows it (MCP notifications).
#[derive(Clone, Debug, PartialEq)]
pub enum ViewerEvent {
    ParamChanged { name: String, value: ParamValue },
    Selected { id: String },
}

/// A parameter change the session refused (headless API).
#[derive(Clone, Debug, PartialEq)]
pub enum ParamError {
    Unknown(String),
    /// The value is outside the slider's range (and clamping was not asked for).
    OutOfRange { name: String, value: f64, range: (f64, f64) },
    /// A number for a switch, or a switch value for a slider.
    WrongKind(String),
    /// The Spec cannot be built with this value.
    Rejected(String),
}

/// Headless API (PRD-3 §6): what `lumen-sdk` drives for agents, with no window. Everything here is
/// deterministic: the same Spec, parameter values and step counts give the same `state_hash`.
impl Viewer {
    pub fn spec(&self) -> &Session { &self.spec }
    pub fn param_values(&self) -> &BTreeMap<String, ParamValue> { &self.params }
    pub fn scene(&self) -> &Scene { &self.scene }
    pub fn sim_time(&self) -> f64 { self.sim_time }
    pub fn state_hash(&self) -> u64 { self.scene.state_hash() }
    pub fn camera(&self) -> Camera { self.camera }
    pub fn set_camera(&mut self, camera: Camera) { self.camera = camera; }
    /// The trust label and sources of an element (entity, graph node, param or rule).
    pub fn label_of(&self, id: &str) -> Option<&Label> { self.spec.labels.get(id) }

    /// Set a parameter and rebuild the scene from it (params set starting conditions, so time restarts).
    /// Returns the value applied and whether it was clamped into range.
    pub fn set_param(&mut self, name: &str, value: ParamValue, clamp: bool) -> Result<(ParamValue, bool), ParamError> {
        let Some(p) = self.spec.params.iter().find(|p| p.name() == name).cloned() else { return Err(ParamError::Unknown(name.into())) };
        let (applied, clamped) = match (&p, value) {
            (Param::Slider { range: (lo, hi), .. }, ParamValue::Number(x)) => {
                if !x.is_finite() { return Err(ParamError::Rejected(format!("{name} must be a finite number"))); }
                if (*lo..=*hi).contains(&x) { (ParamValue::Number(x), false) }
                else if clamp { (ParamValue::Number(x.clamp(*lo, *hi)), true) }
                else { return Err(ParamError::OutOfRange { name: name.into(), value: x, range: (*lo, *hi) }) }
            }
            (Param::Toggle { .. }, ParamValue::Switch(b)) => (ParamValue::Switch(b), false),
            _ => return Err(ParamError::WrongKind(name.into())),
        };
        let mut params = self.params.clone();
        params.insert(name.to_string(), applied);
        let scene = build(&self.spec, &params).map_err(|e| ParamError::Rejected(e.to_string()))?;
        self.params = params;
        self.scene = scene;
        self.sim_time = 0.0;
        self.alpha = 0.0;
        self.history.clear();
        self.cursor = None;
        Ok((applied, clamped))
    }

    /// Draw with the GPU renderer (the app must have called `lumen_render::gpu::init`).
    pub fn set_gpu(&mut self, gpu: bool) { self.gpu = gpu; }

    /// What the user did since the last call (parameter changes and selections), oldest first.
    pub fn take_events(&mut self) -> Vec<ViewerEvent> { std::mem::take(&mut self.events) }

    /// Advance exactly `n` fixed steps (1/120 s each by default).
    pub fn step_fixed(&mut self, n: u64) {
        let dt = self.scene.world.fixed_dt;
        for _ in 0..n { self.scene.step(dt); self.sim_time += dt; }
        self.alpha = 1.0;
    }

    /// Back to the starting state with the current parameter values.
    pub fn restart(&mut self) { self.reset(); }

    /// Render the 3D view to RGBA8 with no window or GPU.
    pub fn capture_rgba(&self, width: u32, height: u32) -> Vec<u8> {
        lumen_render::render_cpu_rgba(&self.camera, width, height, &self.drawables(), Color32::from_rgb(28, 32, 40))
    }

    /// [`Self::capture_rgba`] with `caption` on screen: white text on a dark band along the bottom (a video's step).
    pub fn capture_rgba_captioned(&self, width: u32, height: u32, caption: &str) -> Vec<u8> {
        let draw = |p: &egui::Painter, r: Rect| {
            let (size, margin) = (r.height() / 24.0, r.height() / 30.0);
            let galley = p.layout(caption.to_string(), egui::FontId::proportional(size), Color32::WHITE, r.width() - 4.0 * margin);
            let band = Rect::from_min_max(egui::pos2(r.min.x, r.max.y - galley.size().y - 2.0 * margin), r.max);
            p.rect_filled(band, 0.0, Color32::from_black_alpha(170));
            p.galley(egui::pos2(r.min.x + 2.0 * margin, band.min.y + margin), galley, Color32::WHITE);
        };
        lumen_render::render_cpu_rgba_with(&self.camera, width, height, &self.drawables(), Color32::from_rgb(28, 32, 40), &draw)
    }
}

/// Encode RGBA8 pixels as PNG bytes.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(rgba).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// An archetype's display name.
fn archetype_name(a: &str) -> String {
    match a { "mechanics" => tr!("arch-mechanics"), "waves" => tr!("arch-waves"), "data_landscape" => tr!("arch-data"), "concept_map" => tr!("arch-concept-map"), "equation" => tr!("arch-equation"),
        "electromagnetism" => tr!("arch-electromagnetism"), "thermodynamics" => tr!("arch-thermodynamics"), "circuits" => tr!("arch-circuits"),
        "kinetics" => tr!("arch-kinetics"), "quantum" => tr!("arch-quantum"), other => other.to_string() }
}

/// The numbers a learner should see for a wave setup.
fn wave_readout(setup: &WaveSetup) -> String {
    match *setup {
        WaveSetup::String { length, mode, speed } => tr!("wave-string", mode = format!("{mode:.0}"), lambda = format!("{:.3}", 2.0 * length / mode),
            f = format!("{:.3}", mode * speed / (2.0 * length)), nodes = format!("{:.0}", mode - 1.0)),
        WaveSetup::TwoSource { wavelength, separation, screen } => tr!("wave-fringes", spacing = format!("{:.3}", wavelength * screen / separation * 1e3),
            lambda = format!("{:.0}", wavelength * 1e9), d = format!("{:.3}", separation * 1e3), screen = format!("{screen:.2}")),
        WaveSetup::Refraction { n1, n2, angle_deg } => {
            let s = n1 / n2 * angle_deg.to_radians().sin();
            if s > 1.0 { tr!("wave-tir", angle = format!("{angle_deg:.0}"), critical = format!("{:.1}", (n2 / n1).asin().to_degrees())) }
            else { tr!("wave-snell", n1 = format!("{n1:.2}"), angle = format!("{angle_deg:.0}"), n2 = format!("{n2:.2}"), out = format!("{:.1}", s.asin().to_degrees())) }
        }
    }
}

/// Unit direction of the incident ray (travelling down onto the y = 0 interface) and of the outgoing ray
/// (refracted, or reflected when the flag is true), from lumen-sim's optics.
fn refraction_rays(n1: f64, n2: f64, angle_deg: f64) -> (Vec3, (Vec3, bool)) {
    let a = angle_deg.to_radians();
    let inc = Vec3::new(a.sin(), -a.cos(), 0.0);
    let normal = Vec3::new(0.0, 1.0, 0.0);
    let out = match lumen_sim::optics::refract(inc, normal, n1, n2) { Some(t) => (t, false), None => (lumen_sim::optics::reflect(inc, normal), true) };
    (inc, out)
}

fn segment(a: Vec3, b: Vec3, radius: f64, color: Color32) -> Drawable {
    let d = b - a;
    Drawable { shape: Shape::Capsule { half_height: d.length() / 2.0, radius }, transform: Transform { position: (a + b) * 0.5, orientation: rotation_from_y(d) }, color, fixed: true, selected: false }
}

/// Okabe-Ito colours for plotted quantities.
const PLOT_COLORS: [Color32; 4] = [Color32::from_rgb(230, 159, 0), Color32::from_rgb(86, 180, 233), Color32::from_rgb(0, 158, 115), Color32::from_rgb(204, 121, 167)];

/// Each quantity's plot scale: its largest size so far (never zero).
fn ode_scales(r: &lumen_core::equation::OdeRun) -> Vec<f64> {
    (0..r.names.len()).map(|k| r.history.iter().map(|(_, v)| v[k].abs()).fold(1e-9, f64::max)).collect()
}

/// A running equation: each quantity over the last 10 s, and a bead at the first one; or the diffusing profile.
fn equation_drawables(e: &lumen_core::equation::EquationRun) -> Vec<Drawable> {
    let mut out = vec![segment(Vec3::new(-5.0, 2.5, 0.0), Vec3::new(5.0, 2.5, 0.0), 0.012, Color32::from_gray(120))];
    match &e.kind {
        RunKind::Ode(r) => {
            let window = 10.0;
            let t0 = (r.t - window).max(0.0);
            let scales = ode_scales(r);
            let pts: Vec<&(f64, Vec<f64>)> = r.history.iter().filter(|(t, _)| *t >= t0).collect();
            let stride = (pts.len() / 300).max(1);
            let sampled: Vec<&(f64, Vec<f64>)> = pts.iter().step_by(stride).copied().chain(pts.last().copied()).collect();
            for (k, color) in PLOT_COLORS.iter().enumerate().take(r.names.len()) {
                let at = |(t, v): &(f64, Vec<f64>)| Vec3::new(-5.0 + 10.0 * (t - t0) / window, 2.5 + 1.8 * v[k] / scales[k], 0.0);
                for pair in sampled.windows(2) { out.push(segment(at(pair[0]), at(pair[1]), 0.03, *color)); }
            }
            let x = 3.0 * e.state()[0] / scales[0];
            out.push(segment(Vec3::new(-3.2, 0.3, 2.0), Vec3::new(3.2, 0.3, 2.0), 0.02, Color32::from_gray(150)));
            out.push(ball(Vec3::new(x, 0.3, 2.0), 0.22, PLOT_COLORS[0]));
        }
        RunKind::Diffusion(d) => {
            let u = d.solver.values();
            let n = u.len();
            let at = |i: usize, v: f64| Vec3::new(-5.0 + 10.0 * (i + 1) as f64 / (n + 1) as f64, 0.5 + 3.5 * v / d.peak0, 0.0);
            let mut pts = vec![Vec3::new(-5.0, 0.5, 0.0)];
            pts.extend(u.iter().enumerate().map(|(i, v)| at(i, *v)));
            pts.push(Vec3::new(5.0, 0.5, 0.0));
            for pair in pts.windows(2) { out.push(segment(pair[0], pair[1], 0.03, PLOT_COLORS[0])); }
        }
    }
    out
}

/// Series over time, each scaled to its own largest size (zero at y = 2.5), with a marker at sample `upto`.
fn plot_series(samples: &[(f64, Vec<f64>)], upto: usize, out: &mut Vec<Drawable>) {
    let Some(t_end) = samples.last().map(|s| s.0).filter(|t| *t > 0.0) else { return };
    let series = samples[0].1.len();
    out.push(segment(Vec3::new(-5.0, 2.5, 0.0), Vec3::new(5.0, 2.5, 0.0), 0.012, Color32::from_gray(120)));
    let scales: Vec<f64> = (0..series).map(|k| samples.iter().map(|s| s.1[k].abs()).fold(1e-12, f64::max)).collect();
    let stride = (samples.len() / 300).max(1);
    let pts: Vec<&(f64, Vec<f64>)> = samples.iter().step_by(stride).chain(samples.last()).collect();
    let now = &samples[upto.clamp(1, samples.len()) - 1];
    for (k, color) in PLOT_COLORS.iter().enumerate().take(series) {
        let at = |(t, v): &(f64, Vec<f64>)| Vec3::new(-5.0 + 10.0 * t / t_end, 2.5 + 1.8 * v[k] / scales[k], 0.0);
        for pair in pts.windows(2) { out.push(segment(at(pair[0]), at(pair[1]), 0.025, *color)); }
        out.push(ball(at(now), 0.12, *color));
    }
    let x = -5.0 + 10.0 * now.0 / t_end;
    out.push(segment(Vec3::new(x, 0.6, 0.0), Vec3::new(x, 4.4, 0.0), 0.01, Color32::from_gray(170)));
}

/// A model on a verified solver: the gas in its box, a circuit's or reaction's curves, the wave packet's |ψ|².
fn model_drawables(m: &lumen_core::model::ModelRun) -> Vec<Drawable> {
    let mut out = Vec::new();
    match &m.kind {
        ModelKind::Gas { gas, .. } => {
            let (c, h) = (Vec3::new(0.0, 2.2, 0.0), 2.0);
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().zip([(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)]) {
                for y in [-1.0, 1.0] { out.push(segment(c + Vec3::new(a.0, y, a.1) * h, c + Vec3::new(b.0, y, b.1) * h, 0.015, Color32::from_gray(150))); }
                out.push(segment(c + Vec3::new(a.0, -1.0, a.1) * h, c + Vec3::new(a.0, 1.0, a.1) * h, 0.015, Color32::from_gray(150)));
            }
            for p in &gas.positions { out.push(ball(c + (*p * (1.0 / gas.box_size) - Vec3::new(0.5, 0.5, 0.5)) * (2.0 * h), 0.05, PLOT_COLORS[1])); }
        }
        ModelKind::Circuit { samples, playhead, .. } => {
            let series: Vec<(f64, Vec<f64>)> = samples.iter().map(|(t, v, i)| (*t, vec![*v, *i])).collect();
            plot_series(&series, (playhead * series.len() as f64) as usize + 1, &mut out);
        }
        ModelKind::Reaction { samples, playhead, .. } => plot_series(samples, (playhead * samples.len() as f64) as usize + 1, &mut out),
        ModelKind::Packet { solver, norm0, box_length, .. } => {
            let rho: Vec<f64> = solver.psi().iter().map(|c| c.norm_sqr()).collect();
            let peak = (norm0 / box_length * 8.0).max(rho.iter().copied().fold(1e-12, f64::max) * 0.5);
            let n = rho.len();
            let mut pts = vec![Vec3::new(-5.0, 0.5, 0.0)];
            pts.extend(rho.iter().enumerate().map(|(i, r)| Vec3::new(-5.0 + 10.0 * (i + 1) as f64 / (n + 1) as f64, 0.5 + 3.5 * (r / peak).min(1.2), 0.0)));
            pts.push(Vec3::new(5.0, 0.5, 0.0));
            for pair in pts.windows(2) { out.push(segment(pair[0], pair[1], 0.03, PLOT_COLORS[2])); }
            for x in [-5.1, 5.1] { out.push(slab(Vec3::new(x, 2.5, 0.0), Vec3::new(0.08, 2.2, 0.4), Color32::from_gray(160))); }
        }
    }
    out
}

/// The panel's numbers for a model.
fn model_readout(m: &lumen_core::model::ModelRun) -> Vec<String> {
    match &m.kind {
        ModelKind::Gas { gas, n, temperature, .. } => {
            let ideal = *n as f64 * lumen_sim::gas::BOLTZMANN * temperature / gas.volume();
            vec![tr!("model-gas-pressure", p = format!("{:.3e}", gas.pressure()), se = format!("{:.1e}", gas.pressure_standard_error()), ideal = format!("{ideal:.3e}")),
                 tr!("model-gas-temperature", t = format!("{:.0}", gas.temperature()))]
        }
        ModelKind::Circuit { samples, playhead, ohms, farads, henries, .. } => {
            let (t, v, i) = *sample_at(samples, *playhead);
            let mut l = vec![tr!("model-circuit-now", t = format!("{t:.3}"), v = format!("{v:.3}"), i = format!("{:.3e}", i)), tr!("model-circuit-tau", tau = format!("{:.3}", ohms * farads))];
            if *henries > 0.0 { l.push(tr!("model-circuit-period", period = format!("{:.3}", 2.0 * std::f64::consts::PI * (henries * farads).sqrt()))); }
            l
        }
        ModelKind::Reaction { species, samples, playhead } => {
            let (t, c) = sample_at(samples, *playhead);
            vec![format!("t = {t:.2} s: {}", species.iter().zip(c).map(|(s, x)| format!("[{s}] = {:.3} mol/L", x / 1e3)).collect::<Vec<_>>().join(", "))]
        }
        ModelKind::Packet { solver, norm0, .. } => vec![tr!("model-packet", norm = format!("{:.6}", solver.norm() / norm0), x = format!("{:.2}", solver.mean_position()), w = format!("{:.2}", solver.width()))],
    }
}

fn ball(p: Vec3, radius: f64, color: Color32) -> Drawable {
    Drawable { shape: Shape::Sphere { radius }, transform: at(p.x, p.y, p.z), color, fixed: true, selected: false }
}

fn slab(centre: Vec3, half: Vec3, color: Color32) -> Drawable {
    Drawable { shape: Shape::Cuboid { half_extents: half }, transform: at(centre.x, centre.y, centre.z), color, fixed: true, selected: false }
}

/// Wave demonstrations as drawables.
fn wave_drawables(w: &lumen_core::build::WaveRun) -> Vec<Drawable> {
    let mut out = Vec::new();
    match w.setup {
        WaveSetup::String { length, .. } => {
            let s = w.string.as_ref().expect("string setups carry a solver");
            let scale = if length > 12.0 { 12.0 / length } else { 1.0 }; // keep long strings on screen
            let half = length * scale / 2.0;
            let mut pts = vec![Vec3::new(-half, 1.5, 0.0)];
            pts.extend(s.displacement().iter().enumerate().map(|(i, u)| Vec3::new(s.x(i) * scale - half, 1.5 + u * 0.8, 0.0)));
            pts.push(Vec3::new(half, 1.5, 0.0));
            for pair in pts.windows(2) { out.push(segment(pair[0], pair[1], 0.02, Color32::from_rgb(240, 200, 90))); }
            for p in [pts[0], pts[pts.len() - 1]] { out.push(slab(p - Vec3::new(0.0, 0.75, 0.0), Vec3::new(0.08, 0.75, 0.08), Color32::from_rgb(170, 175, 185))); }
        }
        WaveSetup::TwoSource { wavelength, separation, screen } => {
            let spacing = wavelength * screen / separation;
            for z in [-0.6, 0.6] { out.push(ball(Vec3::new(-4.0, 1.25, z), 0.2, Color32::from_rgb(240, 160, 60))); }
            // Screen strip k shows the physical screen position y = (k / n - 0.5) * 6 fringe spacings.
            let n = 160;
            let at_screen = |y: f64| lumen_sim::waves::two_source_intensity(lumen_sim::Vec3::new(screen, y, 0.0),
                lumen_sim::Vec3::new(0.0, separation / 2.0, 0.0), lumen_sim::Vec3::new(0.0, -separation / 2.0, 0.0), wavelength);
            let peak = at_screen(0.0);
            for k in 0..n {
                let y = (k as f64 / (n - 1) as f64 - 0.5) * 6.0 * spacing;
                let b = (at_screen(y) / peak).clamp(0.0, 1.0);
                let c = Color32::from_rgb((40.0 + 215.0 * b) as u8, (40.0 + 200.0 * b) as u8, (50.0 + 90.0 * b) as u8);
                let z = (k as f64 / (n - 1) as f64 - 0.5) * 8.0;
                out.push(slab(Vec3::new(4.0, 1.25, z), Vec3::new(0.05, 1.25, 8.0 / n as f64 / 2.0), c));
            }
        }
        WaveSetup::Refraction { n1, n2, angle_deg } => {
            let (inc, (outd, _)) = refraction_rays(n1, n2, angle_deg);
            let shade = (60.0 + 60.0 * (n2 - 1.0).clamp(0.0, 1.5)) as u8;
            out.push(slab(Vec3::new(0.0, -1.5, 0.0), Vec3::new(4.0, 1.5, 1.5), Color32::from_rgb(50, shade, shade + 40)));
            out.push(segment(Vec3::new(0.0, -3.0, 0.0), Vec3::new(0.0, 3.0, 0.0), 0.01, Color32::from_gray(150)));
            out.push(segment(-inc * 4.0, Vec3::ZERO, 0.04, Color32::from_rgb(255, 230, 90)));
            out.push(segment(Vec3::ZERO, outd * 4.0, 0.04, Color32::from_rgb(255, 150, 60)));
        }
    }
    out
}

fn node_radius(kind: &str) -> f64 { if kind == "Concept" { 0.45 } else { 0.3 } }

/// Rotation taking the +y axis onto direction `d` (for drawing links as capsules).
fn rotation_from_y(d: Vec3) -> Quat {
    let len = d.length();
    if len < 1e-12 { return Quat::IDENTITY; }
    let (y, u) = (Vec3::new(0.0, 1.0, 0.0), d * (1.0 / len));
    let c = y.dot(u);
    if c < -0.999_999 { return Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), std::f64::consts::PI); }
    let axis = y.cross(u);
    if axis.length() < 1e-12 { return Quat::IDENTITY; }
    Quat::from_axis_angle(axis, c.clamp(-1.0, 1.0).acos())
}

pub(crate) fn trust_name(t: Trust) -> String {
    match t { Trust::Sourced => tr!("trust-sourced"), Trust::Template => tr!("trust-template"), Trust::Assumed => tr!("trust-assumed"), Trust::AiGenerated => tr!("trust-ai"), Trust::Ocr => tr!("trust-ocr") }
}

fn trust_badge(ui: &mut egui::Ui, label: Option<&Label>) {
    if let Some(l) = label {
        let r = ui.label(egui::RichText::new(trust_name(l.trust)).small().weak());
        if let Some(p) = l.provenance.first() { r.on_hover_text(format!("\u{201c}{}\u{201d}\n{} · {}", p.quote, p.doc, locator_text(&p.locator))); }
    }
}

/// Where in the document a passage is.
fn locator_text(l: &Locator) -> String {
    match l {
        Locator::Heading { path, line } => if path.is_empty() { tr!("loc-line", line = line) } else { tr!("loc-line-path", line = line, path = path.join(" › ")) },
        Locator::Page { n, .. } => tr!("loc-page", n = n),
        Locator::Line { file, line } => tr!("loc-file-line", file = file, line = line),
        Locator::Cell { idx, line } => tr!("loc-cell", idx = idx, line = line),
        Locator::Row { row, col } => if col.is_empty() { tr!("loc-row", row = row) } else { tr!("loc-row-col", row = row, col = col) },
        Locator::Dom { path } => path.clone(),
        Locator::Pointer { json_pointer } => json_pointer.clone(),
    }
}

/// "Why?" for an element (PRD US6, offline retrieval): its trust label and the source passages behind it.
fn why_lines(label: Option<&Label>) -> Vec<String> {
    let Some(l) = label else { return vec![tr!("why-none")] };
    let mut out = vec![trust_name(l.trust)];
    if l.provenance.is_empty() {
        out.push(match l.trust {
            Trust::Template => tr!("why-template"),
            Trust::Assumed => tr!("why-assumed"),
            _ => tr!("why-no-passage"),
        });
    }
    for p in &l.provenance {
        if !p.quote.is_empty() { out.push(format!("\u{201c}{}\u{201d}", p.quote)); }
        out.push(format!("{} · {}", p.doc, locator_text(&p.locator)));
    }
    out
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // The previous frame's CPU time (vsync wait excluded) arrives now; keep it if that frame handled input.
        if self.last_frame_had_input && let Some(t) = frame.info().cpu_usage { self.record_input_frame(t); }
        self.last_frame_had_input = ui.ctx().input(|i| i.events.iter().any(|e| matches!(e,
            egui::Event::PointerButton { .. } | egui::Event::PointerMoved(_) | egui::Event::MouseWheel { .. } | egui::Event::Key { .. } | egui::Event::Zoom(_))));
        self.keyboard(ui.ctx());
        let ctx = ui.ctx().clone();
        if ctx.zoom_factor() != self.text_size { ctx.set_zoom_factor(self.text_size); }
        // Larger controls once the first touch gesture ends: changing them mid-gesture would move the 3D view
        // (the panel widens) out from under the finger.
        if !self.touch_mode && ctx.input(|i| i.any_touches()) { self.touch_seen = true; }
        if !self.touch_mode && self.touch_seen && !ctx.input(|i| i.any_touches()) { self.touch_mode = true; touch_style(&ctx); }
        ctx.set_visuals(if self.high_contrast { high_contrast() } else { egui::Visuals::dark() });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F12)) { self.screenshot(&ctx); }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) { self.pick_and_open(); }
        // A file dropped on the window opens (PRD §15.1).
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).find(|p| !p.as_os_str().is_empty())) { self.open(&path, None); return; }
        let hovering_file = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !self.paused {
            let dt = ui.ctx().input(|i| i.stable_dt).min(0.1) as f64;
            let started = Instant::now();
            self.alpha = self.scene.advance(dt);
            self.sim_time += dt;
            if self.bench.is_none() { self.record(); }
            let physics = started.elapsed().as_secs_f64();
            // Render on demand: no repaint while paused (PRD §7.4); 30 frames a second in battery mode.
            if self.battery { ui.ctx().request_repaint_after(std::time::Duration::from_millis(33)); } else { ui.ctx().request_repaint(); }
            if let Some(b) = self.bench.as_mut() {
                let now = Instant::now();
                if let Some(last) = b.last { b.frames.push((now - last).as_secs_f64()); b.physics.push(physics); }
                b.last = Some(now);
                if b.frames.len() == BENCH_WARMUP + BENCH_FRAMES {
                    let stats = |v: &[f64]| {
                        let mut s = v[BENCH_WARMUP..].to_vec();
                        s.sort_by(f64::total_cmp);
                        (1e3 * s.iter().sum::<f64>() / s.len() as f64, 1e3 * s[s.len() * 99 / 100])
                    };
                    let ((fm, f99), (pm, p99)) = (stats(&b.frames), stats(&b.physics));
                    println!("BENCH renderer={} objects={} frame_ms_mean={fm:.2} frame_ms_p99={f99:.2} physics_ms_mean={pm:.2} physics_ms_p99={p99:.2}",
                        if self.gpu { "wgpu" } else { "cpu" }, b.objects);
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        egui::Panel::right("settings").resizable(true).default_size(300.0).show(ui, |ui| {
            // Always shown: a bar that comes and goes changes the panel's width, re-wraps the text and can flip every
            // frame when the content is about as tall as the window (a repaint loop, 14% CPU while paused).
            // Solid, not floating: floating bars fade in on hover, which keeps requesting frames while the pointer rests there.
            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
            egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).show(ui, |ui| {
                if self.keys_in_panel { ui.label(egui::RichText::new(tr!("keys-in-panel")).strong()); }
                self.panel(ui);
                ui.separator();
                ui.label(tr!("help-mouse"));
                if self.touch_mode { ui.label(tr!("help-touch")); }
                ui.label(egui::RichText::new(tr!("help-keys")).small().weak());
            });
        });
        egui::CentralPanel::default().show(ui, |ui| self.view(ui));
        if let Some(t0) = self.startup_from.take() {
            println!("STARTUP first_frame_s={:.3}", t0.elapsed().as_secs_f64());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.editor_ui(&ctx);
        self.check_wait();
        if hovering_file {
            let screen = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop")));
            painter.rect_filled(screen, 0.0, Color32::from_black_alpha(160));
            painter.text(screen.center(), egui::Align2::CENTER_CENTER, tr!("drop-to-open"), egui::FontId::proportional(28.0), Color32::WHITE);
        }
    }
}

/// Dark theme with pure white text and brighter outlines (PRD §6.6 contrast option).
/// Finger-sized controls once a touch screen is used: at least 36-point-high buttons and fields (with the text
/// size factor on top), more room between rows, wider sliders.
fn touch_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        let sp = &mut s.spacing;
        sp.interact_size.y = sp.interact_size.y.max(36.0);
        sp.button_padding = sp.button_padding.max(egui::vec2(10.0, 8.0));
        sp.item_spacing = sp.item_spacing.max(egui::vec2(10.0, 8.0));
        sp.slider_width = sp.slider_width.max(160.0);
        sp.icon_width = sp.icon_width.max(22.0);
    });
}

fn high_contrast() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(Color32::WHITE);
    v.panel_fill = Color32::BLACK;
    v.window_fill = Color32::BLACK;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] { w.bg_stroke = Stroke::new(1.5, Color32::WHITE); }
    v
}

/// Write an RGBA image as a PNG.
fn write_png(path: &std::path::Path, image: &egui::ColorImage) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), image.resolution()[0] as u32, image.resolution()[1] as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(image.as_raw()).map_err(|e| e.to_string())
}

/// Display colour for a body, from its Spec material name (or its id when unnamed).
fn material_color(id: &str, material: &str) -> Color32 {
    match material {
        "ground" => Color32::from_rgb(70, 78, 88),
        "wood" => Color32::from_rgb(196, 140, 80),
        // Okabe-Ito colours: distinguishable with the common colour-vision deficiencies (PRD §6.6).
        "red" => Color32::from_rgb(213, 94, 0),
        "blue" => Color32::from_rgb(0, 114, 178),
        "yellow" => Color32::from_rgb(240, 228, 66),
        "green" => Color32::from_rgb(0, 158, 115),
        "steel" => Color32::from_rgb(170, 175, 185),
        _ => {
            let h = id.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
            Color32::from_rgb(90 + (h % 140) as u8, 90 + (h / 140 % 140) as u8, 90 + (h / 19600 % 140) as u8)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox() -> Session { load_spec(None).unwrap() }
    fn screen() -> Rect { Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0)) }

    #[test]
    fn picking_finds_the_nearest_object_under_the_cursor() {
        let v = Viewer::new(sandbox(), false);
        let rect = screen();
        let heavy = v.objects.iter().position(|o| o.name == "heavy_ball").unwrap();
        let (s, _) = v.camera.project(v.scene.world.body(v.objects[heavy].handle).transform.position, rect).unwrap();
        assert_eq!(v.pick(s, rect), Some(heavy));
        assert_eq!(v.pick(Pos2::new(2.0, 2.0), rect), None, "empty corner");
    }

    #[test]
    fn bench_mode_adds_objects_and_gpu_frame_has_every_object() {
        let mut v = Viewer::new(sandbox(), false);
        let before = v.objects.len();
        v.start_bench(50);
        assert_eq!(v.objects.len(), before + 50);
        let f = lumen_render::gpu_frame(&v.camera, screen(), &v.drawables());
        let drawn: usize = f.groups.iter().take(3).map(|g| g.1.len()).sum();
        // one instance per object (the floor is an object), capsules use three (a cylinder and two spheres)
        assert_eq!(drawn, v.objects.len() + 2);
        assert_eq!(f.groups[3].1.len(), v.objects.len() - 1, "one shadow per moving object, none for the floor");
    }

    #[test]
    fn guided_steps_set_params_and_rebuild() {
        let lesson = load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap();
        let mut v = Viewer::new(lesson, false);
        assert_eq!(v.step, 0);
        assert_eq!(v.selected.map(|i| v.objects[i].name.as_str()), Some("ball"), "step 1 highlights the ball");
        v.go_to_step(1);
        assert_eq!(v.params["angle"], ParamValue::Number(30.0));
        let vel = v.scene.world.body(v.scene.handle("ball").unwrap()).linear_velocity;
        assert!((vel.y.atan2(vel.x).to_degrees() - 30.0).abs() < 1e-9, "the scene was rebuilt at 30 degrees");
    }

    #[test]
    fn missing_files_are_reported() {
        assert!(load_spec(Some("/no/such/spec.ron")).unwrap_err().contains("/no/such/spec.ron"));
    }

    #[test]
    fn panel_switches_reach_the_physics() {
        let mut v = Viewer::new(sandbox(), false);
        let ball = v.objects.iter().position(|o| o.name == "bouncy_ball").unwrap();
        let h = v.objects[ball].handle;
        v.scene.world.body_mut(h).settings.gravity = false;
        let y0 = v.scene.world.body(h).transform.position.y;
        for _ in 0..60 { v.scene.world.step(1.0 / 120.0); }
        assert!((v.scene.world.body(h).transform.position.y - y0).abs() < 1e-9, "the switched-off ball floats");
    }
}

#[cfg(test)]
mod interaction_tests {
    //! Real UI interaction through egui_kittest: pointer and button events go through the viewer's own
    //! `eframe::App::ui`, the same path as mouse input in the window (no OS-level mouse is used).
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    fn harness(spec: Session) -> Harness<'static, Viewer> {
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 760.0)).build_eframe(move |_| {
            let mut v = Viewer::new(spec, false);
            v.paused = true; // a running viewer repaints every frame; step frames by hand instead
            v
        });
        h.step();
        h
    }
    fn sandbox() -> Session { load_spec(None).unwrap() }
    /// Click a widget, then run two frames: one to handle the click, one to lay out the result.
    fn click(h: &mut Harness<'_, Viewer>, label: &str) {
        h.get_by_label(label).click();
        h.step();
        h.step();
    }
    fn index(h: &Harness<'_, Viewer>, name: &str) -> usize { h.state().objects.iter().position(|o| o.name == name).unwrap() }
    fn screen_pos(h: &Harness<'_, Viewer>, name: &str) -> Pos2 {
        let v = h.state();
        let b = v.scene.world.body(v.objects[index(h, name)].handle);
        v.camera.project(b.transform.position, v.view_rect).expect("object in view").0
    }
    /// Press at `from`, move to `to`, release: a drag (or a click when from == to).
    fn drag(h: &mut Harness<'_, Viewer>, from: Pos2, to: Pos2) {
        h.hover_at(from);
        h.step();
        h.drag_at(from);
        h.step();
        if from != to {
            for k in 1..=5 { h.hover_at(from + (to - from) * (k as f32 / 5.0)); h.step(); }
        }
        h.drop_at(to);
        h.step();
    }

    #[test]
    fn clicking_an_object_selects_it_and_clicking_empty_space_clears_it() {
        let mut h = harness(sandbox());
        assert!(h.state().view_rect.width() > 500.0, "the 3D view was laid out: {:?}", h.state().view_rect);
        let p = screen_pos(&h, "heavy_ball");
        drag(&mut h, p, p);
        assert_eq!(h.state().selected, Some(index(&h, "heavy_ball")));
        let empty = h.state().view_rect.left_top() + egui::vec2(10.0, 10.0);
        drag(&mut h, empty, empty);
        assert_eq!(h.state().selected, None);
    }

    #[test]
    fn dragging_empty_space_orbits_the_camera() {
        let mut h = harness(sandbox());
        let (yaw, pitch) = (h.state().camera.yaw, h.state().camera.pitch);
        let start = h.state().view_rect.left_top() + egui::vec2(40.0, 40.0);
        drag(&mut h, start, start + egui::vec2(120.0, 30.0));
        assert!(h.state().camera.yaw < yaw - 0.5, "dragging right turns the camera: {yaw} -> {}", h.state().camera.yaw);
        assert!(h.state().camera.pitch > pitch, "dragging down tilts it");
    }

    #[test]
    fn dragging_an_object_throws_it_along_the_drag() {
        let mut h = harness(sandbox());
        let i = index(&h, "bouncy_ball");
        let p = screen_pos(&h, "bouncy_ball");
        drag(&mut h, p, p + egui::vec2(150.0, 0.0));
        let v = h.state();
        let vel = v.scene.world.body(v.objects[i].handle).linear_velocity;
        let (right, _, _) = v.camera.basis();
        assert_eq!(v.selected, Some(i));
        assert!(vel.length() > 1.0, "the ball was thrown: {vel:?}");
        assert!(vel.dot(right) > 0.9 * vel.length() * 0.7, "mostly toward screen-right (plus some lift): {vel:?}");
    }

    #[test]
    fn panel_buttons_and_switches_work() {
        let mut h = harness(sandbox());
        click(&mut h, "Run");
        assert!(!h.state().paused, "Run starts the simulation");
        click(&mut h, "Pause");
        assert!(h.state().paused);
        click(&mut h, "Gravity"); // the world switch (no object is selected, so it is the only one)
        assert!(!h.state().scene.world.settings.gravity);
        let before = h.state().objects.len();
        click(&mut h, "+ Ball");
        assert_eq!(h.state().objects.len(), before + 1);
    }

    #[test]
    fn lesson_steps_and_params_are_driven_from_the_panel() {
        let lesson = load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap();
        let mut h = harness(lesson);
        click(&mut h, "Next");
        assert_eq!(h.state().step, 1);
        assert_eq!(h.state().params["angle"], ParamValue::Number(30.0));
        click(&mut h, "air_drag");
        assert_eq!(h.state().params["air_drag"], ParamValue::Switch(false));
        assert!(!h.state().scene.world.settings.drag, "toggling the param rebuilt the scene with drag off");
        click(&mut h, "Previous");
        assert_eq!(h.state().step, 0);
    }
}

#[cfg(test)]
mod why_tests {
    use super::*;
    use egui_kittest::Harness;

    fn generated(doc: &str, text: &str) -> Session {
        let g = lumen_ingest::ingest_markdown(doc, text).unwrap().graph;
        lumen_gen::generate_auto(&g).unwrap().0
    }

    #[test]
    fn why_shows_sources_for_document_values_and_says_so_for_defaults() {
        let spec = generated("notes.md", include_str!("../../../examples/projectile-notes.md"));
        let g = why_lines(spec.labels.get("Gravity"));
        assert_eq!(g[0], "Sourced");
        assert!(g.iter().any(|l| l.contains("9.81")), "{g:?}");
        assert!(g.iter().any(|l| l.contains("notes.md · line 11")), "{g:?}");
        let ball = why_lines(spec.labels.get("ball"));
        assert_eq!(ball, ["Template", "A default from the template, not from the document."]);
        assert_eq!(why_lines(None), ["No source recorded for this element."]);
    }

    /// PRD §15.1: an unmatched document opens as a Concept Map, and clicking a node shows its source.
    #[test]
    fn clicking_a_concept_map_node_selects_it_and_its_source_is_shown() {
        let spec = generated("poem.md", "# Poetry\n\nRoses are **red**.\n\n## Form\n\nA sonnet has fourteen lines.\n");
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 760.0)).build_eframe(move |_| { let mut v = Viewer::new(spec, false); v.paused = true; v });
        h.step();
        let (i, at) = {
            let v = h.state();
            assert!(v.objects.is_empty() && v.map.nodes.len() == 3, "a map (Poetry, red, Form), nothing to simulate");
            let i = v.map.nodes.iter().position(|n| n.label == "Form").unwrap();
            (i, v.camera.project(v.map.nodes[i].pos, v.view_rect).unwrap().0)
        };
        h.hover_at(at); h.step(); h.drag_at(at); h.step(); h.drop_at(at); h.step(); h.step();
        let v = h.state();
        assert_eq!(v.selected_node, Some(i));
        let why = why_lines(v.spec.labels.get(&v.map.nodes[i].id));
        assert!(why.iter().any(|l| l.contains("poem.md · line 5")), "{why:?}");
    }

    #[test]
    fn links_point_from_node_to_node() {
        let d = Vec3::new(1.0, 2.0, -0.5);
        let q = rotation_from_y(d);
        assert!(((q * Vec3::new(0.0, 1.0, 0.0)) - d.normalized()).length() < 1e-12);
        assert!(((rotation_from_y(Vec3::new(0.0, -3.0, 0.0)) * Vec3::new(0.0, 1.0, 0.0)) - Vec3::new(0.0, -1.0, 0.0)).length() < 1e-12);
    }
}

#[cfg(test)]
mod keyboard_tests {
    //! Every mouse action has a keyboard path (PRD §6.6), driven through the real UI with egui_kittest.
    use super::*;
    use egui::Key;
    use egui_kittest::Harness;

    fn harness(spec: Session) -> Harness<'static, Viewer> {
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 760.0)).build_eframe(move |_| { let mut v = Viewer::new(spec, false); v.paused = true; v });
        h.step();
        h
    }
    fn key(h: &mut Harness<'_, Viewer>, k: Key) { h.key_press(k); h.step(); }

    #[test]
    fn tab_selects_arrows_move_and_t_enter_throws() {
        let mut h = harness(load_spec(None).unwrap());
        key(&mut h, Key::Tab);
        let i = h.state().selected.expect("Tab selects the first movable object");
        let start = h.state().scene.world.body(h.state().objects[i].handle).transform.position;
        key(&mut h, Key::ArrowRight);
        key(&mut h, Key::PageUp);
        let moved = h.state().scene.world.body(h.state().objects[i].handle).transform.position;
        assert!(((moved - start) - Vec3::new(0.25, 0.25, 0.0)).length() < 1e-12, "moved {:?}", moved - start);
        key(&mut h, Key::T);
        for _ in 0..4 { key(&mut h, Key::ArrowRight); }
        key(&mut h, Key::Enter);
        let v = h.state().scene.world.body(h.state().objects[i].handle).linear_velocity;
        assert!(v.length() > 0.5 && h.state().key_throw.is_none(), "thrown: {v:?}");
        key(&mut h, Key::Tab);
        assert_ne!(h.state().selected, Some(i), "Tab moves on");
        key(&mut h, Key::Escape);
        assert_eq!(h.state().selected, None);
    }

    #[test]
    fn space_pauses_brackets_change_the_focused_param_and_n_steps() {
        let lesson = load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap();
        let mut h = harness(lesson);
        key(&mut h, Key::Space);
        assert!(!h.state().paused);
        key(&mut h, Key::Space);
        assert!(h.state().paused);
        assert_eq!(h.state().params["angle"], ParamValue::Number(45.0));
        key(&mut h, Key::CloseBracket);
        assert_eq!(h.state().params["angle"], ParamValue::Number(46.0), "] adds one slider step");
        key(&mut h, Key::P);
        key(&mut h, Key::OpenBracket);
        assert_eq!(h.state().params["speed"], ParamValue::Number(11.5), "P moved focus to speed; [ takes a step off");
        key(&mut h, Key::N);
        assert_eq!(h.state().step, 1);
        key(&mut h, Key::B);
        assert_eq!(h.state().step, 0);
    }

    #[test]
    fn with_nothing_selected_arrows_orbit_and_plus_minus_zoom() {
        let mut h = harness(load_spec(None).unwrap());
        let (yaw, dist) = (h.state().camera.yaw, h.state().camera.distance);
        key(&mut h, Key::ArrowLeft);
        key(&mut h, Key::Minus);
        assert!(h.state().camera.yaw > yaw && h.state().camera.distance > dist);
    }
}

#[cfg(test)]
mod wave_view_tests {
    use super::*;

    fn spec(setup: &str) -> Session {
        Session::from_ron(&format!(r#"Session(version: 1, seed: 0, title: "W", archetype: "waves", level: Intro, entities: [Wave(id: "w", setup: {setup})])"#)).unwrap()
    }

    #[test]
    fn hovering_a_data_point_names_its_row() {
        let spec = Session::from_ron(r#"Session(version: 1, seed: 0, title: "D", archetype: "data_landscape", level: Intro, entities: [Surface(id: "data", source: Dataset("m.csv"))])"#).unwrap();
        let mut v = Viewer::new(spec, false);
        let cols: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let rows: Vec<Vec<String>> = [["1", "2", "3"], ["4", "5", "6"]].iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect();
        v.set_table("m.csv", &cols, &rows, 1).unwrap();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let target = v.landscape.as_ref().unwrap().points[1].pos;
        let (at, _) = v.camera.project(target, rect).unwrap();
        assert!(v.pick_point(at + egui::vec2(3.0, 0.0), rect).unwrap().info.starts_with("m.csv row 2 (line 3)"));
        assert!(v.drawables().len() >= 2 + 3, "points and axes are drawn");
    }

    #[test]
    fn readouts_match_the_physics() {
        assert!(wave_readout(&WaveSetup::String { length: 2.0, mode: 3.0, speed: 4.0 }).contains("wavelength 2L/n = 1.333 m, frequency n·c/(2L) = 3.000 Hz, 2 node(s)"));
        assert!(wave_readout(&WaveSetup::TwoSource { wavelength: 6e-7, separation: 2e-4, screen: 1.0 }).contains("3.000 mm"));
        assert!(wave_readout(&WaveSetup::Refraction { n1: 1.0, n2: 1.5, angle_deg: 30.0 }).contains("θ2 = 19.5°"));
        assert!(wave_readout(&WaveSetup::Refraction { n1: 1.5, n2: 1.0, angle_deg: 60.0 }).contains("total internal reflection"));
        let (inc, (out, reflected)) = refraction_rays(1.0, 1.5, 30.0);
        assert!(!reflected && (inc.x - 1.5 * out.x).abs() < 1e-12, "n1 sin θ1 = n2 sin θ2");
    }

    #[test]
    fn each_wave_setup_draws_and_the_string_moves() {
        for (setup, at_least) in [("String(length: 2.0, mode: 2, speed: 4.0)", 200), ("TwoSource(wavelength: 5e-7, separation: 1e-4, screen: 1.0)", 160), ("Refraction(n1: 1.0, n2: 1.5, angle_deg: 40)", 4)] {
            let mut v = Viewer::new(spec(setup), false);
            let first = v.drawables();
            assert!(first.len() >= at_least, "{setup}: {} drawables", first.len());
            if setup.starts_with("String") {
                v.scene.advance(0.1);
                let moved = v.drawables().iter().zip(&first).any(|(a, b)| (a.transform.position - b.transform.position).length() > 1e-6);
                assert!(moved, "the string animates");
            }
        }
    }
}


#[cfg(test)]
mod m1_interaction_tests {
    //! Pan, trackpad, scroll-to-parameter, drag-to-move, timeline, save and screenshot (PRD §6.3).
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    fn harness(spec: Session) -> Harness<'static, Viewer> {
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 760.0)).build_eframe(move |_| { let mut v = Viewer::new(spec, false); v.paused = true; v });
        h.step();
        h
    }
    fn generated(text: &str) -> Session {
        lumen_gen::generate_auto(&lumen_ingest::ingest_markdown("n.md", text).unwrap().graph).unwrap().0
    }
    fn pos(h: &Harness<'_, Viewer>, name: &str) -> (usize, Pos2) {
        let v = h.state();
        let i = v.objects.iter().position(|o| o.name == name).unwrap();
        (i, v.camera.project(v.scene.world.body(v.objects[i].handle).transform.position, v.view_rect).unwrap().0)
    }
    fn wheel(h: &mut Harness<'_, Viewer>, at: Pos2, unit: egui::MouseWheelUnit, delta: egui::Vec2, source: egui::MouseWheelSource) {
        h.hover_at(at);
        h.step();
        h.event(egui::Event::MouseWheel { unit, delta, phase: egui::TouchPhase::Move, source, modifiers: egui::Modifiers::NONE });
        h.step();
    }

    #[test]
    fn shift_drag_and_two_fingers_pan_while_wheel_and_pinch_zoom() {
        let mut h = harness(load_spec(None).unwrap());
        let start = h.state().view_rect.left_top() + egui::vec2(40.0, 40.0);
        let (yaw, target) = (h.state().camera.yaw, h.state().camera.target);
        h.hover_at(start); h.step();
        h.event_modifiers(egui::Event::PointerButton { pos: start, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::SHIFT }, egui::Modifiers::SHIFT);
        h.step();
        for k in 1..=5 { h.event_modifiers(egui::Event::PointerMoved(start + egui::vec2(20.0 * k as f32, 0.0)), egui::Modifiers::SHIFT); h.step(); }
        h.event_modifiers(egui::Event::PointerButton { pos: start + egui::vec2(100.0, 0.0), button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::SHIFT }, egui::Modifiers::SHIFT);
        h.step();
        assert_eq!(h.state().camera.yaw, yaw, "shift-drag does not orbit");
        assert!((h.state().camera.target - target).length() > 0.5, "shift-drag pans");

        let target = h.state().camera.target;
        wheel(&mut h, start, egui::MouseWheelUnit::Point, egui::vec2(0.0, 80.0), egui::MouseWheelSource::Trackpad);
        assert!((h.state().camera.target - target).length() > 0.3, "two fingers pan");
        let d = h.state().camera.distance;
        wheel(&mut h, start, egui::MouseWheelUnit::Line, egui::vec2(0.0, 3.0), egui::MouseWheelSource::Wheel);
        assert!(h.state().camera.distance < d, "a mouse wheel zooms in");
        let d = h.state().camera.distance;
        h.event(egui::Event::Zoom(0.5)); h.step();
        assert!(h.state().camera.distance > d * 1.5, "pinching out zooms out: {d} -> {}", h.state().camera.distance);
    }

    #[test]
    fn scrolling_over_the_selected_ball_changes_its_launch_speed() {
        let lesson = load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap();
        let mut h = harness(lesson);
        let (i, at) = pos(&h, "ball");
        h.state_mut().selected = Some(i);
        let name = h.state().param_for(i).map(|k| h.state().spec.params[k].name().to_string()).unwrap();
        let before = h.state().params[&name];
        wheel(&mut h, at, egui::MouseWheelUnit::Line, egui::vec2(0.0, 2.0), egui::MouseWheelSource::Wheel);
        assert_ne!(h.state().params[&name], before, "scroll changed {name}");
        assert!(h.state().spec.bindings[&name].starts_with("ball."), "the slider bound to the ball");
        assert_eq!(h.state().selected.map(|i| h.state().objects[i].name.clone()).as_deref(), Some("ball"), "still selected after the rebuild");
    }

    #[test]
    fn dragging_a_pendulum_bob_moves_it_and_it_swings_on_from_the_release() {
        let mut h = harness(generated("# Pendulum\n\nA pendulum of length L = 2 m swings with $T = 2\\pi\\sqrt{\\frac{L}{g}}$.\n"));
        let (i, from) = pos(&h, "bob");
        h.hover_at(from); h.step();
        h.drag_at(from); h.step();
        for k in 1..=6 { h.hover_at(from + egui::vec2(-25.0 * k as f32, 0.0)); h.step(); }
        let held = h.state().scene.world.body(h.state().objects[i].handle).transform.position;
        let (now_i, now) = pos(&h, "bob");
        assert_eq!(now_i, i);
        assert!((now.x - (from.x - 150.0)).abs() < 2.0, "the bob follows the pointer: {from:?} -> {now:?}");
        h.drop_at(from + egui::vec2(-150.0, 0.0)); h.step();
        assert!(h.state().scene.world.body(h.state().objects[i].handle).linear_velocity.length() > 0.1, "released with the drag's speed");
        h.state_mut().paused = false;
        for _ in 0..30 { h.step(); }
        let later = h.state().scene.world.body(h.state().objects[i].handle).transform.position;
        assert!((later - held).length() > 0.05, "it swings after release");
        let pivot = h.state().objects.iter().find(|o| o.name == "pivot").map(|o| h.state().scene.world.body(o.handle).transform.position).unwrap();
        assert!(((later - pivot).length() - 2.0).abs() < 0.01, "the rod still holds it at 2 m");
    }

    #[test]
    fn the_timeline_rewinds_to_an_earlier_moment() {
        let mut v = Viewer::new(load_spec(None).unwrap(), false);
        for _ in 0..30 { v.alpha = v.scene.advance(1.0 / 60.0); v.sim_time += 1.0 / 60.0; v.record(); }
        let early = v.scene.world.body(v.objects[1].handle).transform.position;
        let hash_at_10 = { let mut w = Viewer::new(load_spec(None).unwrap(), false); for _ in 0..10 { w.scene.advance(1.0 / 60.0); } w.scene.state_hash() };
        for _ in 0..60 { v.scene.advance(1.0 / 60.0); v.sim_time += 1.0 / 60.0; v.record(); }
        v.rewind(9);
        assert_eq!(v.scene.state_hash(), hash_at_10, "frame 10 restored exactly");
        assert_eq!(v.history.len(), 90, "later frames kept while scrubbing");
        assert!((v.sim_time - 10.0 / 60.0).abs() < 1e-9);
        v.scene.advance(1.0 / 60.0); v.record();
        assert_eq!(v.history.len(), 11, "running on from frame 10 drops the old future");
        let _ = early;
    }

    #[test]
    fn saved_specs_keep_param_values_and_switches_and_load_back() {
        let lesson = load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap();
        let mut v = Viewer::new(lesson, false);
        let k = v.spec.params.iter().position(|p| matches!(p, Param::Slider { .. })).unwrap();
        v.nudge_param(k, 3.0);
        v.scene.world.settings.drag = false;
        let ball = v.objects.iter().position(|o| o.name == "ball").unwrap();
        v.scene.world.body_mut(v.objects[ball].handle).settings.rotation = false;
        let saved = Session::from_ron(&v.current_spec().to_ron()).expect("saved RON loads");
        let name = v.spec.params[k].name();
        assert!(matches!(&saved.params[k], Param::Slider { default, .. } if ParamValue::Number(*default) == v.params[name]));
        assert!(!saved.physics.settings.unwrap().drag);
        let Some(Entity::Body(b)) = saved.entities.iter().find(|e| e.id() == "ball") else { panic!() };
        assert!(!b.settings.unwrap().rotation);
        let rebuilt = build(&saved, &defaults(&saved)).unwrap();
        assert!(!rebuilt.world.settings.drag, "the saved switch is applied on load");
        assert_eq!(saved, Session::from_ron(&saved.to_ron()).unwrap(), "RON round trip");
    }

    #[test]
    fn only_one_gravity_slider_when_a_param_drives_gravity() {
        let mut h = harness(generated("# Free fall\n\nA ball dropped from height h = 5 m falls under gravity, $h = \\frac{1}{2} g t^2$.\n"));
        assert!(h.state().gravity_is_a_param());
        assert!(h.query_by_label_contains("gravity m/s²").is_none(), "the World panel slider is hidden");
        h.step();
    }

    #[test]
    fn png_files_are_written() {
        let dir = std::env::temp_dir().join(format!("lumen-png-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.png");
        write_png(&path, &egui::ColorImage::new([3, 2], vec![Color32::RED; 6])).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(u32::from_be_bytes(bytes[16..20].try_into().unwrap()), 3, "width in the IHDR chunk");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn particles_and_rods_are_drawn() {
        let s = Session::from_ron(r#"Session(version: 1, seed: 1, title: "P", archetype: "mechanics", level: Intro,
            entities: [Particles(id: "spray", count: 300, emitter: Point(0, 0.5, 0)),
                       Body(id: "pivot", shape: Sphere(0.05), mass: 1, fixed: true, position: (0, 3, 0)), Body(id: "bob", shape: Sphere(0.1), mass: 1, position: (1, 3, 0))],
            rules: [Gravity(9.81), Rod(a: "pivot", b: "bob", length: 1.0)])"#).unwrap();
        let v = Viewer::new(s, false);
        let items = v.drawables();
        assert!(items.len() > 300 + 2, "{} drawables", items.len());
        assert!(items.iter().any(|d| matches!(d.shape, Shape::Capsule { half_height, .. } if (half_height - 0.5).abs() < 1e-9)), "a 1 m rod");
    }

#[cfg(test)]
mod keyboard_m1_tests {
    use super::*;
    use egui::Key;
    use egui_kittest::Harness;

    fn harness(spec: Session) -> Harness<'static, Viewer> {
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 760.0)).build_eframe(move |_| { let mut v = Viewer::new(spec, false); v.paused = true; v });
        h.step();
        h
    }

    #[test]
    fn shift_arrows_pan_and_comma_period_step_the_timeline() {
        let mut h = harness(load_spec(None).unwrap());
        let (target, yaw) = (h.state().camera.target, h.state().camera.yaw);
        h.key_press_modifiers(egui::Modifiers::SHIFT, Key::ArrowRight); h.step();
        assert!((h.state().camera.target - target).length() > 0.1, "Shift+Right pans");
        assert_eq!(h.state().camera.yaw, yaw, "without orbiting");
        { let v = h.state_mut(); for _ in 0..20 { v.scene.advance(1.0 / 60.0); v.sim_time += 1.0 / 60.0; v.record(); } }
        let t_end = h.state().sim_time;
        h.key_press(Key::Comma); h.step();
        h.key_press(Key::Comma); h.step();
        assert!(h.state().sim_time < t_end && h.state().paused, "two frames back, paused");
        h.key_press(Key::Period); h.step();
        assert_eq!(h.state().cursor, Some(18), "one forward again (frames 0..=19)");
    }

    #[test]
    fn f6_hands_the_keyboard_to_the_panel_and_back() {
        let mut h = harness(load_spec(None).unwrap());
        h.key_press(Key::F6); h.step(); h.step();
        assert!(h.state().keys_in_panel);
        let paused = h.state().paused;
        h.key_press(Key::R); h.step(); // viewer shortcuts are off while the panel has the keyboard
        assert_eq!(h.state().paused, paused);
        assert!(h.state().selected.is_none());
        h.key_press(Key::Tab); h.step(); // egui moves focus between widgets instead of selecting objects
        assert!(h.state().selected.is_none(), "Tab did not select an object");
        h.key_press(Key::F6); h.step();
        assert!(!h.state().keys_in_panel);
        h.key_press(Key::Tab); h.step();
        assert!(h.state().selected.is_some(), "back in the 3D view, Tab selects again");
    }
}

#[cfg(test)]
mod why_everywhere_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    fn shown(spec: Session) -> Harness<'static, Viewer> {
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_eframe(move |_| { let mut v = Viewer::new(spec, false); v.paused = true; v });
        h.step();
        h
    }

    /// PRD §6.3 "Why?" on any element: wave setups and data landscapes show their sources too.
    #[test]
    fn waves_and_landscapes_show_their_sources() {
        let notes = "# Interference\n\nTwo slits make fringes, $d \\sin\\theta = m \\lambda$. Here lambda = 600 nm and d = 0.2 mm.\n";
        let spec = lumen_gen::generate(&lumen_ingest::ingest_markdown("n.md", notes).unwrap().graph, "waves").unwrap();
        let h = shown(spec);
        assert!(h.query_by_label_contains("A default from the template").is_some(), "the wave setup's trust label is explained");
        let csv = lumen_ingest::ingest_csv("m.csv", "x,y,z\n1,2,3\n4,5,6\n").unwrap();
        let spec = lumen_gen::generate(&csv.graph, "data_landscape").unwrap();
        let mut h = shown(spec);
        h.state_mut().set_table("m.csv", &csv.tables[0].columns, &csv.tables[0].rows, csv.tables[0].header_line).unwrap();
        h.step();
        assert!(h.query_by_label_contains("m.csv · row").is_some(), "the dataset's source row is cited");
    }
}

#[cfg(test)]
mod open_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use std::sync::{Arc, Mutex};

    #[derive(Debug)]
    struct Dropped(std::path::PathBuf);
    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &std::path::Path { &self.0 }
        fn bytes(&self) -> Result<Vec<u8>, String> { Ok(Vec::new()) }
    }

    /// A viewer whose loader records its calls and returns a waves Spec with an offer (or an error for "bad").
    /// Loader calls: (path, archetype asked for).
    type Calls = Arc<Mutex<Vec<(String, Option<String>)>>>;

    fn harness(calls: Calls) -> Harness<'static, Viewer> {
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_eframe(move |_| {
            let mut v = Viewer::new(load_spec(None).unwrap(), false);
            v.paused = true;
            let calls = calls.clone();
            v.loader = Some(Box::new(move |p, a| {
                calls.lock().unwrap().push((p.display().to_string(), a.map(String::from)));
                if p.ends_with("bad.md") { return Err("unreadable".into()); }
                let spec = Session::from_ron(&format!(r#"Session(version: 1, seed: 0, title: "Opened {}", archetype: "waves", level: Intro,
                    entities: [Wave(id: "s", setup: String(length: 2.0, mode: 2, speed: 4.0))])"#, a.unwrap_or("auto"))).unwrap();
                Ok(Loaded { spec, table: None, offer: vec![("waves".into(), 0.3), ("mechanics".into(), 0.25)], archetype: a.unwrap_or("waves").into(), graph: None, bundle: None })
            }));
            v.picker = Some(Box::new(|| Some("picked.md".into())));
            v
        });
        h.step();
        h
    }

    #[test]
    fn dropping_a_file_opens_it_and_the_offer_lets_the_user_pick() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut h = harness(calls.clone());
        h.input_mut().dropped_files.push(Arc::new(Dropped("notes/waves.md".into())));
        h.step(); h.step();
        assert_eq!(h.state().spec.title, "Opened auto");
        assert_eq!(h.state().save_path, std::path::PathBuf::from("notes/waves.session.ron"), "saves next to the document");
        assert!(h.query_by_label_contains("Not sure which simulation fits").is_some());
        h.get_by_label_contains("Mechanics (0.25)").click();
        h.step(); h.step();
        assert_eq!(h.state().spec.title, "Opened mechanics", "the chosen archetype was generated");
        assert_eq!(calls.lock().unwrap().last().unwrap(), &("notes/waves.md".to_string(), Some("mechanics".to_string())));
        assert!(h.state().loader.is_some(), "the loader survives the reload");
    }

    #[test]
    fn cmd_o_uses_the_picker_and_errors_keep_the_current_session() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut h = harness(calls.clone());
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::O); h.step(); h.step();
        assert_eq!(calls.lock().unwrap()[0].0, "picked.md");
        let title = h.state().spec.title.clone();
        h.state_mut().open(std::path::Path::new("bad.md"), None);
        h.step();
        assert_eq!(h.state().spec.title, title, "a failed open keeps the session");
        assert!(h.query_by_label_contains("Could not open bad.md").is_some());
    }
}

#[cfg(test)]
mod wait_for_tests {
    use super::*;
    use egui::Key;
    use egui_kittest::Harness;

    const LESSON: &str = r#"Session(version: 1, seed: 0, title: "Waits", archetype: "mechanics", level: Intro,
        entities: [Body(id: "floor", shape: Box(10, 1, 10), mass: 0, fixed: true, position: (0, -0.5, 0)),
                   Body(id: "ball", shape: Sphere(0.3), mass: 1, position: (0, 3, 0))],
        rules: [Gravity(9.81)],
        params: [Slider(name: "g", unit: "m/s^2", range: (0, 20), default: 9.81, step: 0.5)],
        bindings: {"g": "world.gravity"},
        steps: [Step(text: "Select the ball.", wait_for: Some(Click("ball"))),
                Step(text: "Change gravity.", wait_for: Some(ParamChanged("g"))),
                Step(text: "Watch for a second.", wait_for: Some(Seconds(1))),
                Step(text: "Done.")])"#;

    #[test]
    fn steps_wait_for_a_click_a_param_change_and_time() {
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_eframe(|_| { let mut v = Viewer::new(Session::from_ron(LESSON).unwrap(), false); v.paused = true; v });
        h.step();
        assert_eq!(h.state().step, 0);
        h.key_press(Key::Tab); h.step(); h.step();
        assert_eq!(h.state().step, 1, "selecting the ball (by keyboard) moved on");
        h.key_press(Key::CloseBracket); h.step(); h.step();
        assert_eq!(h.state().step, 2, "changing g moved on");
        { let v = h.state_mut(); v.paused = false; }
        for _ in 0..90 { h.step(); }
        assert_eq!(h.state().step, 3, "after a second of simulation, the last step");
    }

    #[test]
    fn the_validator_rejects_waits_for_things_that_do_not_exist() {
        let bad = LESSON.replace(r#"Click("ball")"#, r#"Click("nope")"#).replace(r#"ParamChanged("g")"#, r#"ParamChanged("h")"#);
        let v = lumen_core::validate(&Session::from_ron(&bad).unwrap());
        assert!(v.errors.iter().any(|e| e.path == "steps[0].wait_for"));
        assert!(v.errors.iter().any(|e| e.path == "steps[1].wait_for"));
    }
}

#[cfg(test)]
mod plot_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    #[test]
    fn plottable_equations_become_curves_or_surfaces() {
        let ke = landscape::from_function(r"E_k = \frac{1}{2} m v^2").unwrap();
        assert_eq!(ke.axes, ["m".to_string(), "E_k".into(), "v".into()]);
        assert_eq!(ke.points.len(), 41 * 41);
        let top = ke.points.iter().max_by(|a, b| a.pos.y.total_cmp(&b.pos.y)).unwrap();
        assert!(top.info.contains("m = 4.00, v = 4.00, E_k = 32.000"), "{}", top.info);
        assert_eq!(landscape::from_function(r"v = g t").unwrap().points.len(), 41 * 41, "two variables: a surface");
        let curve = landscape::from_function(r"y = 9.81 t^2 / 2").unwrap();
        assert_eq!(curve.points.len(), 160, "one variable: a curve");
        assert_eq!(curve.axes[0], "t");
        assert!(landscape::from_function(r"F = m a b c").is_err(), "three free variables are not plottable");
    }

    #[test]
    fn a_concept_map_equation_can_be_plotted_and_put_away() {
        let notes = "# Energy\n\nKinetic energy is $E_k = \\frac{1}{2} m v^2$ for a moving body.\n";
        let spec = lumen_gen::generate(&lumen_ingest::ingest_markdown("e.md", notes).unwrap().graph, "concept_map").unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_eframe(move |_| { let mut v = Viewer::new(spec, false); v.paused = true; v });
        h.step();
        let eq = h.state().map.nodes.iter().position(|n| n.kind == "Equation").unwrap();
        h.state_mut().selected_node = Some(eq);
        h.step();
        let nodes_before = h.state().drawables().len();
        h.get_by_label("Plot it").click(); h.step(); h.step();
        assert!(h.state().landscape.is_some() && h.state().plotting.is_some());
        assert!(h.state().drawables().iter().all(|d| !matches!(d.shape, Shape::Sphere { radius } if radius == node_radius("Concept"))), "map nodes are hidden");
        h.get_by_label("Back to the map").click(); h.step(); h.step();
        assert!(h.state().landscape.is_none() && h.state().plotting.is_none());
        assert_eq!(h.state().drawables().len(), nodes_before, "the map is back");
    }
}

#[cfg(test)]
mod latency_tests {
    use super::*;

    #[test]
    fn input_frame_times_give_median_and_p99() {
        let mut v = Viewer::new(load_spec(None).unwrap(), false);
        assert!(v.input_latency_ms().is_none());
        for k in 1..=100 { v.record_input_frame(k as f32 / 1000.0); }
        let (p50, p99, n) = v.input_latency_ms().unwrap();
        assert_eq!(n, 100);
        assert!((p50 - 51.0).abs() < 1e-3 && (p99 - 100.0).abs() < 1e-3, "{p50} {p99}");
        for _ in 0..700 { v.record_input_frame(0.002); }
        assert_eq!(v.input_latency_ms().unwrap().2, 600, "keeps the last 600");
    }
}
}

#[cfg(test)]
mod event_tests {
    use super::*;
    use egui_kittest::Harness;

    /// What the user does is recorded for an agent watching the session.
    #[test]
    fn parameter_changes_and_selections_are_recorded_as_events() {
        let lesson = load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_eframe(move |_| { let mut v = Viewer::new(lesson, false); v.paused = true; v });
        h.step();
        h.key_press(egui::Key::Tab); h.step();
        h.key_press(egui::Key::CloseBracket); h.step();
        let events = h.state_mut().take_events();
        assert!(events.iter().any(|e| matches!(e, ViewerEvent::Selected { id } if id == "ball")), "{events:?}");
        assert!(events.iter().any(|e| matches!(e, ViewerEvent::ParamChanged { .. })), "{events:?}");
        assert!(h.state_mut().take_events().is_empty(), "taken once");
    }
}

#[cfg(test)]
mod editor_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    fn lesson() -> Session { load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap() }

    fn harness() -> Harness<'static, Viewer> {
        let spec = lesson();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_| { let mut v = Viewer::new(spec, false); v.paused = true; v });
        h.step();
        h
    }

    fn click(h: &mut Harness<'_, Viewer>, label: &str) { h.get_by_label(label).click(); h.step(); h.step(); }

    fn editor<'a>(h: &'a mut Harness<'_, Viewer>) -> &'a mut editor::Editor { h.state_mut().editor.as_mut().expect("the editor is open") }

    /// PRD-3 §7: the editor cannot apply or save a Spec that fails validation.
    #[test]
    fn the_editor_refuses_an_invalid_spec_and_applies_a_valid_one() {
        let mut h = harness();
        click(&mut h, "Edit session");
        let original = h.state().spec.clone();

        editor(&mut h).set_json("{ not json".into());
        assert!(!editor(&mut h).is_valid());
        h.step();
        click(&mut h, "Apply");
        assert_eq!(h.state().spec, original, "unparsable JSON is not applied");

        // Parses, but fails validation: the slider default is outside its range.
        editor(&mut h).edit(|s| if let Some(Param::Slider { range, default, .. }) = s.params.iter_mut().find(|p| matches!(p, Param::Slider { .. })) { *default = range.1 + 100.0; });
        assert!(!editor(&mut h).is_valid());
        h.step();
        click(&mut h, "Apply");
        assert_eq!(h.state().spec, original, "an invalid Spec is not applied");

        let mut json = original.clone();
        json.title = "Edited as JSON".into();
        editor(&mut h).set_json(json.to_json());
        assert!(editor(&mut h).is_valid());
        h.step();
        click(&mut h, "Apply");
        assert_eq!(h.state().spec.title, "Edited as JSON");
        assert!(h.state().editor.is_some(), "the editor stays open after Apply");
        click(&mut h, "Close");
        assert!(h.state().editor.is_none());
    }

    /// US7: an educator fixes a parameter, step text and a source, saves, and the edits persist and re-validate.
    #[test]
    fn edits_saved_from_the_editor_persist_and_revalidate() {
        let dir = std::env::temp_dir().join(format!("lumen-editor-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("lesson.session.ron");
        let mut h = harness();
        h.state_mut().save_path = path.clone();
        click(&mut h, "Edit session");
        editor(&mut h).edit(|s| {
            s.steps[0].text = "Corrected first step.".into();
            if let Some(Param::Slider { range, unit, .. }) = s.params.iter_mut().find(|p| matches!(p, Param::Slider { .. })) { range.1 += 10.0; *unit = "rad".into(); }
            // The trust label and source link of "angle" (the lesson has none: the educator adds one).
            let l = s.labels.get_mut("angle").unwrap();
            l.trust = Trust::Sourced;
            l.provenance.push(lumen_core::spec::Provenance { doc: "notes.md".into(), locator: Locator::Line { file: "notes.md".into(), line: 3 }, quote: "corrected quote".into() });
        });
        assert!(editor(&mut h).is_valid(), "{:?}", editor(&mut h).issues());
        h.step();
        click(&mut h, "Apply and save");
        let saved = load_spec(Some(path.to_str().unwrap())).expect("the saved session loads");
        assert!(lumen_core::validate(&saved).is_ok(), "and re-validates");
        assert_eq!(saved.steps[0].text, "Corrected first step.");
        assert!(saved.params.iter().any(|p| matches!(p, Param::Slider { unit, .. } if unit == "rad")));
        assert_eq!(saved.labels["angle"].trust, Trust::Sourced);
        assert_eq!(saved.labels["angle"].provenance[0].quote, "corrected quote");
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod correction_ui_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};
    use lumen_core::correct::{Correction, Fix};

    /// PRD-2 §6.1: the user fixes an extracted equation in the Source tab; the fix is saved beside the document
    /// and the reopened document (re-ingested) has it.
    #[test]
    fn a_source_correction_is_saved_beside_the_document_and_reapplied_on_reopen() {
        let dir = std::env::temp_dir().join(format!("lumen-ui-corrections-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let doc = dir.join("notes.md");
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/pendulum-notes.md"), &doc).unwrap();
        let loader: Loader = Box::new(|p, a| {
            let i = lumen_ingest::ingest_path(p).map_err(|e| e.to_string())?;
            let spec = match a { Some(a) => lumen_gen::generate(&i.graph, a).map_err(|e| e.to_string())?, None => lumen_gen::generate_auto(&i.graph).map_err(|e| e.to_string())?.0 };
            Ok(Loaded { spec, table: None, offer: Vec::new(), archetype: a.unwrap_or("mechanics").into(), graph: Some(i.graph), bundle: None })
        });
        let first = loader(&doc, None).unwrap();
        let eq = first.graph.as_ref().unwrap().nodes.iter().find(|n| n.equation.is_some()).unwrap().clone();
        let (doc2, mut loader) = (doc.clone(), Some(loader));
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_| {
            let mut v = Viewer::new(first.spec.clone(), false);
            v.loader = loader.take();
            v.show(&doc2, first);
            v.paused = true;
            v
        });
        h.step();
        h.get_by_label("Edit session").click(); h.step(); h.step();
        h.get_by_label("Document").click(); h.step(); h.step();
        h.state_mut().editor.as_mut().unwrap().correct(Correction { node: eq.id.clone(), was: eq.label.clone(), fix: Fix::Equation("T = 2\\pi\\sqrt{L/g}".into()) });
        h.step();
        h.get_by_label("Save corrections and reopen").click(); h.step(); h.step();

        assert!(lumen_ingest::corrections_path(&doc).exists(), "saved beside the document");
        let reopened = h.state().doc.as_ref().unwrap().graph.as_ref().unwrap();
        let fixed = reopened.nodes.iter().find(|n| n.id == eq.id).unwrap().equation.as_ref().unwrap();
        assert_eq!(fixed.latex, "T = 2\\pi\\sqrt{L/g}");
        assert!(h.state().editor.is_none(), "the editor closes on reopen");
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod equation_view_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    pub(crate) fn oscillator() -> Session {
        let g = lumen_ingest::ingest_markdown("spring.md", "# Spring\n\n$$\\frac{d^2 x}{dt^2} = -\\frac{k}{m} x$$\n\nwith $k = 4$ N/m and $m = 1$ kg.\n").unwrap().graph;
        lumen_gen::generate(&g, "equation").unwrap()
    }

    /// PRD-3 §7: a document's differential equation runs in the viewer, plotted, with its panel.
    #[test]
    fn a_documents_equation_runs_and_is_plotted() {
        let spec = oscillator();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_| Viewer::new(spec.clone(), false));
        for _ in 0..30 { h.step(); }
        assert!(h.state().scene.equations[0].time() > 0.0, "it runs");
        h.get_by_label("Equations");
        assert!(h.state().drawables().len() > 20, "the plot is drawn");
        h.state_mut().paused = true;
        let t = h.state().scene.equations[0].time();
        h.state_mut().rewind(0);
        assert!(h.state().scene.equations[0].time() < t, "the timeline replays equations too");
    }
}

#[cfg(test)]
mod archetype_view_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    pub(crate) fn session(archetype: &str) -> Session {
        let g = lumen_ingest::ingest_markdown("doc.md", "# Notes\n\nSome physics.\n").unwrap().graph;
        lumen_gen::generate(&g, archetype).unwrap()
    }

    /// Every M3 archetype runs in the viewer, draws, and shows its readout.
    #[test]
    fn each_new_archetype_runs_and_draws() {
        for a in ["electromagnetism", "thermodynamics", "circuits", "kinetics", "quantum"] {
            let spec = session(a);
            let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_| Viewer::new(spec.clone(), false));
            let before = h.state().scene.state_hash();
            for _ in 0..20 { h.step(); }
            assert_ne!(h.state().scene.state_hash(), before, "{a} runs");
            assert!(!h.state().drawables().is_empty(), "{a} draws");
            if a != "electromagnetism" { h.get_by_label("Model"); }
        }
    }
}

#[cfg(test)]
mod learning_tools_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    fn harness(spec: Session) -> Harness<'static, Viewer> {
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1400.0)).build_eframe(move |_| { let mut v = Viewer::new(spec.clone(), false); v.paused = true; v });
        h.step();
        h
    }
    fn click(h: &mut Harness<'_, Viewer>, label: &str) { h.get_by_label(label).click(); h.step(); h.step(); }
    fn key(h: &mut Harness<'_, Viewer>, k: egui::Key) { h.key_press(k); h.step(); }

    /// PRD-3 §7: quizzes are checked in the panel; numeric answers come from the session's own values.
    #[test]
    fn quizzes_are_checked() {
        let spec = crate::archetype_view_tests::session("electromagnetism");
        let Quiz::Numeric { answer, .. } = spec.quizzes[0].clone() else { panic!("a numeric quiz first") };
        assert!((answer - 2.0).abs() < 1e-9, "r = mv/(qB) with the defaults");
        let mut h = harness(spec);
        h.get_by_label("Check yourself");
        click(&mut h, "halves");
        h.get_all_by_label("Check").nth(1).expect("the multiple-choice Check").click(); h.step(); h.step();
        h.get_by_label("Right.");
        h.state_mut().quiz[0].text = "2.0".into();
        h.get_all_by_label("Check").next().expect("the numeric Check").click(); h.step(); h.step();
        assert_eq!(h.state().quiz[0].result, Some(true));
    }

    /// Predict-then-reveal: the run restarts only after a prediction is written.
    #[test]
    fn predict_then_reveal() {
        let mut h = harness(crate::equation_view_tests::oscillator());
        h.get_by_label("Check yourself");
        click(&mut h, "Reveal: run it");
        assert!(!h.state().quiz[0].revealed && h.state().paused, "nothing happens until a prediction is written");
        h.state_mut().quiz[0].text = "The period gets shorter.".into();
        h.step();
        click(&mut h, "Reveal: run it");
        assert!(h.state().quiz[0].revealed && !h.state().paused);
        h.get_by_label_contains("Now watch");
    }

    /// "Change X, watch Y" plots from the panel.
    #[test]
    fn change_x_watch_y_plots() {
        let mut h = harness(crate::equation_view_tests::oscillator());
        click(&mut h, "Change X, watch Y");
        click(&mut h, "Plot");
        let g = &h.state().graph;
        assert!(g.points.len() >= 8 && g.plotted.is_some(), "{:?}", g.points);
    }

    /// The ruler by keyboard (Tab selects, K places a point) and the stopwatch on W, on simulated time.
    #[test]
    fn ruler_and_stopwatch_from_the_keyboard() {
        let mut h = harness(crate::archetype_view_tests::session("electromagnetism"));
        click(&mut h, "Tools: ruler, protractor, stopwatch");
        click(&mut h, "Ruler");
        key(&mut h, egui::Key::Tab);
        key(&mut h, egui::Key::K);
        key(&mut h, egui::Key::Escape);
        key(&mut h, egui::Key::K);
        let (ion, target) = (h.state().tools.points[0], h.state().camera.target);
        assert!((h.state().tools.reading().unwrap() - (ion - target).length()).abs() < 1e-9);
        key(&mut h, egui::Key::W);
        h.state_mut().paused = false;
        for _ in 0..30 { h.step(); }
        let ran = h.state().sim_time;
        key(&mut h, egui::Key::W); // stopped at the start of this frame, before it advances
        let t = h.state().tools.stopwatch(h.state().sim_time);
        assert!(t > 0.0 && (t - ran).abs() < 1e-6, "counted simulated time: {t} vs {ran}");
        for _ in 0..5 { h.step(); }
        assert_eq!(h.state().tools.stopwatch(h.state().sim_time), t, "stopped");
    }
}

#[cfg(test)]
mod scene_description_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    fn from_md(md: &str, archetype: &str) -> Session { lumen_gen::generate(&lumen_ingest::ingest_markdown("doc.md", md).unwrap().graph, archetype).unwrap() }

    /// PRD-3 §7: Scene Description is complete for every session type: it names what that type shows.
    #[test]
    fn every_session_type_is_described() {
        let ex = |f: &str| load_spec(Some(&format!("{}/../../examples/{f}", env!("CARGO_MANIFEST_DIR")))).unwrap();
        let csv = lumen_ingest::ingest_csv("planets.csv", &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/planets.csv")).unwrap()).unwrap();
        let landscape = lumen_gen::generate(&csv.graph, "data_landscape").unwrap();
        let pendulum = lumen_gen::generate(&lumen_ingest::ingest_markdown("p.md", &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/pendulum-notes.md")).unwrap()).unwrap().graph, "mechanics").unwrap();
        let cases: Vec<(&str, Session, &str)> = vec![
            ("sandbox", ex("sandbox.ron"), "height"),
            ("projectile", ex("projectile.ron"), "ball"),
            ("pendulum", pendulum, "from straight down"),
            ("waves", from_md("# Waves\n\nA standing wave on a string.\n", "waves"), "Mode"),
            ("concept map", from_md("# Philosophy\n\nIdeas about time and causation.\n", "concept_map"), "concept map"),
            ("equation", crate::equation_view_tests::oscillator(), "d"),
            ("electromagnetism", crate::archetype_view_tests::session("electromagnetism"), "ion"),
            ("thermodynamics", crate::archetype_view_tests::session("thermodynamics"), "Pressure"),
            ("circuits", crate::archetype_view_tests::session("circuits"), "capacitor"),
            ("kinetics", crate::archetype_view_tests::session("kinetics"), "[B]"),
            ("quantum", crate::archetype_view_tests::session("quantum"), "probability"),
        ];
        for (name, spec, marker) in cases {
            let mut v = Viewer::new(spec, false);
            v.scene.advance(0.5);
            let d = v.scene_description();
            assert!(d.len() >= 3 && d.iter().any(|l| l.contains(marker)), "{name}: {d:#?}");
            assert!(d.last().unwrap().starts_with("Physics grade"), "{name}");
            assert!(!d.iter().any(|l| l.contains(['\\', '$'])), "{name}: raw LaTeX is read symbol by symbol: {d:#?}");
        }
        let mut v = Viewer::new(landscape, false);
        let t = &csv.tables[0];
        v.set_table("planets.csv", &t.columns, &t.rows, t.header_line).unwrap();
        assert!(v.scene_description().iter().any(|l| l.starts_with("Axes:")), "data landscape");
    }

    /// D opens the description; its lines are labels a screen reader reaches through AccessKit.
    #[test]
    fn d_opens_the_description_for_screen_readers() {
        let spec = load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1400.0)).build_eframe(move |_| { let mut v = Viewer::new(spec.clone(), false); v.paused = true; v });
        h.step();
        h.key_press(egui::Key::D); h.step(); h.step();
        assert!(h.state().describe_open);
        h.get_by_label_contains("Paused at t =");
        h.get_by_label_contains("m, height");
    }

    /// Everything the AccessKit tree offers a screen reader: each node's role, label and value.
    fn heard(h: &Harness<'_, Viewer>) -> Vec<String> {
        h.query_all(egui_kittest::kittest::By::new().predicate(|_| true))
            .map(|n| { let a = egui_kittest::kittest::NodeT::accesskit_node(&n); format!("{:?}: {}{}{}", a.role(), a.label().unwrap_or_default(), a.value().map(|v| format!(" = {v}")).unwrap_or_default(), a.numeric_value().map(|v| format!(" = {v}")).unwrap_or_default()) })
            .collect()
    }

    /// docs/accessibility-test-script.md, keyboard only, read back through AccessKit (what VoiceOver and NVDA
    /// read). It cannot judge speech, so the manual run is still needed; it catches script rows that cannot pass.
    #[test]
    fn the_screen_reader_script_reads_through_accesskit() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let next: Arc<Mutex<Option<std::path::PathBuf>>> = Arc::default();
        let pick = next.clone();
        let spec = load_spec(Some(&format!("{root}/examples/projectile.ron"))).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1400.0)).build_eframe(move |_| {
            let mut v = Viewer::new(spec.clone(), false); // running, as the app starts
            v.picker = Some(Box::new(move || pick.lock().unwrap().take()));
            v.loader = Some(Box::new(|p, a| {
                let i = lumen_ingest::ingest_path(p).map_err(|e| e.to_string())?;
                let (spec, archetype) = match a { Some(a) => (lumen_gen::generate(&i.graph, a).map_err(|e| e.to_string())?, a.to_string()), None => { let (s, _) = lumen_gen::generate_auto(&i.graph).map_err(|e| e.to_string())?; let a = s.archetype.clone(); (s, a) } };
                let source = p.file_name().unwrap().to_string_lossy().into_owned();
                let table = i.tables.into_iter().next().filter(|_| archetype == "data_landscape").map(|t| LoadedTable { source, columns: t.columns, rows: t.rows, header_line: t.header_line });
                Ok(Loaded { spec, table, offer: Vec::new(), archetype, graph: Some(i.graph), bundle: None })
            }));
            v
        });
        let key = |h: &mut Harness<'_, Viewer>, k: egui::Key| { h.key_press(k); h.step(); h.step(); };
        let open = |h: &mut Harness<'_, Viewer>, f: &str| { *next.lock().unwrap() = Some(format!("{root}/{f}").into()); h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::O); h.step(); h.step(); h.step(); };
        let says = |h: &Harness<'_, Viewer>, row: u32, want: &[&str]| {
            let all = heard(h);
            for w in want { assert!(all.iter().any(|l| l.contains(w)), "row {row}: nothing reads {w:?}; heard:\n{}", all.join("\n")); }
        };
        for _ in 0..600 { if h.state().step > 0 { break; } h.step(); } // as in the app: the first guided step moves on after 3 s
        assert_eq!(h.state().step, 1, "the first step moved on by itself");
        // Setup: Space pauses, R puts the ball back at launch, B returns to the first guided step.
        key(&mut h, egui::Key::Space);
        key(&mut h, egui::Key::R);
        key(&mut h, egui::Key::B);
        assert!(h.state().paused && h.state().sim_time == 0.0 && h.state().step == 0, "setup leaves the scene paused at launch, on step 1");
        // 1. D, then F6: the description, step, time, the ball, the grade.
        key(&mut h, egui::Key::D);
        key(&mut h, egui::Key::F6);
        says(&h, 1, &["Scene description", "Projectile Motion with Drag", "Step 1 of 3", "Paused at t = 0", "ball", "Physics grade"]);
        // 2. F6 back, Space runs it, Space again pauses the ball in the air (it lands about 1.6 s after launch);
        // F6 into the panel: the time has advanced and the ball reads as rising or falling.
        key(&mut h, egui::Key::F6);
        key(&mut h, egui::Key::Space);
        says(&h, 2, &["Running"]);
        key(&mut h, egui::Key::Space);
        key(&mut h, egui::Key::F6);
        says(&h, 2, &["Paused at t ="]);
        assert!(!heard(&h).iter().any(|l| l.contains("Paused at t = 0.00")), "row 2: the time advanced: {:#?}", heard(&h));
        assert!(heard(&h).iter().any(|l| l.contains("ball") && (l.contains("rising") || l.contains("falling"))), "row 2: {:#?}", heard(&h));
        key(&mut h, egui::Key::F6);
        // 3. Tab selects the ball.
        key(&mut h, egui::Key::Tab);
        says(&h, 3, &["(selected)"]);
        // 4. N: the next step.
        key(&mut h, egui::Key::N);
        says(&h, 4, &["Step 2 of 3"]);
        // 5. ] twice: the focused slider's value changes and is read.
        let before = h.state().params["angle"];
        key(&mut h, egui::Key::CloseBracket);
        key(&mut h, egui::Key::CloseBracket);
        assert_ne!(h.state().params["angle"], before, "row 5");
        let angle = match h.state().params["angle"] { ParamValue::Number(a) => format!("{a}"), _ => unreachable!() };
        says(&h, 5, &[&angle]);
        // 6. Tools > Ruler, Tab to the ball, K, Esc, K: a distance.
        h.get_by_label("Tools: ruler, protractor, stopwatch").click(); h.step(); h.step();
        h.get_by_label("Ruler").click(); h.step(); h.step();
        key(&mut h, egui::Key::Tab);
        key(&mut h, egui::Key::K);
        key(&mut h, egui::Key::Escape);
        key(&mut h, egui::Key::K);
        says(&h, 6, &["Distance:"]);
        // 7. W, run, W: simulated time on the stopwatch.
        key(&mut h, egui::Key::W);
        key(&mut h, egui::Key::Space);
        for _ in 0..20 { h.step(); }
        key(&mut h, egui::Key::W);
        key(&mut h, egui::Key::Space);
        says(&h, 7, &["(simulated time)"]);
        // 8. Open the pendulum notes with Cmd+O: its angle.
        open(&mut h, "examples/pendulum-notes.md");
        says(&h, 8, &["from straight down"]);
        // 9. A multiple-choice quiz (the ideal gas law notes): a choice, then Check, as a screen reader presses them.
        open(&mut h, "corpus/docs/ideal-gas-law.md");
        says(&h, 9, &["Check yourself", "doubling the temperature"]);
        h.get_by_label("double").click_accesskit(); h.step(); h.step();
        h.get_by_label("Check").click_accesskit(); h.step(); h.step();
        says(&h, 9, &["Right."]);
        open(&mut h, "examples/planets.csv");
        says(&h, 10, &["Axes:"]);
        open(&mut h, "corpus/docs/history-of-physics.md");
        says(&h, 11, &["A concept map of"]);
        key(&mut h, egui::Key::Tab);
        says(&h, 11, &["Selected:", "linked to"]);
        open(&mut h, "corpus/docs/lotka-volterra-equations.md");
        says(&h, 12, &["dx/dt = alpha x minus beta x y", "dy/dt = minus gamma y plus delta x y", "x = "]);
        // The equations are read in words, never as LaTeX symbols ("backslash alpha"), here and in the step text.
        let latex: Vec<String> = h.state().scene_description().into_iter().filter(|l| l.contains(['\\', '$'])).collect();
        assert!(latex.is_empty(), "row 12: raw LaTeX in the description: {latex:?}");
        // Nothing a screen reader reaches is an unlabelled button or picture.
        let unlabelled: Vec<String> = heard(&h).into_iter().filter(|l| (l.starts_with("Button:") || l.starts_with("Image:")) && l.trim_end().ends_with(':')).collect();
        assert!(unlabelled.is_empty(), "{unlabelled:?}");
    }
}

#[cfg(test)]
mod library_view_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    /// Opening documents fills the library; progress (steps, quizzes) is saved; search finds and reopens.
    #[test]
    fn the_library_records_searches_and_reopens() {
        let dir = std::env::temp_dir().join(format!("lumen-ui-library-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let docs = [("pendulum.md", "pendulum-notes.md"), ("projectile.md", "projectile-notes.md")];
        for (to, from) in docs { std::fs::copy(format!("{}/../../examples/{from}", env!("CARGO_MANIFEST_DIR")), dir.join(to)).unwrap(); }
        let lib_file = dir.join("library.json");
        let loader = |p: &std::path::Path, a: Option<&str>| -> Result<Loaded, String> {
            let i = lumen_ingest::ingest_path(p).map_err(|e| e.to_string())?;
            let spec = match a { Some(a) => lumen_gen::generate(&i.graph, a).map_err(|e| e.to_string())?, None => lumen_gen::generate_auto(&i.graph).map_err(|e| e.to_string())?.0 };
            Ok(Loaded { archetype: spec.archetype.clone(), spec, table: None, offer: Vec::new(), graph: Some(i.graph), bundle: None })
        };
        let (d, lf) = (dir.clone(), lib_file.clone());
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1400.0)).build_eframe(move |_| {
            let mut v = Viewer::new(load_spec(None).unwrap(), false);
            v.loader = Some(Box::new(loader));
            v.library = Some(library::Library::load(&lf));
            v.open(&d.join("pendulum.md"), None);
            v.open(&d.join("projectile.md"), None);
            v.paused = true;
            v
        });
        h.step();
        assert_eq!(h.state().library.as_ref().unwrap().entries.len(), 2);
        h.key_press(egui::Key::N); h.step(); // guided step 2: progress
        let saved = library::Library::load(&lib_file);
        let e = saved.entries.iter().find(|e| e.path.ends_with("projectile.md")).unwrap();
        assert!(e.step >= 2 && e.steps >= 2, "progress saved: {e:?}");

        h.get_by_label_contains("Library (2)").click(); h.step(); h.step();
        h.state_mut().library_query = "pendulum".into();
        h.step(); h.step();
        let pendulum_title = saved.entries.iter().find(|e| e.path.ends_with("pendulum.md")).unwrap().title.clone();
        h.get_by_label_contains(&pendulum_title).click(); h.step(); h.step();
        assert!(h.state().doc.as_ref().unwrap().path.ends_with("pendulum.md"), "reopened from the library");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn battery_mode_survives_opening_another_session() {
        let mut v = Viewer::new(load_spec(None).unwrap(), false);
        v.battery = true;
        v.apply_spec(load_spec(None).unwrap());
        assert!(v.battery);
    }
}

#[cfg(test)]
mod idle_tests {
    use super::*;
    use egui_kittest::Harness;

    /// PRD §7.4 / PRD-3 §7: a paused viewer renders on demand only; nothing asks for another frame.
    #[test]
    fn a_paused_viewer_does_not_ask_for_frames() {
        let g = lumen_ingest::ingest_markdown("p.md", &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile-notes.md")).unwrap()).unwrap().graph;
        let spec = lumen_gen::generate_auto(&g).unwrap().0;
        let dir = std::env::temp_dir().join(format!("lumen-idle-{}", std::process::id()));
        let (g2, d2) = (g.clone(), dir.clone());
        // Opened the way the app opens a document (through show(), with a library), in the app's window size: the
        // side panel's content is then about as tall as the window, where a scroll bar that comes and goes made a
        // repaint loop (14% CPU while paused).
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 760.0)).with_pixels_per_point(2.0).build_eframe(move |_| {
            let mut v = Viewer::new(spec.clone(), false);
            v.library = Some(library::Library::load(&d2.join("library.json")));
            v.show(&d2.join("projectile-notes.md"), Loaded { bundle: None, archetype: spec.archetype.clone(), spec: spec.clone(), table: None, offer: Vec::new(), graph: Some(g2.clone()) });
            v.paused = true;
            v
        });
        for _ in 0..10 { h.step(); }
        h.step();
        std::fs::remove_dir_all(&dir).ok();
        assert!(!h.ctx.has_requested_repaint(), "a paused, untouched viewer keeps requesting frames");
        // The pointer resting on the settings panel's resize edge: found by the resize cursor it shows.
        let right = h.ctx.input(|i| i.content_rect().right());
        let mut edge = None;
        for x in (500..right as i32).rev() {
            h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(x as f32, 300.0)));
            h.step();
            if matches!(h.output().platform_output.cursor_icon, egui::CursorIcon::ResizeHorizontal | egui::CursorIcon::ResizeEast | egui::CursorIcon::ResizeWest | egui::CursorIcon::ResizeColumn) { edge = Some(x); break; }
        }
        let edge = edge.expect("the settings panel has a resize edge");
        for _ in 0..8 { h.step(); }
        let causes = h.ctx.repaint_causes();
        assert!(!h.ctx.has_requested_repaint(), "resting on the resize edge (x {edge}) keeps requesting frames: {causes:?}");
        h.state_mut().paused = false;
        h.step();
        assert!(h.ctx.has_requested_repaint(), "the check can see a running viewer's requests");
    }
}

#[cfg(test)]
mod bundle_view_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};
    use lumen_core::bundle::Trust;

    /// A loader like the app's for `.lumen` files: trusted keys from `keys`, data only from the bundle.
    fn bundle_loader(keys: bundles::BundleKeys) -> Loader {
        Box::new(move |p, _| {
            let b = lumen_core::bundle::read(&std::fs::read(p).map_err(|e| e.to_string())?, &keys.trusted()).map_err(|e| e.to_string())?;
            let table = bundles::dataset_name(&b.session).and_then(|d| b.files.get(&d).map(|c| (d, c.clone()))).map(|(d, c)| {
                let t = lumen_ingest::ingest_csv(&d, std::str::from_utf8(&c).unwrap()).unwrap().tables.remove(0);
                LoadedTable { source: d, columns: t.columns, rows: t.rows, header_line: t.header_line }
            });
            Ok(Loaded { spec: b.session, table, offer: Vec::new(), archetype: String::new(), graph: None, bundle: Some(b.trust) })
        })
    }

    /// PRD-3 §8: Ada exports a signed bundle; Bo opens it in restricted mode, trusts Ada with one button, and it
    /// reopens fully. Ada's own bundles open fully for her. The author key file is private to its owner.
    #[test]
    fn export_open_restricted_then_trust() {
        let dir = std::env::temp_dir().join(format!("lumen-ui-bundle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let keys = |who: &str| bundles::BundleKeys { author_file: dir.join(who).join("author.json"), trusted_file: dir.join(who).join("trusted.json") };
        // Ada exports.
        let mut v = Viewer::new(load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap(), false);
        v.bundle_keys = Some(keys("ada"));
        v.author_name = Some("Ada".into());
        v.save_path = dir.join("throw.session.ron");
        v.export_bundle();
        let file = dir.join("throw.lumen");
        assert!(file.exists(), "{}", v.status.lock().unwrap());
        assert!(v.status.lock().unwrap().contains("signed by Ada"), "{}", v.status.lock().unwrap());
        #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(dir.join("ada/author.json")).unwrap().permissions().mode() & 0o777, 0o600); }
        assert_eq!(lumen_core::bundle::read(&std::fs::read(&file).unwrap(), &keys("ada").trusted()).unwrap().trust, Trust::Trusted { author: "Ada".into() }, "Ada trusts herself");

        // Bo opens it: restricted, with a button to trust Ada.
        let f = file.clone();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1400.0)).build_eframe(move |_| {
            let mut v = Viewer::new(load_spec(None).unwrap(), false);
            v.loader = Some(bundle_loader(bundles::BundleKeys { author_file: f.with_file_name("bo/author.json"), trusted_file: f.with_file_name("bo/trusted.json") }));
            v.bundle_keys = Some(bundles::BundleKeys { author_file: f.with_file_name("bo/author.json"), trusted_file: f.with_file_name("bo/trusted.json") });
            v.open(&f, None);
            v.paused = true;
            v
        });
        h.step();
        assert!(matches!(h.state().trust, Some(Trust::UnknownAuthor { .. })));
        h.get_by_label_contains("Restricted mode: signed by Ada");
        h.get_by_label("Trust Ada").click(); h.step(); h.step();
        assert_eq!(h.state().trust, Some(Trust::Trusted { author: "Ada".into() }), "reopened fully: {}", h.state().status.lock().unwrap());
        h.get_by_label_contains("Signed by Ada (trusted)");
        assert!(keys("bo").trusted().contains(&keys("ada").author().unwrap().public_hex()));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Without keys the export is unsigned and opens restricted; a data landscape's table travels in the bundle.
    #[test]
    fn unsigned_export_carries_its_data() {
        let dir = std::env::temp_dir().join(format!("lumen-ui-bundle-data-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let csv = lumen_ingest::ingest_csv("planets.csv", &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/planets.csv")).unwrap()).unwrap();
        let mut v = Viewer::new(lumen_gen::generate(&csv.graph, "data_landscape").unwrap(), false);
        let t = &csv.tables[0];
        v.set_table("planets.csv", &t.columns, &t.rows, t.header_line).unwrap();
        v.save_path = dir.join("planets.session.ron");
        v.export_bundle();
        assert!(v.status.lock().unwrap().contains("(unsigned)"), "{}", v.status.lock().unwrap());
        let b = lumen_core::bundle::read(&std::fs::read(dir.join("planets.lumen")).unwrap(), &[]).unwrap();
        assert_eq!(b.trust, Trust::Unsigned);
        let d = bundles::dataset_name(&b.session).expect("the landscape names its dataset");
        let back = lumen_ingest::ingest_csv(&d, std::str::from_utf8(&b.files[&d]).unwrap()).unwrap();
        assert_eq!((&back.tables[0].columns, &back.tables[0].rows), (&t.columns, &t.rows), "the table round-trips");
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod spanish_view_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    /// PRD-3 §8: the second interface language. In Spanish the panel, the Scene Description and spoken formulas
    /// are Spanish; the lesson's own text (from the document or template) stays as written.
    #[test]
    fn the_viewer_in_spanish() {
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1400.0)).build_eframe(|_| {
            set_language("es");
            let mut v = Viewer::new(load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap(), false);
            v.paused = true;
            v.describe_open = true;
            v
        });
        h.step(); h.step();
        for label in ["Pasos guiados (desactivado = exploración libre)", "Parámetros", "Guardar sesión", "Exportar paquete (.lumen)", "Herramientas: regla, transportador, cronómetro"] { h.get_by_label(label); }
        let d = h.state().scene_description();
        assert!(d[1].starts_with("Paso 1 de 3: A ball is launched"), "Spanish frame, the lesson's own words: {d:?}");
        assert!(d.iter().any(|l| l.starts_with("En pausa en t =")) && d.iter().any(|l| l.contains("subiendo a")), "{d:?}");
        assert!(d.last().unwrap().starts_with("Calidad de la física:"));
        let ode = Viewer::new(crate::equation_view_tests::oscillator(), false).scene_description();
        assert!(ode.iter().any(|l| l.contains("/dt = ") && (l.contains("menos") || l.contains("más"))) && !ode.iter().any(|l| l.contains("minus") || l.contains("plus")), "spoken maths in Spanish: {ode:?}");
        set_language("en");
    }
}

#[cfg(test)]
mod touch_tests {
    //! Touch screens (PRD-3 §8): every gesture with a trackpad equivalent also works by touch.
    use super::*;
    use egui::{Event, PointerButton, TouchDeviceId, TouchId, TouchPhase};
    use egui_kittest::{kittest::Queryable, Harness};

    fn harness(spec: Session) -> Harness<'static, Viewer> {
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 760.0)).build_eframe(move |_| { let mut v = Viewer::new(spec, false); v.paused = true; v });
        h.step();
        h
    }
    fn projectile() -> Session { load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap() }
    fn screen(h: &Harness<'_, Viewer>, name: &str) -> (usize, Pos2) {
        let v = h.state();
        let i = v.objects.iter().position(|o| o.name == name).unwrap();
        (i, v.camera.project(v.scene.world.body(v.objects[i].handle).transform.position, v.view_rect).unwrap().0)
    }

    /// Fingers as egui-winit reports them: a Touch event per finger, and for the first finger down also the
    /// pointer events that emulate a mouse (press, moves, release, then the pointer is gone).
    #[derive(Default)]
    struct Fingers { pointer: Option<u64>, at: std::collections::BTreeMap<u64, Pos2> }
    impl Fingers {
        fn send(&mut self, h: &mut Harness<'_, Viewer>, id: u64, phase: TouchPhase, pos: Pos2) {
            h.event(Event::Touch { device_id: TouchDeviceId(1), id: TouchId(id), phase, pos, force: None });
            if self.pointer.is_none() || self.pointer == Some(id) {
                match phase {
                    TouchPhase::Start => { self.pointer = Some(id); h.event(Event::PointerMoved(pos)); h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }); }
                    TouchPhase::Move => h.event(Event::PointerMoved(pos)),
                    TouchPhase::End | TouchPhase::Cancel => { self.pointer = None; h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }); h.event(Event::PointerGone); }
                }
            }
            if matches!(phase, TouchPhase::End | TouchPhase::Cancel) { self.at.remove(&id); } else { self.at.insert(id, pos); }
        }
        fn down(&mut self, h: &mut Harness<'_, Viewer>, id: u64, pos: Pos2) { self.send(h, id, TouchPhase::Start, pos); h.step(); }
        fn up(&mut self, h: &mut Harness<'_, Viewer>, id: u64) { let p = self.at[&id]; self.send(h, id, TouchPhase::End, p); h.step(); }
        /// Move each listed finger by its own offset, in `n` frames.
        fn moves(&mut self, h: &mut Harness<'_, Viewer>, by: &[(u64, egui::Vec2)], n: usize) {
            for _ in 0..n {
                for (id, d) in by { let p = self.at[id] + *d / n as f32; self.send(h, *id, TouchPhase::Move, p); }
                h.step();
            }
        }
    }

    #[test]
    fn one_finger_orbits_and_two_fingers_pan() {
        let mut h = harness(projectile());
        let empty = h.state().view_rect.center() + egui::vec2(0.0, 250.0);
        let (yaw, target) = (h.state().camera.yaw, h.state().camera.target);
        let mut f = Fingers::default();
        f.down(&mut h, 1, empty);
        f.moves(&mut h, &[(1, egui::vec2(120.0, 0.0))], 6);
        f.up(&mut h, 1);
        assert!((h.state().camera.yaw - yaw).abs() > 0.3, "one finger orbits");
        assert_eq!(h.state().camera.target, target, "and does not pan");

        let (yaw, target) = (h.state().camera.yaw, h.state().camera.target);
        f.down(&mut h, 1, empty);
        f.down(&mut h, 2, empty + egui::vec2(80.0, 0.0));
        f.moves(&mut h, &[(1, egui::vec2(0.0, -100.0)), (2, egui::vec2(0.0, -100.0))], 6);
        f.up(&mut h, 2);
        f.up(&mut h, 1);
        assert!((h.state().camera.target - target).length() > 0.3, "two fingers pan: {:?} -> {:?}", target, h.state().camera.target);
        assert!((h.state().camera.yaw - yaw).abs() < 1e-3 && h.state().touch_mode, "without orbiting; touch mode is on");
    }

    #[test]
    fn a_pinch_zooms() {
        let mut h = harness(projectile());
        let c = h.state().view_rect.center() + egui::vec2(0.0, 200.0);
        let d = h.state().camera.distance;
        let mut f = Fingers::default();
        f.down(&mut h, 1, c - egui::vec2(40.0, 0.0));
        f.down(&mut h, 2, c + egui::vec2(40.0, 0.0));
        f.moves(&mut h, &[(1, egui::vec2(-80.0, 0.0)), (2, egui::vec2(80.0, 0.0))], 6);
        f.up(&mut h, 2);
        f.up(&mut h, 1);
        assert!(h.state().camera.distance < d * 0.7, "spreading the fingers zooms in: {d} -> {}", h.state().camera.distance);
    }

    /// Two fingers over the selected object change its parameter, as two-finger scrolling does on a trackpad.
    #[test]
    fn two_fingers_over_the_selected_object_change_its_parameter() {
        let mut h = harness(projectile());
        let (i, ball) = screen(&h, "ball");
        h.state_mut().selected = Some(i);
        h.step();
        let k = h.state().param_for(i).expect("the ball has a parameter");
        let name = h.state().spec.params[k].name().to_string();
        let before = h.state().params[&name];
        let mut f = Fingers::default();
        f.down(&mut h, 1, ball);
        f.down(&mut h, 2, ball + egui::vec2(6.0, 0.0));
        f.moves(&mut h, &[(1, egui::vec2(0.0, 130.0)), (2, egui::vec2(0.0, 130.0))], 8);
        f.up(&mut h, 2);
        f.up(&mut h, 1);
        assert_ne!(h.state().params[&name], before, "{name} changed");
        let v = h.state().scene.world.body(h.state().objects[i].handle).linear_velocity;
        assert!(v.length() < 13.0, "and the ball was not thrown: {v:?}");
    }

    #[test]
    fn a_second_finger_cancels_a_throw() {
        let mut h = harness(projectile());
        let (i, ball) = screen(&h, "ball");
        let v0 = h.state().scene.world.body(h.state().objects[i].handle).linear_velocity;
        let mut f = Fingers::default();
        f.down(&mut h, 1, ball);
        f.moves(&mut h, &[(1, egui::vec2(60.0, -40.0))], 4);
        assert!(h.state().throw_drag.is_some(), "one finger on the ball aims a throw");
        f.down(&mut h, 2, ball + egui::vec2(150.0, 0.0));
        f.moves(&mut h, &[(1, egui::vec2(10.0, 0.0)), (2, egui::vec2(10.0, 0.0))], 2);
        assert!(h.state().throw_drag.is_none(), "a second finger cancels it");
        f.up(&mut h, 2);
        f.up(&mut h, 1);
        assert_eq!(h.state().scene.world.body(h.state().objects[i].handle).linear_velocity, v0, "nothing was thrown");
    }

    /// Touch has no hover: tapping a landscape point keeps its values shown; tapping empty space clears them.
    #[test]
    fn tapping_a_data_point_pins_its_values() {
        let csv = lumen_ingest::ingest_csv("planets.csv", &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/planets.csv")).unwrap()).unwrap();
        let spec = lumen_gen::generate(&csv.graph, "data_landscape").unwrap();
        let t = csv.tables[0].clone();
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 760.0)).build_eframe(move |_| {
            let mut v = Viewer::new(spec, false);
            v.set_table("planets.csv", &t.columns, &t.rows, t.header_line).unwrap();
            v.paused = true;
            v
        });
        h.step();
        let (at, info) = { let v = h.state(); let p = &v.landscape.as_ref().unwrap().points[2]; (v.camera.project(p.pos, v.view_rect).unwrap().0, p.info.clone()) };
        let mut f = Fingers::default();
        f.down(&mut h, 1, at);
        f.up(&mut h, 1);
        h.step();
        assert_eq!(h.state().pinned_point.as_ref().map(|(_, i)| i.as_str()), Some(info.as_str()), "the tapped point's values stay shown");
        let corner = h.state().view_rect.left_top() + egui::vec2(20.0, 20.0);
        f.down(&mut h, 1, corner);
        f.up(&mut h, 1);
        assert!(h.state().pinned_point.is_none(), "a tap elsewhere clears it");
    }

    /// After the first touch, controls are finger-sized and the touch help is shown.
    #[test]
    fn touch_mode_enlarges_controls() {
        let mut h = harness(projectile());
        assert!(h.ctx.style_of(egui::Theme::Dark).spacing.interact_size.y < 36.0);
        let mut f = Fingers::default();
        let c = h.state().view_rect.center();
        f.down(&mut h, 1, c);
        f.up(&mut h, 1);
        h.step();
        assert!(h.state().touch_mode);
        assert!(h.ctx.style_of(egui::Theme::Dark).spacing.interact_size.y >= 36.0, "finger-sized controls");
        h.get_by_label_contains("Touch: one finger orbits");
    }
}


