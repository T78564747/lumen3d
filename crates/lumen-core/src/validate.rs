//! The Spec Validator (PRD §6.2.1, §6.3.4, §8.6): every check, all errors at once, each with a path.
//! It also resolves the solver (PRD §6.8) and computes the physics grade (PRD §6.2.7), which a Spec
//! can never set.

use crate::spec::*;
use crate::units::{self, Dimension};
use lumen_sim::report::{self, Domain, Grade};
use std::collections::BTreeSet;

/// PRD §8.6 limits.
pub const MAX_ENTITIES: usize = 10_000;
pub const MAX_PARTICLES: u64 = 200_000;
pub const MAX_STEPS: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue { pub path: String, pub message: String }

#[derive(Clone, Debug, PartialEq)]
pub struct Validation {
    pub errors: Vec<Issue>,
    pub solver: SolverChoice,
    pub has_contacts: bool,
    pub grade: Grade,
}

impl Validation {
    pub fn is_ok(&self) -> bool { self.errors.is_empty() }
}

/// What a binding points at.
#[derive(Clone, Debug, PartialEq)]
pub enum Target { Body { id: String, prop: BodyProp }, World(WorldProp), /** A numeric field of a Wave setup. */ Wave { id: String, field: String }, /** A constant or initial value of an Equation. */ Equation { id: String, field: String }, /** A field of a Model setup. */ Model { id: String, field: String } }

#[derive(Clone, Debug, PartialEq)]
pub enum BodyProp { Mass, Restitution, Friction, Charge, Position(usize), Velocity(usize), LaunchAngle, LaunchSpeed, Switch(String), /** Length of the rod ending at this body. */ RodLength, /** Starting angle from straight below the rod's other end. */ RodAngle }

#[derive(Clone, Debug, PartialEq)]
pub enum WorldProp { Gravity, Electric(usize), Magnetic(usize), Switch(String) }

const BODY_SWITCHES: &[&str] = &["simulate", "gravity", "drag", "damping", "rotation", "gyroscopic", "external_forces", "collisions", "electromagnetism"];
const WORLD_SWITCHES: &[&str] = &["gravity", "drag", "damping", "collisions", "electromagnetism"];

fn axis(s: &str) -> Option<usize> { match s { "x" => Some(0), "y" => Some(1), "z" => Some(2), _ => None } }

/// Resolve `body_id.property` or `world.property`.
pub fn parse_target(path: &str, session: &Session) -> Result<Target, String> {
    let parts: Vec<&str> = path.split('.').collect();
    let world = |rest: &[&str]| -> Option<WorldProp> {
        Some(match rest {
            ["gravity"] => WorldProp::Gravity,
            ["electric_field", a] => WorldProp::Electric(axis(a)?),
            ["magnetic_field", a] => WorldProp::Magnetic(axis(a)?),
            ["settings", s] if WORLD_SWITCHES.contains(s) => WorldProp::Switch(s.to_string()),
            _ => return None,
        })
    };
    match parts.as_slice() {
        ["world", rest @ ..] => world(rest).map(Target::World).ok_or_else(|| format!("unknown world property {path:?}")),
        [id, rest @ ..] => {
            match session.entities.iter().find(|e| e.id() == *id) {
                Some(Entity::Body(_)) => {}
                Some(Entity::Wave { setup, .. }) => {
                    let field = rest.first().copied().unwrap_or("");
                    return if rest.len() == 1 && wave_fields(setup).iter().any(|(f, _)| *f == field) { Ok(Target::Wave { id: id.to_string(), field: field.to_string() }) }
                        else { Err(format!("unknown wave field {path:?}; this setup has {}", wave_fields(setup).iter().map(|f| f.0).collect::<Vec<_>>().join(", "))) };
                }
                Some(Entity::Equation { system, .. }) => {
                    let field = rest.first().copied().unwrap_or("");
                    let fields = crate::equation::fields(system);
                    return if rest.len() == 1 && fields.iter().any(|f| f == field) { Ok(Target::Equation { id: id.to_string(), field: field.to_string() }) }
                        else { Err(format!("unknown equation field {path:?}; this system has {}", fields.join(", "))) };
                }
                Some(Entity::Model { setup, .. }) => {
                    let field = rest.first().copied().unwrap_or("");
                    let fields = crate::model::fields(setup);
                    return if rest.len() == 1 && fields.iter().any(|(f, _)| f == field) { Ok(Target::Model { id: id.to_string(), field: field.to_string() }) }
                        else { Err(format!("unknown model field {path:?}; this model has {}", fields.iter().map(|f| f.0.as_str()).collect::<Vec<_>>().join(", "))) };
                }
                Some(_) => return Err(format!("{id:?} is not a body, wave, equation or model")),
                None => return Err(format!("no entity {id:?}")),
            }
            let prop = match rest {
                ["mass"] => BodyProp::Mass,
                ["restitution"] => BodyProp::Restitution,
                ["friction"] => BodyProp::Friction,
                ["charge"] => BodyProp::Charge,
                ["position", a] => BodyProp::Position(axis(a).ok_or("axis must be x, y or z")?),
                ["velocity", a] => BodyProp::Velocity(axis(a).ok_or("axis must be x, y or z")?),
                ["launch_angle"] => BodyProp::LaunchAngle,
                ["launch_speed"] => BodyProp::LaunchSpeed,
                ["rod_length" | "rod_angle"] if !session.rules.iter().any(|r| matches!(r, Rule::Rod { b, .. } if b == id)) =>
                    return Err(format!("{path:?}: no Rod rule ends at {id:?} (b: {id:?})")),
                ["rod_length"] => BodyProp::RodLength,
                ["rod_angle"] => BodyProp::RodAngle,
                ["settings", s] if BODY_SWITCHES.contains(s) => BodyProp::Switch(s.to_string()),
                _ => return Err(format!("unknown body property {path:?}")),
            };
            Ok(Target::Body { id: id.to_string(), prop })
        }
        [] => Err("empty binding target".into()),
    }
}

/// A wave setup's bindable fields and their dimensions.
pub fn wave_fields(setup: &WaveSetup) -> &'static [(&'static str, Dimension)] {
    use Dimension::*;
    match setup {
        WaveSetup::String { .. } => &[("length", Length), ("mode", Dimensionless), ("speed", Speed)],
        WaveSetup::TwoSource { .. } => &[("wavelength", Length), ("separation", Length), ("screen", Length)],
        WaveSetup::Refraction { .. } => &[("n1", Dimensionless), ("n2", Dimensionless), ("angle", Angle)],
    }
}

/// The dimension a numeric target expects; None for on/off switches.
pub fn target_dimension(t: &Target) -> Option<Dimension> {
    use Dimension::*;
    match t {
        // An equation's constants are in the document's own units; the slider's unit only converts the value.
        Target::Equation { .. } => Some(Dimensionless),
        Target::Model { .. } => Some(Dimensionless), // checked against the field's own dimension below
        Target::Wave { field, .. } => Some(match field.as_str() {
            "length" | "wavelength" | "separation" | "screen" => Length, "speed" => Speed, "angle" => Angle, _ => Dimensionless,
        }),
        Target::Body { prop, .. } => match prop {
            BodyProp::Mass => Some(Mass), BodyProp::Restitution | BodyProp::Friction => Some(Dimensionless),
            BodyProp::Charge => Some(Charge), BodyProp::Position(_) | BodyProp::RodLength => Some(Length), BodyProp::RodAngle => Some(Angle),
            BodyProp::Velocity(_) | BodyProp::LaunchSpeed => Some(Speed), BodyProp::LaunchAngle => Some(Angle),
            BodyProp::Switch(_) => None,
        },
        Target::World(w) => match w {
            WorldProp::Gravity => Some(Acceleration), WorldProp::Electric(_) => Some(ElectricField),
            WorldProp::Magnetic(_) => Some(MagneticField), WorldProp::Switch(_) => None,
        },
    }
}

pub fn validate(s: &Session) -> Validation {
    let mut errors = Vec::new();
    let mut err = |path: String, message: String| errors.push(Issue { path, message });
    let finite = |v: f64| v.is_finite();

    if s.version != 1 { err("version".into(), format!("unsupported schema version {}", s.version)); }
    if s.entities.len() > MAX_ENTITIES { err("entities".into(), format!("{} entities (limit {MAX_ENTITIES})", s.entities.len())); }
    if s.steps.len() > MAX_STEPS { err("steps".into(), format!("{} steps (limit {MAX_STEPS})", s.steps.len())); }
    let particles: u64 = s.entities.iter().map(|e| if let Entity::Particles { count, .. } = e { *count as u64 } else { 0 }).sum();
    if particles > MAX_PARTICLES { err("entities".into(), format!("{particles} particles (limit {MAX_PARTICLES})")); }

    // Entities
    let mut ids = BTreeSet::new();
    for (i, e) in s.entities.iter().enumerate() {
        let p = format!("entities[{i}]");
        if e.id().is_empty() { err(p.clone(), "empty id".into()); }
        if !ids.insert(e.id().to_string()) { err(p.clone(), format!("duplicate id {:?}", e.id())); }
        if let Entity::Body(b) = e {
            if !b.fixed && !(finite(b.mass) && b.mass > 0.0) { err(format!("{p}.mass"), format!("mass must be positive, got {}", b.mass)); }
            let positive = |v: f64| finite(v) && v > 0.0;
            match &b.shape {
                ShapeSpec::Sphere(r) if !positive(*r) => err(format!("{p}.shape"), format!("radius must be positive, got {r}")),
                ShapeSpec::Box(size) if !size.iter().all(|v| positive(*v)) => err(format!("{p}.shape"), format!("box sizes must be positive, got {size:?}")),
                ShapeSpec::Capsule { radius, length } if !(positive(*radius) && finite(*length) && *length >= 0.0) =>
                    err(format!("{p}.shape"), "capsule needs radius > 0 and length >= 0".into()),
                _ => {}
            }
            if !b.position.iter().chain(&b.velocity).all(|v| finite(*v)) { err(p.clone(), "position and velocity must be finite".into()); }
            if let Some(r) = b.restitution && !(0.0..=1.0).contains(&r) { err(format!("{p}.restitution"), format!("must be 0..=1, got {r}")); }
            if let Some(f) = b.friction && !(finite(f) && f >= 0.0) { err(format!("{p}.friction"), format!("must be >= 0, got {f}")); }
            if !finite(b.charge) { err(format!("{p}.charge"), "must be finite".into()); }
        }
        if let Entity::Particles { emitter, .. } = e {
            let ok = match emitter { Emitter::Point(c) => c.iter().all(|v| finite(*v)), Emitter::Box { min, max } => min.iter().zip(max).all(|(a, b)| finite(*a) && finite(*b) && a <= b) };
            if !ok { err(format!("{p}.emitter"), "emitter needs finite coordinates (and min <= max for a box)".into()); }
        }
    }
    // Graph nodes: unique, distinct from entity ids, edges between existing nodes.
    let mut graph_nodes = BTreeSet::new();
    for (i, e) in s.entities.iter().enumerate() {
        let Entity::Graph { nodes, edges, .. } = e else { continue };
        for n in nodes {
            if ids.contains(&n.id) || !graph_nodes.insert(n.id.clone()) { err(format!("entities[{i}].nodes"), format!("duplicate id {:?}", n.id)); }
        }
        for ed in edges {
            for end in [&ed.from, &ed.to] {
                if !nodes.iter().any(|n| &n.id == end) { err(format!("entities[{i}].edges"), format!("edge refers to missing node {end:?}")); }
            }
        }
    }
    for (i, e) in s.entities.iter().enumerate() {
        match e {
            Entity::Surface { source: SurfaceSource::Expr(latex), .. } => match crate::expr::parse(latex) {
                Err(pe) => err(format!("entities[{i}].source"), format!("cannot parse {latex:?}: {}", pe.message)),
                Ok(eq) => {
                    let f = eq.rhs.as_ref().unwrap_or(&eq.lhs);
                    let mut vars = BTreeSet::new();
                    f.variables(&mut vars);
                    if let Some(v) = vars.iter().find(|v| *v != "x" && *v != "y") { err(format!("entities[{i}].source"), format!("a surface may use only x and y, found {v:?}")); }
                }
            },
            Entity::Surface { source: SurfaceSource::Dataset(path), .. } if path.trim().is_empty() => err(format!("entities[{i}].source"), "empty dataset path".into()),
            _ => {}
        }
    }
    for (i, e) in s.entities.iter().enumerate() {
        if let Entity::Equation { system, .. } = e && let Err(m) = crate::equation::check(system) { err(format!("entities[{i}].system"), m); }
        if let Entity::Model { setup, .. } = e && let Err(m) = crate::model::check(setup) { err(format!("entities[{i}].setup"), m); }
    }
    for (i, e) in s.entities.iter().enumerate() {
        let Entity::Wave { setup, .. } = e else { continue };
        let p = format!("entities[{i}].setup");
        let pos = |v: f64| v.is_finite() && v > 0.0;
        match setup {
            WaveSetup::String { length, mode, speed } => if !(pos(*length) && pos(*speed) && *mode >= 1.0 && mode.fract() == 0.0 && *mode <= 50.0) {
                err(p, "string needs length > 0, speed > 0 and a whole mode number 1..=50".into());
            },
            WaveSetup::TwoSource { wavelength, separation, screen } => if !(pos(*wavelength) && pos(*separation) && pos(*screen)) {
                err(p, "two sources need wavelength, separation and screen distance > 0".into());
            },
            WaveSetup::Refraction { n1, n2, angle_deg } => if !(*n1 >= 1.0 && *n2 >= 1.0 && n1.is_finite() && n2.is_finite() && (0.0..90.0).contains(angle_deg)) {
                err(p, "refraction needs indices >= 1 and an angle in 0..90 degrees".into());
            },
        }
    }
    let is_body = |id: &str| s.entities.iter().any(|e| matches!(e, Entity::Body(b) if b.id == id));

    // Rules
    let mut contacts = false;
    for (i, r) in s.rules.iter().enumerate() {
        let p = format!("rules[{i}]");
        match r {
            Rule::Gravity(g) if !finite(*g) => err(p, "gravity must be finite".into()),
            Rule::Drag { coeff } if !(finite(*coeff) && *coeff >= 0.0) => err(p, format!("drag coefficient must be >= 0, got {coeff}")),
            Rule::Spring { a, b, k, rest } => {
                for id in [a, b] { if !is_body(id) { err(p.clone(), format!("spring end {id:?} is not a body")); } }
                if a == b { err(p.clone(), "a spring needs two different bodies".into()); }
                if !(finite(*k) && *k > 0.0 && finite(*rest) && *rest >= 0.0) { err(p, "spring needs k > 0 and rest >= 0".into()); }
            }
            Rule::Rod { a, b, length } => {
                for id in [a, b] { if !is_body(id) { err(p.clone(), format!("rod end {id:?} is not a body")); } }
                if a == b { err(p.clone(), "a rod needs two different bodies".into()); }
                if !(finite(*length) && *length > 0.0) { err(p, format!("rod length must be > 0, got {length}")); }
            }
            Rule::Coulomb { k } if !finite(*k) => err(p, "Coulomb constant must be finite".into()),
            Rule::Collision { restitution, friction } => {
                contacts = true;
                if !(0.0..=1.0).contains(restitution) || !(finite(*friction) && *friction >= 0.0) {
                    err(p, "collision needs restitution in 0..=1 and friction >= 0".into());
                }
            }
            Rule::Wave { speed, damping } if !(finite(*speed) && *speed > 0.0 && finite(*damping) && *damping >= 0.0) =>
                err(p, "wave needs speed > 0 and damping >= 0".into()),
            Rule::Diffusion { coeff } if !(finite(*coeff) && *coeff > 0.0) => err(p, "diffusion coefficient must be positive".into()),
            Rule::Ode { state, rhs } if state.len() != rhs.len() || state.is_empty() =>
                err(p, "an ODE needs one right-hand side per state variable".into()),
            _ => {}
        }
    }

    // Solver (PRD §6.8): fixed at load; contacts need rapier.
    let solver = match &s.physics.solver {
        Some(SolverChoice::Native) if contacts => {
            err("physics.solver".into(), "the scene has a Collision rule, which needs the rapier solver".into());
            SolverChoice::Native
        }
        Some(choice) => choice.clone(),
        None => if contacts { SolverChoice::Rapier } else { SolverChoice::Native },
    };

    // Params
    let mut names = BTreeSet::new();
    for (i, prm) in s.params.iter().enumerate() {
        let p = format!("params[{i}]");
        if !names.insert(prm.name().to_string()) { err(p.clone(), format!("duplicate param {:?}", prm.name())); }
        match prm {
            Param::Slider { unit, range: (lo, hi), default, step, .. } => {
                if !(finite(*lo) && finite(*hi) && lo < hi) { err(p.clone(), format!("range must satisfy lo < hi, got ({lo}, {hi})")); }
                if !(lo..=hi).contains(&default) { err(p.clone(), format!("default {default} is outside ({lo}, {hi})")); }
                if !(finite(*step) && *step >= 0.0) { err(p.clone(), "step must be >= 0".into()); }
                if units::parse(unit).is_none() { err(format!("{p}.unit"), format!("unknown unit {unit:?}")); }
            }
            Param::Choice { options, default, .. } if *default >= options.len() => err(p, "default choice out of range".into()),
            _ => {}
        }
    }
    let param = |n: &str| s.params.iter().find(|p| p.name() == n);

    // Bindings: param -> target, with matching kinds and dimensions.
    for (name, path) in &s.bindings {
        let p = format!("bindings.{name}");
        let Some(prm) = param(name) else { err(p, format!("no param named {name:?}")); continue };
        let target = match parse_target(path, s) { Ok(t) => t, Err(e) => { err(p, e); continue } };
        match (prm, target_dimension(&target)) {
            (Param::Slider { .. }, Some(_)) if matches!(target, Target::Equation { .. }) => {}
            (Param::Slider { unit, .. }, Some(_)) if let Target::Model { id, field } = &target => {
                let want = s.entities.iter().find_map(|e| match e { Entity::Model { id: i, setup } if i == id => crate::model::fields(setup).into_iter().find(|f| &f.0 == field).map(|f| f.1), _ => None });
                if let (Some(want), Some((have, _))) = (want, units::parse(unit)) && have != want { err(p, format!("slider unit {unit:?} is {have:?}, but {path} needs {want:?}")); }
            }
            (Param::Slider { unit, .. }, Some(want)) => {
                if let Some((have, _)) = units::parse(unit) && have != want {
                    err(p, format!("slider unit {unit:?} is {have:?}, but {path} needs {want:?}"));
                }
            }
            (Param::Toggle { .. }, None) => {}
            (Param::Toggle { .. }, Some(_)) => err(p, format!("a toggle can only drive an on/off setting, not {path}")),
            (Param::Slider { .. }, None) => err(p, format!("{path} is an on/off setting; bind a toggle")),
            (Param::Choice { .. }, _) => err(p, "choice params cannot be bound yet".into()),
        }
    }

    // Interactions, steps, labels
    for (i, it) in s.interactions.iter().enumerate() {
        if let Interaction::DragToThrow(id) | Interaction::Drag(id) = it && !is_body(id) {
            err(format!("interactions[{i}]"), format!("{id:?} is not a body"));
        }
    }
    for (i, st) in s.steps.iter().enumerate() {
        let p = format!("steps[{i}]");
        if let Some(h) = &st.highlight && !ids.contains(h) { err(format!("{p}.highlight"), format!("no entity {h:?}")); }
        match &st.wait_for {
            Some(Event::Click(id)) if !ids.contains(id) && !graph_nodes.contains(id) => err(format!("{p}.wait_for"), format!("nothing named {id:?} to click")),
            Some(Event::ParamChanged(name)) if param(name).is_none() => err(format!("{p}.wait_for"), format!("no param named {name:?}")),
            Some(Event::Seconds(t)) if !(t.is_finite() && *t > 0.0) => err(format!("{p}.wait_for"), format!("seconds must be > 0, got {t}")),
            _ => {}
        }
        for (name, v) in &st.set_params {
            match param(name) {
                Some(Param::Slider { range: (lo, hi), .. }) if !(lo..=hi).contains(&v) => err(format!("{p}.set_params.{name}"), format!("{v} is outside ({lo}, {hi})")),
                Some(Param::Slider { .. }) => {}
                Some(_) => err(format!("{p}.set_params.{name}"), "only sliders can be set by a step".into()),
                None => err(format!("{p}.set_params.{name}"), format!("no param named {name:?}")),
            }
        }
    }
    for (i, q) in s.quizzes.iter().enumerate() {
        let p = format!("quizzes[{i}]");
        let blank = |t: &str| t.trim().is_empty();
        match q {
            Quiz::MultipleChoice { question, options, answer } => if blank(question) || options.len() < 2 || options.iter().any(|o| blank(o)) || *answer >= options.len() {
                err(p, "a multiple-choice quiz needs a question, at least two options and an answer among them".into());
            },
            Quiz::Numeric { question, answer, tolerance } => if blank(question) || !answer.is_finite() || !(tolerance.is_finite() && *tolerance >= 0.0) {
                err(p, "a numeric quiz needs a question, a finite answer and a tolerance >= 0".into());
            },
            Quiz::PredictOutcome { setup, observable } => if blank(setup) || blank(observable) { err(p, "a predict-then-reveal quiz needs a setup and what to watch".into()); },
        }
    }
    let rule_kinds: BTreeSet<&str> = s.rules.iter().map(Rule::kind).collect();
    for key in s.labels.keys() {
        if !ids.contains(key) && !graph_nodes.contains(key) && param(key).is_none() && !rule_kinds.contains(key.as_str()) {
            err(format!("labels.{key}"), "labels must name an entity, a graph node, a param or a rule kind in this Spec".into());
        }
    }

    // Grade: Verified only if every physics domain the scene uses is Verified (PRD §6.2.7).
    let mut domains = Vec::new();
    if s.entities.iter().any(|e| matches!(e, Entity::Body(_))) { domains.push(if contacts { Domain::RigidContacts } else { Domain::RigidContactFree }); }
    if rule_kinds.contains("Wave") { domains.push(Domain::Waves); }
    // Particles bounce off the floor: a contact model with no named validation reference.
    if s.entities.iter().any(|e| matches!(e, Entity::Particles { .. })) { domains.push(Domain::RigidContacts); }
    for e in &s.entities {
        if let Entity::Equation { system: crate::spec::EquationSystem::Diffusion { .. }, .. } = e { domains.push(Domain::Thermodynamics); }
        if let Entity::Model { setup, .. } = e { domains.push(crate::model::domain(setup)); }
        if let Entity::Body(b) = e && b.charge != 0.0 { domains.push(Domain::Electromagnetism); }
        if let Entity::Wave { setup, .. } = e { domains.push(if matches!(setup, WaveSetup::Refraction { .. }) { Domain::Optics } else { Domain::Waves }); }
    }
    if rule_kinds.contains("Diffusion") { domains.push(Domain::Thermodynamics); }
    let backend = matches!(solver, SolverChoice::Backend(_));
    // A general equation from a document has no reference solution, so it is never graded verified.
    let ode = s.entities.iter().any(|e| matches!(e, Entity::Equation { system: EquationSystem::Ode { .. }, .. }));
    let grade = if !backend && !ode && domains.iter().all(|d| report::info(*d).grade() == Grade::VerifiedEngineering) && !domains.is_empty() {
        Grade::VerifiedEngineering
    } else {
        Grade::SimplifiedPreview
    };

    Validation { errors, solver, has_contacts: contacts, grade }
}
