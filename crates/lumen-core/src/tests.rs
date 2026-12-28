use crate::build::{build, defaults, BuildError, ParamValue};
use crate::spec::*;
use crate::validate::validate;
use lumen_sim::report::Grade;
use std::collections::BTreeMap;

/// The RON example from PRD §8.6, verbatim.
const PRD_EXAMPLE: &str = r#"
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
"#;

#[test]
fn prd_example_parses_validates_and_round_trips_through_json() {
    let s = Session::from_ron(PRD_EXAMPLE).unwrap();
    assert_eq!(s.title, "Projectile Motion with Drag");
    assert_eq!(s.rules, vec![Rule::Gravity(9.81), Rule::Drag { coeff: 0.47 }]);
    let v = validate(&s);
    assert!(v.is_ok(), "{:?}", v.errors);
    assert_eq!(v.solver, SolverChoice::Native, "no Collision rule, so no contacts");
    assert_eq!(Session::from_json(&s.to_json()).unwrap(), s, "JSON is the canonical form of the same Spec");
}

/// Projectile with a 45 degree launch bound from a slider: the range must match v^2 / g.
#[test]
fn projectile_spec_flies_the_analytic_range() {
    let json = r#"{
        "version": 1, "seed": 1, "title": "Projectile", "archetype": "mechanics", "level": "Intro",
        "entities": [{"Body": {"id": "ball", "shape": {"Sphere": 0.1}, "mass": 1.0, "velocity": [20.0, 0.0, 0.0]}}],
        "rules": [{"Gravity": 9.81}],
        "params": [{"Slider": {"name": "angle", "unit": "deg", "range": [0.0, 90.0], "default": 45.0}}],
        "bindings": {"angle": "ball.launch_angle"}
    }"#;
    let s = Session::from_json(json).unwrap();
    let mut scene = build(&s, &defaults(&s)).unwrap();
    assert_eq!(scene.grade, Grade::VerifiedEngineering, "contact-free rigid bodies are Verified");
    let h = scene.handle("ball").unwrap();
    let v0 = scene.world.body(h).linear_velocity;
    assert!((v0.x - v0.y).abs() < 1e-12 && (v0.length() - 20.0).abs() < 1e-12, "45 degrees, speed kept");
    loop {
        scene.step(1.0 / 960.0);
        if scene.world.body(h).transform.position.y < 0.0 { break; }
    }
    let range = 20.0 * 20.0 / 9.81;
    assert!((scene.world.body(h).transform.position.x - range).abs() / range < 0.005);

    let mut steep = defaults(&s);
    steep.insert("angle".into(), ParamValue::Number(80.0));
    let scene = build(&s, &steep).unwrap();
    assert!(scene.world.body(h).linear_velocity.y > 19.0, "a slider change rebuilds with the new angle");
    steep.insert("angle".into(), ParamValue::Number(120.0));
    assert!(matches!(build(&s, &steep), Err(BuildError::BadParam(_))), "out-of-range values are refused");
}

#[test]
fn spring_rule_oscillates_with_the_reduced_mass_period() {
    let s = Session::from_ron(r#"Session(version: 1, seed: 0, title: "Spring", archetype: "mechanics", level: Intro,
        entities: [Body(id: "a", shape: Sphere(0.1), mass: 1.0, position: (0, 0, 0)),
                   Body(id: "b", shape: Sphere(0.1), mass: 3.0, position: (1.5, 0, 0))],
        rules: [Spring(a: "a", b: "b", k: 12.0, rest: 1.0)])"#).unwrap();
    let mut scene = build(&s, &defaults(&s)).unwrap();
    let mu: f64 = 1.0 * 3.0 / 4.0;
    let period = 2.0 * std::f64::consts::PI * (mu / 12.0).sqrt();
    let dt = 1.0 / 4000.0;
    for _ in 0..(period / dt).round() as usize { scene.step(dt); }
    let (a, b) = (scene.handle("a").unwrap(), scene.handle("b").unwrap());
    let len = (scene.world.body(b).transform.position - scene.world.body(a).transform.position).length();
    assert!((len - 1.5).abs() < 0.01, "back to the starting stretch after one period: {len}");
    let p = scene.world.body(a).linear_momentum() + scene.world.body(b).linear_momentum();
    assert!(p.length() < 1e-9, "internal forces conserve momentum");
}

#[test]
fn collision_rule_selects_rapier_and_the_ball_lands() {
    let s = Session::from_ron(r#"Session(version: 1, seed: 0, title: "Drop", archetype: "mechanics", level: Intro,
        entities: [Body(id: "floor", shape: Box(10, 1, 10), mass: 0, fixed: true, position: (0, -0.5, 0)),
                   Body(id: "ball", shape: Sphere(0.25), mass: 1, position: (0, 2, 0))],
        rules: [Gravity(9.81), Collision(restitution: 0.0, friction: 0.6)])"#).unwrap();
    let mut scene = build(&s, &defaults(&s)).unwrap();
    assert_eq!(scene.solver, SolverChoice::Rapier);
    assert_eq!(scene.grade, Grade::SimplifiedPreview, "contact scenes are capped at preview");
    for _ in 0..360 { scene.step(1.0 / 120.0); }
    let y = scene.world.body(scene.handle("ball").unwrap()).transform.position.y;
    assert!((y - 0.25).abs() < 0.01, "rests on the floor: {y}");
}

#[test]
fn coulomb_rule_pushes_like_charges_apart() {
    let s = Session::from_ron(r#"Session(version: 1, seed: 0, title: "Charges", archetype: "mechanics", level: Intro,
        entities: [Body(id: "p", shape: Sphere(0.1), mass: 1, charge: 1e-3, position: (0, 0, 0)),
                   Body(id: "q", shape: Sphere(0.1), mass: 1, charge: 1e-3, position: (1, 0, 0))],
        rules: [Coulomb(k: 8.9875517923e9)])"#).unwrap();
    let mut scene = build(&s, &defaults(&s)).unwrap();
    scene.step(1e-4);
    let a = scene.world.body(scene.handle("q").unwrap()).linear_velocity.x;
    let expected = 8.9875517923e9 * 1e-6 * 1e-4; // F = k q^2 / r^2 with r = 1, m = 1
    assert!((a - expected).abs() / expected < 1e-9);
}

#[test]
fn validator_reports_every_problem_with_a_path() {
    let s = Session::from_ron(r#"Session(version: 2, seed: 0, title: "Broken", archetype: "mechanics", level: Intro,
        physics: (solver: Some(native)),
        entities: [Body(id: "ball", shape: Sphere(-1), mass: 1), Body(id: "ball", shape: Sphere(1), mass: 0)],
        rules: [Collision(restitution: 2.0, friction: 0.5), Spring(a: "ball", b: "ghost", k: 1, rest: 1)],
        params: [Slider(name: "m", unit: "m/s", range: (1, 5), default: 9)],
        bindings: {"m": "ball.mass", "nope": "ball.mass"},
        steps: [Step(text: "x", highlight: Some("ghost"))],
        labels: {"Gravity": (trust: Sourced)})"#).unwrap();
    let v = validate(&s);
    let paths: Vec<&str> = v.errors.iter().map(|i| i.path.as_str()).collect();
    for want in ["version", "entities[0].shape", "entities[1]", "entities[1].mass", "rules[0]", "rules[1]", "physics.solver",
        "params[0]", "bindings.m", "bindings.nope", "steps[0].highlight", "labels.Gravity"] {
        assert!(paths.contains(&want), "missing error at {want}; got {paths:?}");
    }
    assert!(v.errors.iter().any(|i| i.path == "bindings.m" && i.message.contains("Speed")), "unit dimension mismatch is explained");
    assert!(matches!(build(&s, &defaults(&s)), Err(BuildError::Invalid(_))));
}

#[test]
fn unknown_fields_are_rejected_so_a_spec_cannot_claim_a_grade() {
    let err = Session::from_json(r#"{"version": 1, "seed": 0, "title": "t", "archetype": "mechanics", "level": "Intro", "grade": "VerifiedEngineering"}"#);
    assert!(err.is_err());
    let err = Session::from_ron(r#"Session(version: 1, seed: 0, title: "t", archetype: "m", level: Intro, entities: [Body(id: "a", shape: Sphere(1), mass: 1, colour: "red")])"#);
    assert!(err.is_err());
}

#[test]
fn toggles_drive_switches_and_unsupported_features_are_named() {
    let s = Session::from_ron(r#"Session(version: 1, seed: 0, title: "Float", archetype: "mechanics", level: Intro,
        entities: [Body(id: "ball", shape: Sphere(0.1), mass: 1, position: (0, 5, 0))],
        rules: [Gravity(9.81)],
        params: [Toggle(name: "g_on", default: false)],
        bindings: {"g_on": "ball.settings.gravity"})"#).unwrap();
    let mut scene = build(&s, &defaults(&s)).unwrap();
    for _ in 0..120 { scene.step(1.0 / 120.0); }
    assert_eq!(scene.world.body(scene.handle("ball").unwrap()).transform.position.y, 5.0, "toggle switched gravity off for the ball");

    let w = Session::from_ron(r#"Session(version: 1, seed: 0, title: "W", archetype: "waves", level: Intro, rules: [Wave(speed: 1, damping: 0)])"#).unwrap();
    assert_eq!(build(&w, &BTreeMap::new()).err(), Some(BuildError::Unsupported(vec!["Wave rule".into()])));
}

/// `schemas/session-spec.v1.json` is the published schema (PRD §6.4.1). Regenerate with
/// `LUMEN_WRITE_SCHEMA=1 cargo test -p lumen-core schema`.
#[test]
fn schema_file_is_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../schemas/session-spec.v1.json");
    let generated = crate::spec::json_schema();
    if std::env::var("LUMEN_WRITE_SCHEMA").is_ok() {
        std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
        std::fs::write(path, &generated).unwrap();
    }
    let on_disk = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(on_disk, generated, "schema changed: regenerate with LUMEN_WRITE_SCHEMA=1");
}

/// The example specs shipped in `examples/` must validate and build.
#[test]
fn example_specs_validate_and_build() {
    for (name, text) in [("sandbox", include_str!("../../../examples/sandbox.ron")), ("projectile", include_str!("../../../examples/projectile.ron"))] {
        let s = Session::from_ron(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let v = validate(&s);
        assert!(v.is_ok(), "{name}: {:?}", v.errors);
        build(&s, &defaults(&s)).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

/// The lesson's claim: without drag, complementary launch angles land (almost) together; with drag, the
/// steeper one falls short.
#[test]
fn projectile_lesson_claims_hold() {
    let s = Session::from_ron(include_str!("../../../examples/projectile.ron")).unwrap();
    let land = |angle: f64, drag: bool| {
        let mut p = defaults(&s);
        p.insert("angle".into(), ParamValue::Number(angle));
        p.insert("air_drag".into(), ParamValue::Switch(drag));
        let mut scene = build(&s, &p).unwrap();
        let h = scene.handle("ball").unwrap();
        let mut t = 0.0;
        while t < 0.2 || scene.world.body(h).transform.position.y > 0.21 { scene.step(1.0 / 240.0); t += 1.0 / 240.0; if t > 10.0 { break; } }
        scene.world.body(h).transform.position.x
    };
    let (a30, a60) = (land(30.0, false), land(60.0, false));
    assert!((a30 - a60).abs() / a30 < 0.03, "no drag: {a30} vs {a60}");
    let (d30, d60) = (land(30.0, true), land(60.0, true));
    assert!(d60 < d30 * 0.97, "with drag the steep shot falls short: {d30} vs {d60}");
}

/// `schemas/concept-graph.v1.json` is the published Concept Graph schema (PRD §8.5).
#[test]
fn concept_graph_schema_file_is_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../schemas/concept-graph.v1.json");
    let generated = crate::graph::json_schema();
    if std::env::var("LUMEN_WRITE_SCHEMA").is_ok() { std::fs::write(path, &generated).unwrap(); }
    assert_eq!(std::fs::read_to_string(path).unwrap_or_default(), generated, "schema changed: regenerate with LUMEN_WRITE_SCHEMA=1");
}

/// PRD §6.2.5 / §15.1: same Spec + seed + inputs => identical state_hash, on both solvers.
#[test]
fn same_spec_and_inputs_give_identical_state_hashes() {
    for (name, text) in [("sandbox (rapier)", include_str!("../../../examples/sandbox.ron")), ("projectile (rapier)", include_str!("../../../examples/projectile.ron"))] {
        let s = Session::from_ron(text).unwrap();
        let run = |angle: Option<f64>| {
            let mut p = defaults(&s);
            if let Some(a) = angle { p.insert("angle".into(), ParamValue::Number(a)); }
            let mut scene = build(&s, &p).unwrap();
            for _ in 0..240 { scene.step(1.0 / 120.0); }
            scene.state_hash()
        };
        assert_eq!(run(None), run(None), "{name}: two runs differ");
        if s.params.iter().any(|p| p.name() == "angle") { assert_ne!(run(None), run(Some(30.0)), "{name}: different inputs should differ"); }
    }
    let native = Session::from_ron(r#"Session(version: 1, seed: 0, title: "S", archetype: "mechanics", level: Intro,
        entities: [Body(id: "a", shape: Sphere(0.1), mass: 1, position: (0, 0, 0)), Body(id: "b", shape: Sphere(0.1), mass: 2, position: (1.5, 0, 0))],
        rules: [Spring(a: "a", b: "b", k: 12, rest: 1)])"#).unwrap();
    let run = || { let mut sc = build(&native, &defaults(&native)).unwrap(); for _ in 0..500 { sc.step(1e-3); } sc.state_hash() };
    assert_eq!(run(), run(), "native solver");
}

const STRING_SPEC: &str = r#"Session(version: 1, seed: 0, title: "Standing waves", archetype: "waves", level: Intro,
    entities: [Wave(id: "string", setup: String(length: 2.0, mode: 3, speed: 4.0))],
    params: [Slider(name: "mode", unit: "", range: (1, 8), default: 3, step: 1),
             Slider(name: "speed", unit: "m/s", range: (1, 10), default: 4, step: 0.5)],
    bindings: {"mode": "string.mode", "speed": "string.speed"})"#;

/// A plucked mode returns to its starting shape after one period T = 2L / (n c).
#[test]
fn wave_string_spec_runs_and_returns_after_one_period() {
    let s = Session::from_ron(STRING_SPEC).unwrap();
    let mut scene = build(&s, &defaults(&s)).unwrap();
    assert_eq!(scene.grade, Grade::VerifiedEngineering, "waves are a verified domain");
    let start = scene.waves[0].string.as_ref().unwrap().displacement().to_vec();
    let period = 2.0 * 2.0 / (3.0 * 4.0);
    let frames = 200;
    for _ in 0..frames { scene.advance(period / frames as f64); }
    let end = scene.waves[0].string.as_ref().unwrap().displacement();
    let err = start.iter().zip(end).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(err < 0.01, "back to the start after one period: max error {err}");

    let mut p = defaults(&s);
    p.insert("mode".into(), ParamValue::Number(5.0));
    let scene = build(&s, &p).unwrap();
    assert!(matches!(scene.waves[0].setup, WaveSetup::String { mode, .. } if mode == 5.0), "slider bound to the mode");
}

#[test]
fn wave_setups_are_validated_and_bindings_checked() {
    let bad = Session::from_ron(r#"Session(version: 1, seed: 0, title: "W", archetype: "waves", level: Intro,
        entities: [Wave(id: "glass", setup: Refraction(n1: 0.5, n2: 1.5, angle_deg: 95))],
        params: [Slider(name: "x", unit: "m", range: (0, 1), default: 0.5)],
        bindings: {"x": "glass.n2"})"#).unwrap();
    let v = validate(&bad);
    assert!(v.errors.iter().any(|i| i.path == "entities[0].setup"));
    assert!(v.errors.iter().any(|i| i.path == "bindings.x" && i.message.contains("Dimensionless")), "a length slider cannot drive an index: {:?}", v.errors);
    let ok = Session::from_ron(r#"Session(version: 1, seed: 0, title: "Slits", archetype: "waves", level: Intro,
        entities: [Wave(id: "slits", setup: TwoSource(wavelength: 5e-7, separation: 1e-4, screen: 1.0))],
        params: [Slider(name: "lambda", unit: "nm", range: (380, 750), default: 500)],
        bindings: {"lambda": "slits.wavelength"})"#).unwrap();
    let scene = build(&ok, &defaults(&ok)).unwrap();
    assert!(matches!(scene.waves[0].setup, WaveSetup::TwoSource { wavelength, .. } if (wavelength - 5e-7).abs() < 1e-18), "nm converted to metres");
}

/// A rod pendulum's period matches 2π√(L/g) with the finite-amplitude correction (1 + θ0²/16).
#[test]
fn rod_pendulum_period_matches_theory() {
    let s = Session::from_ron(r#"Session(version: 1, seed: 0, title: "Pendulum", archetype: "mechanics", level: Intro,
        entities: [Body(id: "pivot", shape: Sphere(0.05), mass: 1, fixed: true, position: (0, 3, 0)),
                   Body(id: "bob", shape: Sphere(0.1), mass: 1, position: (0.17364817766693033, 2.0151922469877919, 0))],
        rules: [Gravity(9.81), Rod(a: "pivot", b: "bob", length: 1.0)])"#).unwrap();
    let mut scene = build(&s, &defaults(&s)).unwrap();
    let bob = scene.handle("bob").unwrap();
    let dt = 1.0 / 120.0;
    let (mut t, mut last_x, mut crossings) = (0.0, scene.world.body(bob).transform.position.x, Vec::new());
    while crossings.len() < 5 && t < 20.0 {
        scene.step(dt);
        t += dt;
        let x = scene.world.body(bob).transform.position.x;
        if last_x > 0.0 && x <= 0.0 || last_x < 0.0 && x >= 0.0 { crossings.push(t - dt * x / (x - last_x)); }
        last_x = x;
    }
    let period = (crossings[4] - crossings[0]) / 2.0;
    let theta0: f64 = 10f64.to_radians();
    let expected = std::f64::consts::TAU * (1.0f64 / 9.81).sqrt() * (1.0 + theta0 * theta0 / 16.0);
    assert!((period - expected).abs() / expected < 0.005, "period {period:.4} s vs {expected:.4} s");
    let len = (scene.world.body(bob).transform.position - lumen_sim::Vec3::new(0.0, 3.0, 0.0)).length();
    assert!((len - 1.0).abs() < 1e-3, "rod length held: {len}");
}

#[test]
fn particles_are_seeded_deterministic_and_stay_above_the_floor() {
    let spec = r#"Session(version: 1, seed: 7, title: "Spray", archetype: "mechanics", level: Intro,
        entities: [Particles(id: "spray", count: 500, emitter: Point(0, 0.5, 0))], rules: [Gravity(9.81)])"#;
    let s = Session::from_ron(spec).unwrap();
    let run = |s: &Session| { let mut sc = build(s, &defaults(s)).unwrap(); for _ in 0..240 { sc.advance(1.0 / 60.0); } sc };
    let (a, b) = (run(&s), run(&s));
    assert_eq!(a.particles[0].positions.len(), 500);
    assert_eq!(a.state_hash(), b.state_hash(), "same seed, same cloud");
    assert!(a.particles[0].positions.iter().all(|p| p.y >= 0.0), "bounced off the floor");
    let other = Session { seed: 8, ..s };
    assert_ne!(run(&other).state_hash(), a.state_hash(), "a different seed gives a different cloud");
    assert_eq!(a.grade, Grade::SimplifiedPreview, "floor bounces have no named validation reference");
}

#[test]
fn lenient_symbols_read_what_the_parser_cannot() {
    use crate::expr::lenient_symbols;
    let s = lenient_symbols(r"R = \frac{E}{2k 1-\nu^{2}} ( _{2}) \frac{\partial F}{\partial u_z} . ??");
    for want in ["R", "E", "k", "nu", "F", "u", "partial"] { assert!(s.contains(want), "{want} in {s:?}"); }
    assert!(!s.contains("z"), "subscripts are not symbols");
    assert!(lenient_symbols(r"\sin\theta = x").contains("sin"));
}
