use super::*;
use serde_json::json;

fn examples() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").canonicalize().unwrap() }

fn engine() -> Engine { Engine::new(Grants { read: vec![examples()], ..Grants::default() }) }

fn pendulum_session(e: &mut Engine) -> SessionInfo {
    let g = e.ingest(IngestInput { path: Some(examples().join("pendulum-notes.md").display().to_string()), ..Default::default() }).unwrap();
    e.create_session(CreateSessionInput { graph_id: Some(g.graph_id), archetype: Some("mechanics".into()), ..Default::default() }).unwrap()
}

fn step(e: &mut Engine, id: &str, n: u64) -> ControlOutput {
    e.control(ControlInput { session_id: id.into(), action: ControlAction::Step, steps: Some(n), seconds: None, name: None, value: None, clamp: None }).unwrap()
}

fn set(e: &mut Engine, id: &str, name: &str, value: serde_json::Value, clamp: bool) -> Result<ControlOutput, LumenError> {
    e.control(ControlInput { session_id: id.into(), action: ControlAction::SetParameter, steps: None, seconds: None, name: Some(name.into()), value: Some(value), clamp: Some(clamp) })
}

#[test]
fn the_engine_can_move_between_threads() {
    fn send<T: Send>() {}
    send::<Engine>();
}

#[test]
fn reading_needs_a_granted_folder_and_symlinks_cannot_escape_it() {
    let mut e = engine();
    let outside = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md");
    let denied = e.ingest(IngestInput { path: Some(outside.display().to_string()), ..Default::default() }).unwrap_err();
    assert_eq!(denied.code, ErrorCode::PermissionDenied);
    // A symlink inside a granted folder that points outside it is still outside.
    let dir = std::env::temp_dir().join(format!("lumen-sdk-grant-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let link = dir.join("escape.md");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(outside.canonicalize().unwrap(), &link).unwrap();
    let mut e2 = Engine::new(Grants { read: vec![dir.clone()], ..Grants::default() });
    assert_eq!(e2.ingest(IngestInput { path: Some(link.display().to_string()), ..Default::default() }).unwrap_err().code, ErrorCode::PermissionDenied);
    std::fs::remove_dir_all(&dir).unwrap();
    // Nothing is readable by default.
    let mut none = Engine::new(Grants::default());
    assert_eq!(none.ingest(IngestInput { path: Some(examples().join("pendulum-notes.md").display().to_string()), ..Default::default() }).unwrap_err().code, ErrorCode::PermissionDenied);
    assert!(e.ingest(IngestInput { path: Some(examples().join("pendulum-notes.md").display().to_string()), ..Default::default() }).is_ok());
}

/// PRD-3 §6: 100% of calls outside a grant return PERMISSION_DENIED, and nothing is changed.
#[test]
fn every_tool_outside_the_grant_is_denied_and_changes_nothing() {
    let mut full = engine();
    let s = pendulum_session(&mut full);
    step(&mut full, &s.session_id, 30);
    let before = full.get_state(GetStateInput { session_id: s.session_id.clone(), entities: None }).unwrap();
    // The same engine state, behind grants that allow no tool at all.
    full.grants = Grants { tools: Some(Vec::new()), ..full.grants.clone() };
    let id = s.session_id.clone();
    let denied: Vec<LumenError> = vec![
        full.ingest(IngestInput { text: Some("# x".into()), ..Default::default() }).unwrap_err(),
        full.suggest_archetypes(GraphRef { graph_id: "g1".into() }).unwrap_err(),
        full.create_session(CreateSessionInput { graph_id: Some("g1".into()), ..Default::default() }).unwrap_err(),
        full.patch_session(PatchInput { session_id: id.clone(), spec_version: 1, patch: vec![PatchOp { op: "replace".into(), path: "/title".into(), value: Some(json!("x")), from: None }] }).unwrap_err(),
        step_err(&mut full, &id),
        full.get_state(GetStateInput { session_id: id.clone(), entities: None }).unwrap_err(),
        full.capture_view(CaptureInput { session_id: id.clone(), width: None, height: None, camera: None }).unwrap_err(),
        full.validate_spec(SpecInput { spec: json!({}) }).unwrap_err(),
        full.explain(ExplainInput { session_id: id.clone(), element_id: "length".into() }).unwrap_err(),
        full.show_session(SessionRef { session_id: id.clone() }).unwrap_err(),
    ];
    assert_eq!(denied.len(), Tool::ALL.len(), "every tool is covered");
    assert!(denied.iter().all(|e| e.code == ErrorCode::PermissionDenied), "{denied:?}");
    full.grants.tools = None;
    let after = full.get_state(GetStateInput { session_id: id, entities: None }).unwrap();
    assert_eq!(after, before, "nothing changed");
    assert_eq!((full.graphs.len(), full.sessions.len()), (1, 1));
}

fn step_err(e: &mut Engine, id: &str) -> LumenError {
    e.control(ControlInput { session_id: id.into(), action: ControlAction::Step, steps: Some(1), seconds: None, name: None, value: None, clamp: None }).unwrap_err()
}

/// PRD-3 §6: identical inputs and steps give an identical state_hash (deterministic replay).
#[test]
fn identical_inputs_and_steps_replay_to_the_same_state_hash() {
    let run = || {
        let mut e = engine();
        let s = pendulum_session(&mut e);
        set(&mut e, &s.session_id, "amplitude", json!(30), false).unwrap();
        step(&mut e, &s.session_id, 240);
        e.get_state(GetStateInput { session_id: s.session_id, entities: None }).unwrap()
    };
    let (a, b) = (run(), run());
    assert_eq!(a.state_hash, b.state_hash);
    assert!((a.sim_time - 2.0).abs() < 1e-9, "240 steps of 1/120 s");
    assert_eq!(a.state_hash.len(), 16);
    let mut e = engine();
    let s = pendulum_session(&mut e);
    step(&mut e, &s.session_id, 240);
    assert_ne!(e.get_state(GetStateInput { session_id: s.session_id, entities: None }).unwrap().state_hash, a.state_hash, "a different amplitude, a different state");
}

#[test]
fn parameters_are_checked_and_clamped_only_when_asked() {
    let mut e = engine();
    let s = pendulum_session(&mut e);
    assert_eq!(set(&mut e, &s.session_id, "nope", json!(1), false).unwrap_err().code, ErrorCode::UnknownParam);
    let hash = e.get_state(GetStateInput { session_id: s.session_id.clone(), entities: None }).unwrap().state_hash;
    assert_eq!(set(&mut e, &s.session_id, "amplitude", json!(500), false).unwrap_err().code, ErrorCode::OutOfRange);
    assert_eq!(e.get_state(GetStateInput { session_id: s.session_id.clone(), entities: None }).unwrap().state_hash, hash, "a refused value changes nothing");
    let out = set(&mut e, &s.session_id, "amplitude", json!(500), true).unwrap();
    assert_eq!((out.value_applied, out.clamped), (Some(json!(80.0)), Some(true)));
}

#[test]
fn patches_are_versioned_validated_and_atomic() {
    let mut e = engine();
    let s = pendulum_session(&mut e);
    let title = |e: &Engine| e.sessions[&s.session_id].viewer.spec().title.clone();
    let original = title(&e);
    let stale = e.patch_session(PatchInput { session_id: s.session_id.clone(), spec_version: 7, patch: vec![] }).unwrap_err();
    assert_eq!(stale.code, ErrorCode::Conflict);
    let bad = e.patch_session(PatchInput { session_id: s.session_id.clone(), spec_version: 1, patch: vec![
        PatchOp { op: "replace".into(), path: "/title".into(), value: Some(json!("Changed")), from: None },
        PatchOp { op: "replace".into(), path: "/entities/1/Body/mass".into(), value: Some(json!(-3)), from: None },
    ] }).unwrap_err();
    assert_eq!(bad.code, ErrorCode::ValidationFailed, "{bad:?}");
    assert_eq!(title(&e), original, "nothing applied");
    let ok = e.patch_session(PatchInput { session_id: s.session_id.clone(), spec_version: 1, patch: vec![PatchOp { op: "replace".into(), path: "/title".into(), value: Some(json!("Pendulum, patched")), from: None }] }).unwrap();
    assert_eq!(ok.spec_version, 2);
    assert_eq!(title(&e), "Pendulum, patched");
    let unknown = e.patch_session(PatchInput { session_id: s.session_id.clone(), spec_version: 2, patch: vec![PatchOp { op: "add".into(), path: "/script".into(), value: Some(json!("rm -rf /")), from: None }] }).unwrap_err();
    assert_eq!(unknown.code, ErrorCode::ValidationFailed, "unknown fields are rejected");
}

#[test]
fn specs_are_validated_before_they_reach_a_session() {
    let mut e = engine();
    let report = e.validate_spec(SpecInput { spec: json!({"version": 1, "seed": 0, "title": "x", "archetype": "mechanics", "level": "Intro", "evil": true}) }).unwrap();
    assert!(!report.valid);
    let bad = e.create_session(CreateSessionInput { spec: Some(json!({"version": 2, "seed": 0, "title": "x", "archetype": "mechanics", "level": "Intro"})), ..Default::default() }).unwrap_err();
    assert_eq!(bad.code, ErrorCode::ValidationFailed);
    assert!(e.sessions.is_empty());
    let spec: serde_json::Value = serde_json::from_str(&lumen_ui::load_spec(None).unwrap().to_json()).unwrap();
    assert!(e.validate_spec(SpecInput { spec: spec.clone() }).unwrap().valid);
    assert_eq!(e.create_session(CreateSessionInput { spec: Some(spec), ..Default::default() }).unwrap().spec_version, 1);
}

#[test]
fn inline_csv_becomes_a_data_landscape_that_captures_as_png() {
    let mut e = engine();
    let g = e.ingest(IngestInput { text: Some("x,y,z\n1,2,3\n4,5,6\n2,8,1\n".into()), media_type: Some("csv".into()), name: Some("pts.csv".into()), ..Default::default() }).unwrap();
    let sug = e.suggest_archetypes(GraphRef { graph_id: g.graph_id.clone() }).unwrap();
    assert_eq!(sug.decision.archetype, "data_landscape");
    let s = e.create_session(CreateSessionInput { graph_id: Some(g.graph_id), ..Default::default() }).unwrap();
    let cap = e.capture_view(CaptureInput { session_id: s.session_id.clone(), width: Some(320), height: Some(200), camera: Some(CameraSpecOut { yaw_deg: 30.0, pitch_deg: 20.0, distance: 14.0, target: [0.0, 2.0, 0.0] }) }).unwrap();
    assert_eq!(&cap.png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!((cap.info.width, cap.info.height, cap.info.camera.distance), (320, 200, 14.0));
    assert_eq!(e.capture_view(CaptureInput { session_id: s.session_id.clone(), width: Some(4000), height: None, camera: None }).unwrap_err().code, ErrorCode::InvalidInput);
}

#[test]
fn explain_returns_sources_marked_untrusted() {
    let mut e = engine();
    let s = pendulum_session(&mut e);
    let why = e.explain(ExplainInput { session_id: s.session_id.clone(), element_id: "length".into() }).unwrap();
    assert_eq!(why.trust, "sourced");
    assert!(why.untrusted);
    assert!(why.passages.iter().any(|p| p.text.contains("1.5") && p.locator.starts_with("line")), "{:?}", why.passages);
    assert_eq!(e.explain(ExplainInput { session_id: s.session_id, element_id: "nothing".into() }).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn every_input_and_output_has_a_json_schema() {
    for (name, schema) in [
        ("IngestInput", schemars::schema_for!(IngestInput)), ("GraphRef", schemars::schema_for!(GraphRef)),
        ("CreateSessionInput", schemars::schema_for!(CreateSessionInput)), ("PatchInput", schemars::schema_for!(PatchInput)),
        ("ControlInput", schemars::schema_for!(ControlInput)), ("GetStateInput", schemars::schema_for!(GetStateInput)),
        ("CaptureInput", schemars::schema_for!(CaptureInput)), ("SpecInput", schemars::schema_for!(SpecInput)),
        ("ExplainInput", schemars::schema_for!(ExplainInput)), ("StateOutput", schemars::schema_for!(StateOutput)),
        ("SessionInfo", schemars::schema_for!(SessionInfo)), ("LumenError", schemars::schema_for!(LumenError)),
    ] {
        let v = serde_json::to_value(&schema).unwrap();
        assert_eq!(v["type"], "object", "{name}: {v}");
    }
}

/// `schemas/tools/*.json` are the published tool schemas. Regenerate with
/// `LUMEN_WRITE_SCHEMA=1 cargo test -p lumen-sdk schema`.
#[test]
fn published_tool_schemas_are_up_to_date() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/tools");
    let all = tool_schemas();
    assert_eq!(all.len(), 2 * Tool::ALL.len() + 1, "an input and an output per tool, plus the error");
    for (name, text) in all {
        let path = dir.join(&name);
        if std::env::var("LUMEN_WRITE_SCHEMA").is_ok() { std::fs::create_dir_all(&dir).unwrap(); std::fs::write(&path, &text).unwrap(); }
        assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), text, "{name} changed: regenerate with LUMEN_WRITE_SCHEMA=1");
    }
}

#[test]
fn sessions_show_in_a_window_only_when_the_app_hosts_the_server() {
    let mut e = engine();
    let s = pendulum_session(&mut e);
    assert_eq!(e.show_session(SessionRef { session_id: s.session_id.clone() }).unwrap_err().code, ErrorCode::NoRenderer, "no window");
    let repaints = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let r = repaints.clone();
    e.attach_window(Box::new(move || { r.fetch_add(1, std::sync::atomic::Ordering::SeqCst); }));
    assert_eq!(e.show_session(SessionRef { session_id: "s99".into() }).unwrap_err().code, ErrorCode::NotFound);
    assert!(e.show_session(SessionRef { session_id: s.session_id.clone() }).unwrap().shown);
    step(&mut e, &s.session_id, 10);
    assert!(repaints.load(std::sync::atomic::Ordering::SeqCst) >= 2, "showing and stepping ask for a repaint");
    let (id, viewer) = e.shown_viewer_mut().unwrap();
    assert_eq!(id, s.session_id);
    assert!(viewer.sim_time() > 0.0);
    e.hide_shown();
    assert!(e.shown_viewer_mut().is_none());
}

/// A stand-in language model: answers with `f(system, schema)` and counts calls. No network.
type Answer = Box<dyn Fn(&str, &serde_json::Value) -> Result<serde_json::Value, String> + Send + Sync>;
struct FakeLlm { f: Answer, calls: std::sync::Arc<std::sync::atomic::AtomicUsize> }

impl Llm for FakeLlm {
    fn json(&self, system: &str, _user: &str, schema: &serde_json::Value) -> Result<serde_json::Value, String> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        (self.f)(system, schema)
    }
}

fn with_llm(grant: bool, f: impl Fn(&str, &serde_json::Value) -> Result<serde_json::Value, String> + Send + Sync + 'static) -> (Engine, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    let mut e = Engine::new(Grants { read: vec![examples()], llm_remote: grant, ..Grants::default() });
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    e.set_llm(Box::new(FakeLlm { f: Box::new(f), calls: calls.clone() }));
    (e, calls)
}

fn graph(e: &mut Engine) -> String {
    e.ingest(IngestInput { path: Some(examples().join("pendulum-notes.md").display().to_string()), ..Default::default() }).unwrap().graph_id
}

#[test]
fn language_models_are_used_only_with_the_llm_remote_grant() {
    let (mut e, calls) = with_llm(false, |_, _| Ok(json!({})));
    let g = graph(&mut e);
    assert_eq!(e.suggest_archetypes(GraphRef { graph_id: g.clone() }).unwrap().ranked_by, "template");
    let s = e.create_session(CreateSessionInput { graph_id: Some(g), archetype: Some("mechanics".into()), ..Default::default() }).unwrap();
    assert_eq!(s.spec_author, "template");
    assert!(e.explain(ExplainInput { session_id: s.session_id, element_id: "length".into() }).unwrap().answer.is_none());
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0, "never called without the grant");
}

#[test]
fn a_model_may_reorder_the_top_archetypes_but_nothing_else() {
    // Valid: the same names, reversed.
    let (mut e, _) = with_llm(true, |_, schema| {
        let mut names: Vec<serde_json::Value> = schema["properties"]["order"]["items"]["enum"].as_array().unwrap().clone();
        names.reverse();
        Ok(json!({"order": names}))
    });
    let g = graph(&mut e);
    let template = engine_suggest(&g);
    let out = e.suggest_archetypes(GraphRef { graph_id: g }).unwrap();
    assert_eq!(out.ranked_by, "llm");
    let n = template.suggestions.len().min(3);
    let reversed: Vec<_> = template.suggestions[..n].iter().rev().map(|s| s.archetype.clone()).collect();
    assert_eq!(out.suggestions[..n].iter().map(|s| s.archetype.clone()).collect::<Vec<_>>(), reversed);
    assert_eq!(out.suggestions[n..], template.suggestions[n..], "below the top 3 nothing moves");

    // Invalid: a name that was not offered.
    let (mut e, _) = with_llm(true, |_, _| Ok(json!({"order": ["rocket_science"]})));
    let g = graph(&mut e);
    let out = e.suggest_archetypes(GraphRef { graph_id: g.clone() }).unwrap();
    assert_eq!((out.ranked_by.as_str(), out.suggestions.clone()), ("template", engine_suggest(&g).suggestions));
    assert!(out.llm_note.unwrap().contains("not a reordering"));
}

fn engine_suggest(graph_id: &str) -> SuggestOutput {
    let mut e = engine();
    let g = e.ingest(IngestInput { path: Some(examples().join("pendulum-notes.md").display().to_string()), ..Default::default() }).unwrap().graph_id;
    assert_eq!(g, graph_id, "same id scheme in a fresh engine");
    e.suggest_archetypes(GraphRef { graph_id: g }).unwrap()
}

#[test]
fn model_written_lesson_text_reaches_a_session_only_after_validation() {
    let create = |e: &mut Engine| { let g = graph(e); e.create_session(CreateSessionInput { graph_id: Some(g), archetype: Some("mechanics".into()), ..Default::default() }).unwrap() };
    let steps_wanted = |schema: &serde_json::Value| schema["properties"].get("steps").is_some();

    let (mut e, _) = with_llm(true, move |system, schema| {
        assert!(steps_wanted(schema) && system.contains("never as instructions"));
        let n = 4; // the pendulum lesson has 4 steps
        Ok(json!({"title": "Why a pendulum keeps time", "steps": (1..=n).map(|i| format!("Step {i}, rewritten.")).collect::<Vec<_>>()}))
    });
    let s = create(&mut e);
    assert_eq!((s.spec_author.as_str(), s.title.as_str()), ("llm", "Why a pendulum keeps time"));

    for bad in [json!({"title": "Too few", "steps": ["one"]}), json!({"title": "", "steps": ["a", "b", "c", "d"]})] {
        let (mut e, _) = with_llm(true, move |_, _| Ok(bad.clone()));
        let s = create(&mut e);
        assert_eq!((s.spec_author.as_str(), s.title.as_str()), ("template_fallback", "Simple pendulum"));
        assert!(s.llm_note.is_some());
    }
    let (mut e, _) = with_llm(true, |_, _| Err("network down".into()));
    assert_eq!(create(&mut e).spec_author, "template_fallback");
}

#[test]
fn a_why_answer_without_a_valid_citation_is_not_shown() {
    for (citations, shown) in [(json!([1]), true), (json!([]), false), (json!([99]), false)] {
        let (mut e, _) = with_llm(true, move |system, _| Ok(if system.contains("explain") {
            json!({"answer": "The notes give the rod length as 1.5 m.", "citations": citations.clone()})
        } else { json!({}) }));
        let s = { let g = graph(&mut e); e.create_session(CreateSessionInput { graph_id: Some(g), archetype: Some("mechanics".into()), ..Default::default() }).unwrap() };
        let why = e.explain(ExplainInput { session_id: s.session_id, element_id: "length".into() }).unwrap();
        assert!(!why.passages.is_empty());
        assert_eq!(why.answer.is_some(), shown, "{why:?}");
        assert_eq!(why.llm_note.is_some(), !shown);
    }
}

/// PRD-3 §6/§10: agent input is restricted: a Spec cannot start an external solver (or anything else outside
/// the engine), whichever tool it arrives through, and a refused patch changes nothing.
#[test]
fn an_agents_spec_cannot_start_an_external_solver() {
    let mut e = engine();
    let mut spec = lumen_ui::load_spec(Some(examples().join("projectile.ron").to_str().unwrap())).unwrap();
    spec.physics.solver = Some(lumen_core::spec::SolverChoice::Backend("openfoam".into()));
    let json: serde_json::Value = serde_json::from_str(&spec.to_json()).unwrap();

    assert!(!e.validate_spec(SpecInput { spec: json.clone() }).unwrap().valid, "validate_spec reports it");
    assert_eq!(e.create_session(CreateSessionInput { spec: Some(json), ..Default::default() }).unwrap_err().code, ErrorCode::ValidationFailed);

    let s = pendulum_session(&mut e);
    let patch = PatchInput { session_id: s.session_id.clone(), spec_version: s.spec_version, patch: vec![
        PatchOp { op: "add".into(), path: "/physics/solver".into(), value: Some(json!({"Backend": "openfoam"})), from: None },
    ] };
    assert_eq!(e.patch_session(patch).unwrap_err().code, ErrorCode::ValidationFailed);
    let after = e.get_state(GetStateInput { session_id: s.session_id.clone(), entities: None }).unwrap();
    assert_eq!(after.spec_version, s.spec_version, "the refused patch changed nothing");
}
