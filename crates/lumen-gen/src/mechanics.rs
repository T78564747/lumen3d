//! Mechanics Spec Builder: picks a scenario (projectile, spring, or free fall) from the graph, takes the
//! values the document states (g, launch speed and angle, mass, stiffness, height), and labels every
//! element Sourced (with its provenance) or Template (a default) per PRD §6.2.7.

use crate::{corpus, equation_symbols, stem};
use lumen_core::graph::{ConceptGraph, Node, NodeKind};
use lumen_core::spec::*;
use lumen_core::units::Dimension;
use std::collections::BTreeMap;

/// A value from the document (SI) with where it came from, or a default.
#[derive(Clone)]
pub(crate) struct Value { pub v: f64, pub from: Option<Provenance> }

fn find<'a>(g: &'a ConceptGraph, symbols: &[&str], dim: Option<Dimension>) -> Option<&'a Node> {
    let vars: Vec<&Node> = g.of_kind(NodeKind::Variable).filter(|n| n.variable.as_ref().is_some_and(|v| v.value.is_some())).collect();
    vars.iter().find(|n| symbols.contains(&n.label.as_str())).or_else(|| vars.iter().find(|n| symbols.contains(&stem(&n.label))))
        .or_else(|| dim.and_then(|d| vars.iter().find(|n| n.variable.as_ref().and_then(|v| v.unit) == Some(d)))).copied()
}

pub(crate) fn value(g: &ConceptGraph, symbols: &[&str], dim: Option<Dimension>, default: f64) -> Value {
    match find(g, symbols, dim) {
        Some(n) => Value { v: n.variable.as_ref().and_then(|v| v.value).expect("filtered"), from: n.provenance.first().cloned() },
        None => Value { v: default, from: None },
    }
}

pub(crate) fn label(v: &Value) -> Label {
    match &v.from {
        Some(p) => Label { trust: Trust::Sourced, provenance: vec![p.clone()] },
        None => Label { trust: Trust::Template, provenance: Vec::new() },
    }
}

fn line_of(p: &Provenance) -> Option<u32> {
    match &p.locator { Locator::Heading { line, .. } | Locator::Line { line, .. } => Some(*line), Locator::Page { n, .. } => Some(*n), _ => None }
}

fn body(id: &str, shape: ShapeSpec, mass: f64, position: [f64; 3]) -> Body {
    Body { id: id.into(), shape, mass, material: None, position, velocity: [0.0; 3], fixed: false, restitution: None, friction: None, charge: 0.0, settings: None }
}

pub fn mechanics(g: &ConceptGraph) -> Session {
    let text = corpus(g);
    let eqs = equation_symbols(g);
    let has = |s: &str| eqs.iter().any(|(_, set)| set.contains(s));
    let first_concept = g.of_kind(NodeKind::Concept).next();
    let title = first_concept.map(|c| c.label.clone()).unwrap_or_else(|| g.source_id.clone());
    let mut source: Vec<Provenance> = first_concept.and_then(|c| c.provenance.first().cloned()).into_iter().collect();
    let mut labels = BTreeMap::new();
    let mut steps = Vec::new();

    let gravity = value(g, &["g"], Some(Dimension::Acceleration), 9.81);
    labels.insert("Gravity".to_string(), label(&gravity));
    let drag = ["air resistance", "drag"].iter().any(|k| text.contains(k));
    let mut rules = vec![Rule::Gravity(gravity.v)];
    if drag { rules.push(Rule::Drag { coeff: 0.47 }); labels.insert("Drag".into(), Label { trust: Trust::Assumed, provenance: Vec::new() }); }

    // Opening step: what the document says, with its first equations cited.
    let summary = first_concept.and_then(|c| c.text.clone()).unwrap_or_default();
    let summary: String = summary.chars().take(220).collect();
    if !summary.is_empty() { steps.push(Step { text: summary, highlight: None, set_params: BTreeMap::new(), camera: None, wait_for: None }); }
    for n in g.of_kind(NodeKind::Equation).filter(|n| n.equation.as_ref().is_some_and(|e| e.ast.is_some())).take(2) {
        let where_ = n.provenance.first().and_then(line_of).map(|l| format!(" (line {l} of {})", g.source_id)).unwrap_or_default();
        steps.push(Step { text: format!("This scene follows ${}${where_}.", n.label), highlight: None, set_params: BTreeMap::new(), camera: None, wait_for: None });
        source.extend(n.provenance.first().cloned());
    }

    // The scenario the document is most about: mentions over the whole text, with a matching equation or
    // stated value counting like five mentions (a single passing "pendulum" must not win over 21 "trajectory").
    let mentions = |words: &[&str]| -> f64 {
        words.iter().map(|w| g.text.as_ref().filter(|t| t.words > 0).map_or_else(|| text.matches(w).count() as u64, |t| t.count(w)) as f64).sum()
    };
    let pendulum_score = mentions(&["pendulum"]) + if has("T") && has("L") && has("g") { 5.0 } else { 0.0 };
    let spring_score = mentions(&["spring", "hooke"]) + if find(g, &["k"], Some(Dimension::Stiffness)).is_some() { 5.0 } else { 0.0 };
    let projectile_score = mentions(&["projectile", "trajectory", "launch"]) + if has("theta") || has("alpha") { 5.0 } else { 0.0 };
    let best = pendulum_score.max(spring_score).max(projectile_score);
    let pendulum = best > 0.0 && pendulum_score == best;
    let spring = best > 0.0 && !pendulum && spring_score == best;
    let projectile = best > 0.0 && !pendulum && !spring && projectile_score == best;
    let (entities, params, bindings, interactions, archetype_steps);
    if pendulum {
        let len = value(g, &["L", "l"], Some(Dimension::Length), 1.0);
        let amp = value(g, &["theta_0", "theta", "alpha"], Some(Dimension::Angle), 15f64.to_radians());
        let (l, a) = (len.v.clamp(0.1, 20.0), amp.v.to_degrees().clamp(1.0, 80.0));
        let mut pivot = body("pivot", ShapeSpec::Box([0.4, 0.1, 0.4]), 0.0, [0.0, l + 1.0, 0.0]);
        pivot.fixed = true;
        pivot.material = Some("steel".into());
        let mut bob = body("bob", ShapeSpec::Sphere((l * 0.08).clamp(0.08, 0.4)), 1.0, [l * a.to_radians().sin(), l + 1.0 - l * a.to_radians().cos(), 0.0]);
        bob.material = Some("yellow".into());
        entities = vec![Entity::Body(pivot), Entity::Body(bob)];
        rules.push(Rule::Rod { a: "pivot".into(), b: "bob".into(), length: l });
        params = vec![
            Param::Slider { name: "length".into(), unit: "m".into(), range: (0.1, (l * 3.0).max(3.0).round()), default: l, step: 0.05 },
            Param::Slider { name: "amplitude".into(), unit: "deg".into(), range: (1.0, 80.0), default: a.round(), step: 1.0 },
            gravity_slider(),
        ];
        bindings = BTreeMap::from([("length".to_string(), "bob.rod_length".to_string()), ("amplitude".to_string(), "bob.rod_angle".to_string()), ("gravity".to_string(), "world.gravity".to_string())]);
        labels.insert("length".into(), label(&len));
        labels.insert("amplitude".into(), label(&amp));
        labels.insert("bob".into(), Label { trust: Trust::Template, provenance: Vec::new() });
        interactions = vec![Interaction::Drag("bob".into()), Interaction::Orbit];
        let small = std::f64::consts::TAU * (l / gravity.v).sqrt();
        archetype_steps = vec![
            Step { text: format!("A {l:.2} m pendulum swings with period 2π√(L/g) ≈ {small:.2} s for small swings; at {a:.0}° it is about {:.2} s.", small * (1.0 + a.to_radians().powi(2) / 16.0)),
                highlight: Some("bob".into()), set_params: BTreeMap::new(), camera: Some(CameraSpec { target: [0.0, l * 0.6 + 0.5, 0.0], yaw_deg: 0.0, pitch_deg: 5.0, distance: (l * 3.5).clamp(5.0, 50.0) }), wait_for: None },
            Step { text: "Make the pendulum longer: does it swing faster or slower? Does the mass of the bob matter?".into(), highlight: Some("bob".into()), set_params: BTreeMap::new(), camera: None, wait_for: None },
        ];
    } else if projectile {
        let speed = value(g, &["v_0", "v0", "u", "v"], Some(Dimension::Speed), 12.0);
        let angle = value(g, &["theta", "alpha", "angle"], Some(Dimension::Angle), 45f64.to_radians());
        let angle_deg = angle.v.to_degrees().clamp(1.0, 89.0);
        let range = speed.v * speed.v * (2.0 * angle_deg.to_radians()).sin() / gravity.v;
        let reach = (speed.v * speed.v / gravity.v).max(4.0); // farthest possible (45 degrees, no drag)
        let mut floor = body("floor", ShapeSpec::Box([reach * 1.6, 1.0, (reach * 0.4).max(6.0)]), 0.0, [reach * 0.6, -0.5, 0.0]);
        floor.fixed = true;
        floor.material = Some("ground".into());
        let mut ball = body("ball", ShapeSpec::Sphere(0.2), 0.5, [0.0, 0.2, 0.0]);
        ball.velocity = [speed.v, 0.0, 0.0];
        ball.material = Some("red".into());
        let mut wall = body("wall", ShapeSpec::Box([0.4, 1.2, (reach * 0.4).max(6.0)]), 0.0, [reach * 1.35, 0.6, 0.0]);
        wall.fixed = true;
        wall.material = Some("ground".into());
        entities = vec![Entity::Body(floor), Entity::Body(wall), Entity::Body(ball)];
        rules.push(Rule::Collision { restitution: 0.3, friction: 0.5 });
        let mut p = vec![
            Param::Slider { name: "angle".into(), unit: "deg".into(), range: (0.0, 90.0), default: angle_deg.round(), step: 1.0 },
            Param::Slider { name: "speed".into(), unit: "m/s".into(), range: (1.0, (speed.v * 2.0).max(25.0).round()), default: speed.v, step: 0.5 },
        ];
        let mut b = BTreeMap::from([("angle".to_string(), "ball.launch_angle".to_string()), ("speed".to_string(), "ball.launch_speed".to_string())]);
        if drag {
            p.push(Param::Toggle { name: "air_drag".into(), default: true });
            b.insert("air_drag".into(), "world.settings.drag".into());
        }
        labels.insert("angle".into(), label(&angle));
        labels.insert("speed".into(), label(&speed));
        labels.insert("ball".into(), Label { trust: Trust::Template, provenance: Vec::new() });
        params = p;
        bindings = b;
        interactions = vec![Interaction::DragToThrow("ball".into()), Interaction::Orbit];
        let camera = Some(CameraSpec { target: [reach * 0.45, reach * 0.2 + 1.0, 0.0], yaw_deg: 0.0, pitch_deg: 12.0, distance: (reach * 1.3).clamp(8.0, 55.0) });
        archetype_steps = vec![
            Step { text: format!("Launched at {angle_deg:.0}° and {:.1} m/s, the ball should land about {range:.1} m away{}.", speed.v, if drag { " (less with drag)" } else { "" }),
                highlight: Some("ball".into()), set_params: BTreeMap::new(), camera, wait_for: None },
            Step { text: "Change the angle and speed. Which angle goes farthest?".into(), highlight: Some("ball".into()), set_params: BTreeMap::new(), camera: None, wait_for: None },
        ];
    } else if spring {
        let k = value(g, &["k"], Some(Dimension::Stiffness), 20.0);
        let m = value(g, &["m"], Some(Dimension::Mass), 1.0);
        let mut anchor = body("anchor", ShapeSpec::Box([0.6, 0.2, 0.6]), 0.0, [0.0, 4.0, 0.0]);
        anchor.fixed = true;
        anchor.material = Some("steel".into());
        let mut mass = body("mass", ShapeSpec::Sphere(0.3), m.v, [0.0, 2.2, 0.0]);
        mass.material = Some("blue".into());
        entities = vec![Entity::Body(anchor), Entity::Body(mass)];
        rules.push(Rule::Spring { a: "anchor".into(), b: "mass".into(), k: k.v, rest: 1.0 });
        params = vec![Param::Slider { name: "mass".into(), unit: "kg".into(), range: (0.1, (m.v * 4.0).max(5.0)), default: m.v, step: 0.1 }];
        bindings = BTreeMap::from([("mass".to_string(), "mass.mass".to_string())]);
        labels.insert("Spring".into(), label(&k));
        labels.insert("mass".into(), label(&m));
        interactions = vec![Interaction::Drag("mass".into()), Interaction::Orbit];
        let period = 2.0 * std::f64::consts::PI * (m.v / k.v).sqrt();
        archetype_steps = vec![Step { text: format!("A {:.1} kg mass on a spring with k = {:.0} N/m bobs with period 2π√(m/k) ≈ {period:.2} s. Try a heavier mass.", m.v, k.v),
            highlight: Some("mass".into()), set_params: BTreeMap::new(), camera: Some(CameraSpec { target: [0.0, 2.5, 0.0], yaw_deg: 0.0, pitch_deg: 5.0, distance: 8.0 }), wait_for: None }];
    } else {
        let h = value(g, &["h", "height"], Some(Dimension::Length), 10.0);
        let mut floor = body("floor", ShapeSpec::Box([8.0, 1.0, 8.0]), 0.0, [0.0, -0.5, 0.0]);
        floor.fixed = true;
        floor.material = Some("ground".into());
        let mut ball = body("ball", ShapeSpec::Sphere(0.25), 1.0, [0.0, h.v.max(0.5), 0.0]);
        ball.material = Some("red".into());
        entities = vec![Entity::Body(floor), Entity::Body(ball)];
        rules.push(Rule::Collision { restitution: 0.5, friction: 0.5 });
        params = vec![gravity_slider()];
        bindings = BTreeMap::from([("gravity".to_string(), "world.gravity".to_string())]);
        labels.insert("ball".into(), label(&h));
        interactions = vec![Interaction::Drag("ball".into()), Interaction::Orbit];
        let t = (2.0 * h.v.max(0.5) / gravity.v).sqrt();
        archetype_steps = vec![Step { text: format!("Dropped from {:.1} m, the ball reaches the floor after √(2h/g) ≈ {t:.2} s.", h.v),
            highlight: Some("ball".into()), set_params: BTreeMap::new(), camera: Some(CameraSpec { target: [0.0, h.v / 2.0, 0.0], yaw_deg: 30.0, pitch_deg: 15.0, distance: (h.v * 1.6).clamp(8.0, 50.0) }), wait_for: None }];
    }
    steps.extend(archetype_steps);
    // The first step carries the camera so the scene opens framed.
    if let Some(cam) = steps.iter().find_map(|s| s.camera) && let Some(first) = steps.first_mut() { first.camera = Some(cam); }

    Session {
        version: 1, seed: 1, title, archetype: "mechanics".into(), level: Level::Intro, source,
        physics: Physics::default(), entities, rules, params, bindings, interactions, steps, quizzes: Vec::new(), labels,
    }
}

fn gravity_slider() -> Param { Param::Slider { name: "gravity".into(), unit: "m/s^2".into(), range: (0.0, 25.0), default: 9.81, step: 0.01 } }
