//! lumen-sdk (PRD-3 §6, PRD-2 §8.3): the operations agents use, as a Rust library. The MCP server
//! (`lumen-agent`) and the `lumen` CLI are thin layers over this [`Engine`], so all three give the same
//! results for the same calls.
//!
//! Sessions run headlessly (no window, no GPU): they are the viewer's own scene logic driven by fixed steps,
//! so the same Spec, parameters and step counts always give the same `state_hash`, and `capture_view`
//! renders with the software rasterizer.
//!
//! Security (PRD-3 §10): default deny. Reading a file needs a granted folder, each tool can be withheld,
//! and a call outside the grants returns `PERMISSION_DENIED` before anything changes. Document text, Specs
//! and patches from agents are untrusted: every Spec is validated before it reaches a session, and
//! passages returned by `explain` are marked `untrusted`.

mod types;
pub mod llm;
pub use llm::Llm;

pub use types::*;

use lumen_core::build::ParamValue;
use lumen_core::spec::{Locator, Session, Trust};
use lumen_ui::{ParamError, Viewer};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// At most this many open sessions and ingested sources per engine.
pub const MAX_SESSIONS: usize = 32;
pub const MAX_GRAPHS: usize = 64;
/// Inline text given to `ingest`, in bytes.
pub const MAX_TEXT_BYTES: usize = 10 * 1024 * 1024;
/// Fixed steps one `control` call may take (about 2.3 hours of simulated time at 120 Hz).
pub const MAX_STEPS_PER_CALL: u64 = 1_000_000;

/// What an agent may do. `Grants::default()` allows every tool but no files, network or remote LLM.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Grants {
    /// Folders whose files (and sub-folders) may be read by `ingest`.
    pub read: Vec<PathBuf>,
    /// Folders that may be written to (exports; nothing writes yet).
    pub write: Vec<PathBuf>,
    pub network: bool,
    pub llm_remote: bool,
    /// Tools this agent may call; `None` means all.
    pub tools: Option<Vec<Tool>>,
}

impl Grants {
    /// Only tools that read or compute: no ingest, no session changes.
    pub fn read_only() -> Self {
        Self { tools: Some(vec![Tool::SuggestArchetypes, Tool::GetState, Tool::CaptureView, Tool::ValidateSpec, Tool::Explain]), ..Self::default() }
    }

    pub fn allows(&self, tool: Tool) -> bool { self.tools.as_ref().is_none_or(|t| t.contains(&tool)) }

    /// Whether `path` lies inside a granted read folder, after resolving symlinks and `..`.
    pub fn may_read(&self, path: &Path) -> bool {
        let Ok(real) = path.canonicalize() else { return false };
        self.read.iter().filter_map(|r| r.canonicalize().ok()).any(|root| real.starts_with(root))
    }
}

struct SessionEntry {
    viewer: Viewer,
    version: u64,
    archetype: String,
    offer: Vec<ArchetypeScore>,
    playing: bool,
    /// Kept so a patched Spec that still shows the dataset gets it again.
    table: Option<lumen_ingest::Table>,
    source: String,
}

/// Called after an operation changes a session, e.g. to ask the app's window to repaint.
pub type ChangeHook = Box<dyn Fn() + Send + Sync>;

/// Holds ingested sources and sessions, and runs every operation under the agent's grants.
pub struct Engine {
    grants: Grants,
    graphs: BTreeMap<String, lumen_ingest::Ingested>,
    sessions: BTreeMap<String, SessionEntry>,
    next_id: u64,
    /// Whether an app window can show sessions (set by the app that hosts the server).
    window: bool,
    shown: Option<String>,
    on_change: Option<ChangeHook>,
    llm: Option<Box<dyn Llm>>,
}

fn err(code: ErrorCode, message: impl Into<String>) -> LumenError { LumenError { code, message: message.into(), details: None } }

impl Engine {
    pub fn new(grants: Grants) -> Self { Self { grants, graphs: BTreeMap::new(), sessions: BTreeMap::new(), next_id: 1, window: false, shown: None, on_change: None, llm: None } }
    pub fn grants(&self) -> &Grants { &self.grants }

    /// Attach a language model (bring your own key). It is used only with the `llm_remote` grant.
    pub fn set_llm(&mut self, llm: Box<dyn Llm>) { self.llm = Some(llm); }

    fn llm(&self) -> Option<&dyn Llm> { if self.grants.llm_remote { self.llm.as_deref() } else { None } }

    /// For the app hosting the server: sessions may be shown in its window, and `hook` runs after any
    /// change to a session (to request a repaint).
    pub fn attach_window(&mut self, hook: ChangeHook) { self.window = true; self.on_change = Some(hook); }

    /// The session shown in the window, for the app to draw and the user to drive.
    pub fn shown_viewer_mut(&mut self) -> Option<(String, &mut Viewer)> {
        let id = self.shown.clone()?;
        self.sessions.get_mut(&id).map(|s| (id, &mut s.viewer))
    }

    fn changed(&self) { if let Some(h) = &self.on_change { h(); } }

    /// Stop showing an agent session in the window (the user went back to their own).
    pub fn hide_shown(&mut self) { self.shown = None; }

    /// Show one of this agent's sessions in the app's window.
    pub fn show_session(&mut self, input: SessionRef) -> Result<ShowOutput, LumenError> {
        self.require(Tool::ShowSession)?;
        self.session(&input.session_id)?;
        if !self.window { return Err(err(ErrorCode::NoRenderer, "this server has no window: run it inside the app (lumen-app --serve-http)")); }
        self.shown = Some(input.session_id.clone());
        self.changed();
        Ok(ShowOutput { session_id: input.session_id, shown: true })
    }

    fn require(&self, tool: Tool) -> Result<(), LumenError> {
        if self.grants.allows(tool) { Ok(()) } else { Err(err(ErrorCode::PermissionDenied, format!("this agent is not granted the {} tool", tool.name()))) }
    }

    fn id(&mut self, prefix: &str) -> String {
        let id = format!("{prefix}{}", self.next_id);
        self.next_id += 1;
        id
    }

    fn session(&self, id: &str) -> Result<&SessionEntry, LumenError> {
        self.sessions.get(id).ok_or_else(|| err(ErrorCode::NotFound, format!("no session {id:?}")))
    }

    fn session_mut(&mut self, id: &str) -> Result<&mut SessionEntry, LumenError> {
        self.sessions.get_mut(id).ok_or_else(|| err(ErrorCode::NotFound, format!("no session {id:?}")))
    }

    /// Read a document (from a granted folder) or inline text into a Concept Graph.
    pub fn ingest(&mut self, input: IngestInput) -> Result<IngestOutput, LumenError> {
        self.require(Tool::Ingest)?;
        if self.graphs.len() >= MAX_GRAPHS { return Err(err(ErrorCode::LimitExceeded, format!("at most {MAX_GRAPHS} sources per engine"))); }
        let ingested = match (&input.path, &input.text) {
            (Some(path), None) => {
                let p = Path::new(path);
                if !self.grants.may_read(p) { return Err(err(ErrorCode::PermissionDenied, format!("{path} is not inside a folder this agent may read"))); }
                lumen_ingest::ingest_path(p).map_err(ingest_error)?
            }
            (None, Some(text)) => {
                if text.len() > MAX_TEXT_BYTES { return Err(err(ErrorCode::LimitExceeded, format!("inline text is limited to {MAX_TEXT_BYTES} bytes"))); }
                let name = input.name.clone().unwrap_or_else(|| "inline".into());
                match input.media_type.as_deref().unwrap_or("markdown") {
                    "markdown" | "text/markdown" => lumen_ingest::ingest_markdown(&name, text).map_err(ingest_error)?,
                    "csv" | "text/csv" => lumen_ingest::ingest_csv(&name, text).map_err(ingest_error)?,
                    "latex" | "application/x-latex" => lumen_ingest::ingest_latex(&name, text).map_err(ingest_error)?,
                    "html" | "text/html" => lumen_ingest::ingest_html(&name, text).map_err(ingest_error)?,
                    "json" | "application/json" => lumen_ingest::ingest_json(&name, text).map_err(ingest_error)?,
                    "jupyter" | "application/x-ipynb+json" => lumen_ingest::ingest_jupyter(&name, text).map_err(ingest_error)?,
                    other => return Err(err(ErrorCode::UnsupportedFormat, format!("inline media_type {other:?}: use markdown, csv, latex, html, json or jupyter (PDF, Word, PowerPoint and Parquet files by path)"))),
                }
            }
            _ => return Err(err(ErrorCode::InvalidInput, "give exactly one of path or text")),
        };
        let graph_id = self.id("g");
        let out = IngestOutput {
            graph_id: graph_id.clone(),
            source: ingested.graph.source_id.clone(),
            node_count: ingested.graph.nodes.len(),
            edge_count: ingested.graph.edges.len(),
            tables: ingested.tables.len(),
            warnings: ingested.warnings.clone(),
        };
        self.graphs.insert(graph_id, ingested);
        Ok(out)
    }

    /// The selector's scores for every archetype, best first, and what it would do with them.
    pub fn suggest_archetypes(&self, input: GraphRef) -> Result<SuggestOutput, LumenError> {
        self.require(Tool::SuggestArchetypes)?;
        let g = &self.graphs.get(&input.graph_id).ok_or_else(|| err(ErrorCode::NotFound, format!("no graph {:?}", input.graph_id)))?.graph;
        let suggestions = lumen_gen::suggest(g).into_iter().map(|s| Suggestion { archetype: s.archetype, score: s.score, reasons: s.reasons }).collect();
        let decision = match lumen_gen::select(g) {
            lumen_gen::Choice::Chosen(s) => Decision { kind: DecisionKind::Chosen, archetype: s.archetype },
            lumen_gen::Choice::Offer(l) => Decision { kind: DecisionKind::Offer, archetype: l[0].archetype.clone() },
            lumen_gen::Choice::ConceptMap => Decision { kind: DecisionKind::ConceptMap, archetype: "concept_map".into() },
        };
        let mut out = SuggestOutput { suggestions, decision, ranked_by: "template".into(), llm_note: None };
        if let Some(llm) = self.llm() && out.suggestions.len() >= 2 {
            let n = out.suggestions.len().min(3);
            let top: Vec<(String, Vec<String>)> = out.suggestions[..n].iter().map(|s| (s.archetype.clone(), s.reasons.clone())).collect();
            match llm::rerank(llm, g, &top) {
                Ok(order) => {
                    out.suggestions[..n].sort_by_key(|s| order.iter().position(|a| *a == s.archetype));
                    if out.decision.kind == DecisionKind::Offer { out.decision.archetype = order[0].clone(); }
                    out.ranked_by = "llm".into();
                }
                Err(e) => out.llm_note = Some(logged("re-rank", e)),
            }
        }
        Ok(out)
    }

    /// Check a Spec without creating anything.
    pub fn validate_spec(&self, input: SpecInput) -> Result<ValidationReport, LumenError> {
        self.require(Tool::ValidateSpec)?;
        Ok(match Session::from_json(&input.spec.to_string()) {
            Err(e) => ValidationReport { valid: false, errors: vec![Issue { path: String::new(), message: e.to_string() }], warnings: Vec::new(), physics: None },
            Ok(spec) => {
                // The same test build create_session and patch_session run, so "valid" means it would be accepted.
                let mut r = report(&spec);
                if r.valid && let Err(e) = lumen_core::build(&spec, &lumen_core::defaults(&spec)) {
                    r.valid = false;
                    r.errors.push(Issue { path: String::new(), message: e.to_string() });
                }
                r
            }
        })
    }

    /// A session from an ingested source (as the selector's choice or a given archetype), or from a Spec.
    pub fn create_session(&mut self, input: CreateSessionInput) -> Result<SessionInfo, LumenError> {
        self.require(Tool::CreateSession)?;
        if self.sessions.len() >= MAX_SESSIONS { return Err(err(ErrorCode::LimitExceeded, format!("at most {MAX_SESSIONS} open sessions"))); }
        let mut author = ("template", None);
        let (spec, archetype, offer, table, source) = match (&input.graph_id, &input.spec) {
            (Some(gid), None) => {
                let ing = self.graphs.get(gid).ok_or_else(|| err(ErrorCode::NotFound, format!("no graph {gid:?}")))?;
                let g = &ing.graph;
                let offer = match lumen_gen::select(g) {
                    lumen_gen::Choice::Offer(l) => l.iter().map(|s| ArchetypeScore { archetype: s.archetype.clone(), score: s.score }).collect(),
                    _ => Vec::new(),
                };
                let (spec, archetype) = match input.archetype.as_deref() {
                    Some(a) => (lumen_gen::generate(g, a).map_err(gen_error)?, a.to_string()),
                    None => {
                        let (spec, used) = lumen_gen::generate_auto(g).map_err(gen_error)?;
                        let a = match used { lumen_gen::Choice::Chosen(s) => s.archetype, lumen_gen::Choice::Offer(l) => l[0].archetype.clone(), lumen_gen::Choice::ConceptMap => "concept_map".into() };
                        (spec, a)
                    }
                };
                // PRD-3 §6: a model's text reaches a session only through validation; otherwise the template's.
                let spec = match self.llm() {
                    None => spec,
                    Some(llm) => match llm::narrate(llm, g, &spec).and_then(|s| {
                        let r = report(&s);
                        if !r.valid { return Err(format!("failed validate_spec: {:?}", r.errors.iter().map(|i| &i.message).collect::<Vec<_>>())); }
                        lumen_core::build(&s, &lumen_core::defaults(&s)).map_err(|e| e.to_string())?;
                        Ok(s)
                    }) {
                        Ok(s) => { author = ("llm", None); s }
                        Err(e) => { author = ("template_fallback", Some(logged("spec", e))); spec }
                    },
                };
                (spec, archetype, offer, ing.tables.first().cloned(), g.source_id.clone())
            }
            (None, Some(json)) => {
                let spec = Session::from_json(&json.to_string()).map_err(|e| LumenError { code: ErrorCode::ValidationFailed, message: e.to_string(), details: None })?;
                let a = spec.archetype.clone();
                author = ("spec", None);
                (spec, a, Vec::new(), None, "spec".to_string())
            }
            _ => return Err(err(ErrorCode::InvalidInput, "give exactly one of graph_id or spec")),
        };
        let r = report(&spec);
        if !r.valid { return Err(validation_failed(r)); }
        lumen_core::build(&spec, &lumen_core::defaults(&spec)).map_err(|e| err(ErrorCode::ValidationFailed, e.to_string()))?;
        let mut viewer = Viewer::new(spec, false);
        if let Some(t) = &table && wants_dataset(viewer.spec()) { let _ = viewer.set_table(&source, &t.columns, &t.rows, t.header_line); }
        let id = self.id("s");
        self.sessions.insert(id.clone(), SessionEntry { viewer, version: 1, archetype, offer, playing: false, table, source });
        let mut info = self.session_info(&id)?;
        (info.spec_author, info.llm_note) = (author.0.to_string(), author.1);
        Ok(info)
    }

    fn session_info(&self, id: &str) -> Result<SessionInfo, LumenError> {
        let s = self.session(id)?;
        Ok(SessionInfo {
            session_id: id.to_string(), spec_version: s.version, title: s.viewer.spec().title.clone(), archetype: s.archetype.clone(),
            offer: s.offer.clone(), physics: physics(s.viewer.scene()), params: params(&s.viewer),
            spec_author: String::new(), llm_note: None,
        })
    }

    /// Apply an RFC 6902 JSON Patch to a session's Spec. Rejected (with nothing changed) when `spec_version`
    /// is stale, the patch does not apply, or the result fails validation.
    pub fn patch_session(&mut self, input: PatchInput) -> Result<PatchOutput, LumenError> {
        self.require(Tool::PatchSession)?;
        let s = self.session(&input.session_id)?;
        if input.spec_version != s.version {
            return Err(LumenError { code: ErrorCode::Conflict, message: format!("the session is at spec_version {}, not {}", s.version, input.spec_version), details: Some(serde_json::json!({"spec_version": s.version})) });
        }
        let mut doc = serde_json::from_str::<serde_json::Value>(&s.viewer.spec().to_json()).expect("a Session serialises to JSON");
        let ops: json_patch::Patch = serde_json::from_value(serde_json::to_value(&input.patch).expect("patch ops serialise"))
            .map_err(|e| err(ErrorCode::InvalidInput, format!("not a JSON Patch: {e}")))?;
        json_patch::patch(&mut doc, &ops).map_err(|e| err(ErrorCode::InvalidInput, format!("patch does not apply: {e}")))?;
        let spec = Session::from_json(&doc.to_string()).map_err(|e| err(ErrorCode::ValidationFailed, e.to_string()))?;
        let r = report(&spec);
        if !r.valid { return Err(validation_failed(r)); }
        // Keep the current parameter values that still fit the new Spec.
        let mut values = lumen_core::defaults(&spec);
        for (name, v) in s.viewer.param_values() {
            if values.contains_key(name) { let mut trial = values.clone(); trial.insert(name.clone(), *v); if lumen_core::build(&spec, &trial).is_ok() { values = trial; } }
        }
        lumen_core::build(&spec, &values).map_err(|e| err(ErrorCode::ValidationFailed, e.to_string()))?;
        let camera = s.viewer.camera();
        let mut viewer = Viewer::new(spec, false);
        viewer.set_camera(camera);
        for (name, v) in &values { let _ = viewer.set_param(name, *v, false); }
        let s = self.session_mut(&input.session_id)?;
        if let Some(t) = &s.table && wants_dataset(viewer.spec()) { let _ = viewer.set_table(&s.source, &t.columns, &t.rows, t.header_line); }
        s.viewer = viewer;
        s.version += 1;
        let out = PatchOutput { spec_version: s.version, warnings: r.warnings };
        self.changed();
        Ok(out)
    }

    /// Play, pause, step, run for some seconds, reset, or set a parameter.
    pub fn control(&mut self, input: ControlInput) -> Result<ControlOutput, LumenError> {
        self.require(Tool::Control)?;
        let s = self.session_mut(&input.session_id)?;
        let (mut applied, mut clamped) = (None, None);
        match input.action {
            ControlAction::Play => s.playing = true,
            ControlAction::Pause => s.playing = false,
            ControlAction::Reset => s.viewer.restart(),
            ControlAction::Step => {
                let n = input.steps.unwrap_or(1);
                if n > MAX_STEPS_PER_CALL { return Err(err(ErrorCode::LimitExceeded, format!("at most {MAX_STEPS_PER_CALL} steps per call"))); }
                s.viewer.step_fixed(n);
            }
            ControlAction::Run => {
                let secs = input.seconds.ok_or_else(|| err(ErrorCode::InvalidInput, "run needs seconds"))?;
                let dt = s.viewer.scene().world.fixed_dt;
                if !(secs.is_finite() && secs >= 0.0) || secs / dt > MAX_STEPS_PER_CALL as f64 { return Err(err(ErrorCode::LimitExceeded, "seconds must be between 0 and the per-call step limit")); }
                s.viewer.step_fixed((secs / dt).round() as u64);
            }
            ControlAction::SetParameter => {
                let name = input.name.as_deref().ok_or_else(|| err(ErrorCode::InvalidInput, "set_parameter needs name"))?;
                let value = match input.value {
                    Some(serde_json::Value::Bool(b)) => ParamValue::Switch(b),
                    Some(serde_json::Value::Number(n)) => ParamValue::Number(n.as_f64().unwrap_or(f64::NAN)),
                    _ => return Err(err(ErrorCode::InvalidInput, "set_parameter needs a number or boolean value")),
                };
                let (v, c) = s.viewer.set_param(name, value, input.clamp.unwrap_or(false)).map_err(|e| match e {
                    ParamError::Unknown(n) => err(ErrorCode::UnknownParam, format!("no parameter {n:?}")),
                    ParamError::OutOfRange { name, value, range } => LumenError { code: ErrorCode::OutOfRange, message: format!("{name} = {value} is outside {range:?}"), details: Some(serde_json::json!({"range": [range.0, range.1]})) },
                    ParamError::WrongKind(n) => err(ErrorCode::InvalidInput, format!("wrong kind of value for {n:?}")),
                    ParamError::Rejected(m) => err(ErrorCode::ValidationFailed, m),
                })?;
                applied = Some(param_json(v));
                clamped = Some(c);
            }
        }
        let out = ControlOutput { sim_time: s.viewer.sim_time(), state_hash: hash_hex(s.viewer.state_hash()), playing: s.playing, value_applied: applied, clamped };
        self.changed();
        Ok(out)
    }

    /// Positions, velocities, parameter values, physics grade and the state hash.
    pub fn get_state(&self, input: GetStateInput) -> Result<StateOutput, LumenError> {
        self.require(Tool::GetState)?;
        let s = self.session(&input.session_id)?;
        let scene = s.viewer.scene();
        let entities = scene.bodies.iter().filter(|(id, _)| input.entities.as_ref().is_none_or(|want| want.contains(id))).map(|(id, h)| {
            let b = scene.world.body(*h);
            let (p, v, q) = (b.transform.position, b.linear_velocity, b.transform.orientation);
            EntityState { id: id.clone(), position: [p.x, p.y, p.z], velocity: [v.x, v.y, v.z], orientation: [q.x, q.y, q.z, q.w] }
        }).collect();
        Ok(StateOutput {
            session_id: input.session_id.clone(), spec_version: s.version, sim_time: s.viewer.sim_time(), state_hash: hash_hex(s.viewer.state_hash()),
            playing: s.playing, entities, params: params(&s.viewer), physics: physics(scene),
        })
    }

    /// Render the session's view to PNG, headlessly. Width at most 1920, height at most 1080.
    pub fn capture_view(&mut self, input: CaptureInput) -> Result<Capture, LumenError> {
        self.require(Tool::CaptureView)?;
        let (w, h) = (input.width.unwrap_or(800), input.height.unwrap_or(600));
        if !(16..=1920).contains(&w) || !(16..=1080).contains(&h) { return Err(err(ErrorCode::InvalidInput, "width must be 16..=1920 and height 16..=1080")); }
        let s = self.session_mut(&input.session_id)?;
        if let Some(c) = input.camera {
            if !(c.distance.is_finite() && c.distance > 0.0 && c.yaw_deg.is_finite() && c.pitch_deg.is_finite() && c.target.iter().all(|v| v.is_finite())) {
                return Err(err(ErrorCode::InvalidInput, "camera values must be finite, distance > 0"));
            }
            let mut cam = s.viewer.camera();
            cam.yaw = c.yaw_deg.to_radians() as f32;
            cam.pitch = (c.pitch_deg.to_radians() as f32).clamp(-1.5, 1.5);
            cam.distance = c.distance as f32;
            cam.target = lumen_sim_vec(c.target);
            s.viewer.set_camera(cam);
        }
        let rgba = s.viewer.capture_rgba(w, h);
        let png = lumen_ui::encode_png(w, h, &rgba).map_err(|e| err(ErrorCode::NoRenderer, e))?;
        let cam = s.viewer.camera();
        Ok(Capture { png, info: CaptureInfo { width: w, height: h, camera: CameraSpecOut {
            yaw_deg: (cam.yaw as f64).to_degrees(), pitch_deg: (cam.pitch as f64).to_degrees(), distance: cam.distance as f64, target: [cam.target.x, cam.target.y, cam.target.z] } } })
    }

    /// "Why?" for an element: its trust label and the source passages behind it, marked untrusted.
    pub fn explain(&self, input: ExplainInput) -> Result<ExplainOutput, LumenError> {
        self.require(Tool::Explain)?;
        let s = self.session(&input.session_id)?;
        let label = s.viewer.label_of(&input.element_id).ok_or_else(|| err(ErrorCode::NotFound, format!("no trust label for {:?}", input.element_id)))?;
        let trust = match label.trust { Trust::Sourced => "sourced", Trust::Template => "template", Trust::Assumed => "assumed", Trust::AiGenerated => "ai_generated", Trust::Ocr => "ocr" };
        let passages: Vec<Passage> = label.provenance.iter().map(|p| Passage { text: p.quote.clone(), doc: p.doc.clone(), locator: locator(&p.locator) }).collect();
        let (mut answer, mut llm_note) = (None, None);
        if let Some(llm) = self.llm() {
            // PRD-3 §6: an answer with no citation is rejected and not shown; with no passages there is nothing to cite.
            if passages.is_empty() { llm_note = Some("no source passages to cite, so no AI answer".to_string()); }
            else { match llm::cited_answer(llm, &input.element_id, trust, &passages) { Ok(a) => answer = Some(a), Err(e) => llm_note = Some(logged("why", e)) } }
        }
        Ok(ExplainOutput { element_id: input.element_id.clone(), trust: trust.into(), passages, untrusted: true, answer, llm_note })
    }
}

fn lumen_sim_vec(v: [f64; 3]) -> lumen_sim::Vec3 { lumen_sim::Vec3::new(v[0], v[1], v[2]) }

fn wants_dataset(spec: &Session) -> bool {
    spec.entities.iter().any(|e| matches!(e, lumen_core::spec::Entity::Surface { source: lumen_core::spec::SurfaceSource::Dataset(_), .. }))
}

/// Report (and log) why a model's answer was not used.
fn logged(what: &str, reason: String) -> String {
    let note = format!("language model {what} not used: {reason}; the template result was kept");
    eprintln!("lumen: {note}");
    note
}

fn hash_hex(h: u64) -> String { format!("{h:016x}") }

fn param_json(v: ParamValue) -> serde_json::Value {
    match v { ParamValue::Number(x) => serde_json::json!(x), ParamValue::Switch(b) => serde_json::json!(b), ParamValue::Choice(i) => serde_json::json!(i) }
}

fn params(v: &Viewer) -> Vec<ParamInfo> {
    v.spec().params.iter().map(|p| {
        let value = v.param_values().get(p.name()).copied().map(param_json).unwrap_or(serde_json::Value::Null);
        match p {
            lumen_core::spec::Param::Slider { name, unit, range, .. } => ParamInfo { name: name.clone(), value, unit: Some(unit.clone()), range: Some([range.0, range.1]) },
            other => ParamInfo { name: other.name().to_string(), value, unit: None, range: None },
        }
    }).collect()
}

fn physics(scene: &lumen_core::build::Scene) -> PhysicsInfo {
    use lumen_core::spec::SolverChoice;
    PhysicsInfo {
        solver: match &scene.solver { SolverChoice::Native => "native".into(), SolverChoice::Rapier => "rapier".into(), SolverChoice::Backend(b) => b.clone() },
        grade: match scene.grade { lumen_sim::report::Grade::VerifiedEngineering => "verified_engineering".into(), lumen_sim::report::Grade::SimplifiedPreview => "simplified_preview".into() },
    }
}

fn report(spec: &Session) -> ValidationReport {
    let v = lumen_core::validate(spec);
    let issues = |l: &[lumen_core::validate::Issue]| l.iter().map(|i| Issue { path: i.path.clone(), message: i.message.clone() }).collect();
    let ok = v.is_ok();
    ValidationReport {
        valid: ok, errors: issues(&v.errors), warnings: Vec::new(), // the validator reports errors only
        physics: ok.then(|| lumen_core::build(spec, &lumen_core::defaults(spec)).ok().map(|s| physics(&s))).flatten(),
    }
}

fn validation_failed(r: ValidationReport) -> LumenError {
    LumenError { code: ErrorCode::ValidationFailed, message: format!("the Spec has {} error(s)", r.errors.len()), details: Some(serde_json::to_value(&r.errors).expect("issues serialise")) }
}

fn locator(l: &Locator) -> String {
    match l {
        Locator::Heading { path, line } => if path.is_empty() { format!("line {line}") } else { format!("line {line} ({})", path.join(" > ")) },
        Locator::Page { n, bbox: Some(b) } => format!("page {n}, box [{:.1}, {:.1}, {:.1}, {:.1}]", b[0], b[1], b[2], b[3]),
        Locator::Page { n, bbox: None } => format!("page {n}"),
        Locator::Line { file, line } => format!("{file}, line {line}"),
        Locator::Cell { idx, line } => format!("cell {idx}, line {line}"),
        Locator::Row { row, col } => if col.is_empty() { format!("row {row}") } else { format!("row {row}, column {col}") },
        Locator::Dom { path } => path.clone(),
        Locator::Pointer { json_pointer } => json_pointer.clone(),
    }
}

fn ingest_error(e: lumen_ingest::IngestError) -> LumenError {
    use lumen_ingest::IngestError::*;
    let code = match &e { UnsupportedFormat(_) => ErrorCode::UnsupportedFormat, NoTextLayer(_) => ErrorCode::NoTextLayer, LimitExceeded(_) => ErrorCode::LimitExceeded, Unreadable(_) => ErrorCode::InvalidInput };
    err(code, e.to_string())
}

fn gen_error(e: lumen_gen::GenError) -> LumenError {
    match e {
        lumen_gen::GenError::NotImplemented(a) => err(ErrorCode::InvalidInput, format!("no session builder for archetype {a:?}")),
        other => err(ErrorCode::ValidationFailed, other.to_string()),
    }
}

#[cfg(test)]
mod tests;
