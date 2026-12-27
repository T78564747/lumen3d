//! Equation-to-simulation Spec Builder (PRD-3 §7): differential equations found in a document run directly.
//! Time derivatives (`\frac{dx}{dt}`, `\frac{d^2x}{dt^2}`, `\dot x`, `\ddot x`, `x'`, `x''`) become an ODE system;
//! `u_t = D u_xx` becomes diffusion and `u_tt = c^2 u_xx` a wave on a string. Constants take the document's
//! stated values (Sourced) or 1 (Assumed); everything runs through the restricted evaluator (lumen-core).

use lumen_core::equation;
use lumen_core::expr::{parse, Expr};
use lumen_core::graph::{ConceptGraph, NodeKind};
use lumen_core::spec::*;
use std::collections::{BTreeMap, BTreeSet};

/// A time derivative found in an equation: the variable (LaTeX), its order and the right-hand side.
#[derive(Clone, Debug, PartialEq)]
pub struct Found { pub var: String, pub order: u8, pub rhs: String, pub pde: Option<Pde> }

#[derive(Clone, Debug, PartialEq)]
pub enum Pde { Diffusion, Wave }

fn norm(s: &str) -> String {
    let mut s = s.to_string();
    for (a, b) in [(r"\mathrm{d}", "d"), (r"\text{d}", "d"), (r"\operatorname{d}", "d"), (r"\left", ""), (r"\right", ""), (r"\,", ""), (r"\;", ""), (r"\!", ""), (r"\ ", ""), (r"\displaystyle", "")] {
        s = s.replace(a, b);
    }
    // Keep a space between a command and a following letter (`\dot x`), drop the rest.
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if c.is_whitespace() {
            let prev_cmd = out.rsplit('\\').next().is_some_and(|tail| out.contains('\\') && !tail.is_empty() && tail.chars().all(|c| c.is_ascii_alphabetic()));
            if prev_cmd && chars.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic()) && !out.ends_with(' ') { out.push(' '); }
            continue;
        }
        out.push(*c);
    }
    out.replace(r"\partial ", r"\partial").trim_end_matches(['.', ',', ';']).to_string()
}

/// `{...}` at the start: (inside, rest).
fn group(s: &str) -> Option<(&str, &str)> {
    let s = s.strip_prefix('{')?;
    let mut depth = 1;
    for (i, c) in s.char_indices() {
        match c { '{' => depth += 1, '}' => { depth -= 1; if depth == 0 { return Some((&s[..i], &s[i + 1..])); } } _ => {} }
    }
    None
}

/// A variable at the start (a letter or `\greek`, a braced group, optional subscript): (latex, rest).
fn var_token(s: &str) -> Option<(String, &str)> {
    let s = s.trim_start_matches(' ');
    let (base, mut rest) = if let Some((g, r)) = group(s) { (g.to_string(), r) }
        else if let Some(cmd) = s.strip_prefix('\\') {
            let n = cmd.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(cmd.len());
            if n == 0 { return None; }
            (format!("\\{}", &cmd[..n]), &cmd[n..])
        } else {
            let c = s.chars().next().filter(|c| c.is_ascii_alphabetic())?;
            (c.to_string(), &s[1..])
        };
    let mut latex = base;
    if let Some(r) = rest.strip_prefix('_') {
        if let Some((g, r2)) = group(r) { latex = format!("{latex}_{{{g}}}"); rest = r2; }
        else if let Some(c) = r.chars().next().filter(|c| c.is_ascii_alphanumeric()) { latex = format!("{latex}_{c}"); rest = &r[1..]; }
    }
    matches!(parse(&latex).map(|e| e.lhs), Ok(Expr::Var(_))).then_some((latex, rest))
}

fn ident(latex: &str) -> Option<String> { match parse(latex).ok()?.lhs { Expr::Var(v) => Some(v), _ => None } }

/// The LaTeX name of a variable's rate (`x` -> `x_{dot}`, `x_1` -> `x_{1dot}`).
fn rate(var: &str) -> String {
    match var.split_once('_') {
        Some((b, s)) => format!("{b}_{{{}dot}}", s.trim_start_matches('{').trim_end_matches('}')),
        None => format!("{var}_{{dot}}"),
    }
}

/// `d^2/dt^2`-style left-hand sides: (variable, order, pde).
fn derivative(lhs: &str) -> Option<(String, u8, bool)> {
    let lhs = lhs.trim();
    if let Some(r) = lhs.strip_prefix(r"\frac") {
        let (num, r) = group(r)?;
        let (den, after) = group(r)?;
        let (partial, num, den) = match (num.strip_prefix(r"\partial"), den.strip_prefix(r"\partial")) {
            (Some(n), Some(d)) => (true, n, d),
            (None, None) => (false, num.strip_prefix('d')?, den.strip_prefix('d')?),
            _ => return None,
        };
        let (order, var) = if let Some(v) = num.strip_prefix("^2").or_else(|| num.strip_prefix("^{2}")) {
            if !(den == "t^2" || den == "t^{2}") { return None; }
            (2, v)
        } else {
            if den != "t" { return None; }
            (1, num)
        };
        let var = if var.trim().is_empty() { after } else if after.trim().is_empty() { var } else { return None };
        let (v, rest) = var_token(var)?;
        return rest.trim().is_empty().then_some((v, order, partial));
    }
    for (cmd, order) in [(r"\ddot", 2), (r"\dot", 1)] {
        let Some(r) = lhs.strip_prefix(cmd) else { continue };
        if r.starts_with(|c: char| c.is_ascii_alphabetic()) { continue; } // another command; `\dot x` keeps its space
        let (v, rest) = var_token(r)?;
        return rest.trim().is_empty().then_some((v, order, false));
    }
    let (v, rest) = var_token(lhs)?;
    match rest.trim() { "''" => Some((v, 2, false)), "'" => Some((v, 1, false)), _ => None }
}

/// Rewrite first time derivatives of `var` in an ODE's right-hand side as its rate variable.
fn rename_rates(rhs: &str, var: &str) -> String {
    let r = rate(var);
    let mut s = rhs.to_string();
    for pat in [format!(r"\frac{{d{var}}}{{dt}}"), format!(r"\dot{{{var}}}"), format!(r"\dot {var}"), format!(r"\dot{var}")] {
        if pat.ends_with(|c: char| c.is_ascii_alphabetic()) && var.len() > 1 { continue; }
        s = s.replace(&pat, &r);
    }
    if !var.starts_with('\\') { s = s.replace(&format!("{var}'"), &r); }
    s
}

/// The spatial second derivative of `var` in a PDE's right-hand side, replaced by 1: what is left is the coefficient.
fn coefficient(rhs: &str, var: &str) -> Option<String> {
    for pat in [format!(r"\frac{{\partial^2{var}}}{{\partialx^2}}"), format!(r"\frac{{\partial^{{2}}{var}}}{{\partialx^{{2}}}}"),
                format!(r"\frac{{\partial^2}}{{\partialx^2}}{var}"), format!(r"\nabla^2{var}"), format!(r"\nabla^{{2}}{var}")] {
        if rhs.contains(&pat) {
            let c = rhs.replacen(&pat, "1", 1);
            return (!c.contains(var) || var.len() > 1 && !c.contains(&format!("{var}_"))).then_some(c);
        }
    }
    None
}

/// The time derivative in one equation's LaTeX, if it has one.
pub fn find(latex: &str) -> Option<Found> {
    let n = norm(latex);
    let (lhs, rhs) = n.split_once('=')?;
    let rhs = rhs.split('=').next().unwrap_or(rhs).trim();
    // `m \ddot x = F`: a coefficient before the derivative divides the right-hand side.
    let (var, order, partial, rhs) = match derivative(lhs) {
        Some((v, o, p)) => (v, o, p, rhs.to_string()),
        None => {
            let at = [r"\frac{d", r"\ddot", r"\dot"].iter().filter_map(|m| lhs.find(m)).min()?;
            let (coef, d) = lhs.split_at(at);
            let (v, o, p) = derivative(d)?;
            if coef.trim().is_empty() || p || !matches!(parse(coef), Ok(e) if e.rhs.is_none()) { return None; }
            (v, o, p, format!(r"\frac{{{rhs}}}{{{}}}", coef.trim()))
        }
    };
    let rhs = rhs.as_str();
    if partial {
        let c = coefficient(rhs, &var)?;
        return Some(Found { var, order, rhs: c, pde: Some(if order == 1 { Pde::Diffusion } else { Pde::Wave }) });
    }
    Some(Found { rhs: rename_rates(rhs, &var), var, order, pde: None })
}

/// Whether the document has a differential equation this builder can run.
pub fn runnable(g: &ConceptGraph) -> bool { system(g).is_some() }

struct Built { entity: Entity, params: Vec<Param>, bindings: BTreeMap<String, String>, labels: BTreeMap<String, Label>, steps: Vec<Step>, latex: Vec<String> }

fn constant_value(g: &ConceptGraph, name: &str) -> Option<(f64, Option<Provenance>)> {
    g.of_kind(NodeKind::Variable).find(|n| n.label == name).and_then(|n| n.variable.as_ref()?.value.map(|v| (v, n.provenance.first().cloned())))
}

fn system(g: &ConceptGraph) -> Option<Built> {
    let found: Vec<(Found, Option<Provenance>, String)> = g.of_kind(NodeKind::Equation)
        .filter_map(|n| { let l = &n.equation.as_ref()?.latex; find(l).map(|f| (f, n.provenance.first().cloned(), l.clone())) }).collect();
    // ODEs first: as many as close into one valid system.
    let mut state: Vec<String> = Vec::new();
    let mut rhs: Vec<String> = Vec::new();
    let mut used = Vec::new();
    for (f, from, latex) in found.iter().filter(|(f, ..)| f.pde.is_none()) {
        let Some(x) = ident(&f.var) else { continue };
        if state.contains(&x) { continue; }
        let (mut s2, mut r2) = (state.clone(), rhs.clone());
        if f.order == 2 { s2.push(x.clone()); r2.push(rate(&f.var)); s2.push(ident(&rate(&f.var))?); r2.push(f.rhs.clone()); }
        else { s2.push(x.clone()); r2.push(f.rhs.clone()); }
        let constants = free_constants(&s2, &r2);
        let trial = EquationSystem::Ode { state: s2.clone(), rhs: r2.clone(), constants: constants.iter().map(|c| (c.clone(), 1.0)).collect(), initial: vec![0.0; s2.len()] };
        if equation::check(&trial).is_ok() { state = s2; rhs = r2; used.push((latex.clone(), from.clone(), f.var.clone(), f.order)); }
    }
    if !state.is_empty() { return Some(ode_spec(g, state, rhs, used)); }
    let (f, from, latex) = found.into_iter().find(|(f, ..)| f.pde.is_some())?;
    Some(pde_spec(g, f, from, latex))
}

/// The names an ODE system uses that are neither states nor time.
fn free_constants(state: &[String], rhs: &[String]) -> Vec<String> {
    let mut out = BTreeSet::new();
    for r in rhs { if let Ok(e) = parse(r) { e.lhs.variables(&mut out); } }
    out.into_iter().filter(|v| v != "t" && !state.contains(v)).collect()
}

/// Facing the plot (x from -5 to 5, values around y = 2.5) with the bead's rail in front.
const PLOT_CAMERA: CameraSpec = CameraSpec { target: [0.0, 2.2, 0.5], yaw_deg: 0.0, pitch_deg: 8.0, distance: 13.0 };

fn slider(name: &str, v: f64) -> Param {
    let (lo, hi) = if v > 0.0 { (0.0, (v * 5.0).max(1.0)) } else if v < 0.0 { ((v * 5.0).min(-1.0), 0.0) } else { (-5.0, 5.0) };
    Param::Slider { name: name.into(), unit: "".into(), range: (lo, hi), default: v, step: ((hi - lo) / 200.0).max(1e-6) }
}

fn ode_spec(g: &ConceptGraph, state: Vec<String>, rhs: Vec<String>, used: Vec<(String, Option<Provenance>, String, u8)>) -> Built {
    let names = free_constants(&state, &rhs);
    let mut labels = BTreeMap::new();
    let (mut params, mut bindings, mut constants) = (Vec::new(), BTreeMap::new(), BTreeMap::new());
    for c in &names {
        let (v, from) = constant_value(g, c).unwrap_or((1.0, None));
        constants.insert(c.clone(), v);
        params.push(slider(c, v));
        bindings.insert(c.clone(), format!("motion.{c}"));
        labels.insert(c.clone(), match from { Some(p) => Label { trust: Trust::Sourced, provenance: vec![p] }, None => Label { trust: Trust::Assumed, provenance: Vec::new() } });
    }
    let initial: Vec<f64> = state.iter().enumerate().map(|(i, s)| constant_value(g, &format!("{s}_0")).map(|v| v.0).unwrap_or(if i == 0 { 1.0 } else { 0.0 })).collect();
    for (s, x0) in state.iter().zip(&initial) {
        let p = format!("{s}_0");
        params.push(slider(&p, *x0));
        bindings.insert(p.clone(), format!("motion.{p}"));
        labels.insert(p, Label { trust: if constant_value(g, &format!("{s}_0")).is_some() { Trust::Sourced } else { Trust::Assumed }, provenance: Vec::new() });
    }
    let from: Vec<Provenance> = used.iter().filter_map(|u| u.1.clone()).collect();
    labels.insert("motion".into(), Label { trust: if from.is_empty() { Trust::Template } else { Trust::Sourced }, provenance: from });
    let shown: Vec<String> = used.iter().map(|u| format!("${}$", u.0)).collect();
    let steps = vec![
        Step { text: format!("This runs the document's equation{}: {}. The plot shows each quantity over time.", if used.len() > 1 { "s" } else { "" }, shown.join(", ")), highlight: None, set_params: BTreeMap::new(), camera: Some(PLOT_CAMERA), wait_for: None },
        Step { text: format!("Change a constant or a starting value ({}) and watch the solution change.", params.iter().map(|p| p.name().to_string()).take(4).collect::<Vec<_>>().join(", ")), highlight: None, set_params: BTreeMap::new(), camera: None, wait_for: None },
    ];
    Built { entity: Entity::Equation { id: "motion".into(), system: EquationSystem::Ode { state, rhs, constants, initial } }, params, bindings, labels, steps, latex: used.into_iter().map(|u| u.0).collect() }
}

fn pde_spec(g: &ConceptGraph, f: Found, from: Option<Provenance>, latex: String) -> Built {
    let mut labels = BTreeMap::new();
    let coeff_value = match parse(&f.rhs).ok().map(|e| e.lhs) {
        Some(e) => { let mut vars = BTreeSet::new(); e.variables(&mut vars); let values: BTreeMap<String, f64> = vars.iter().map(|v| (v.clone(), constant_value(g, v).map(|x| x.0).unwrap_or(1.0))).collect(); e.eval(&values).ok() }
        None => None,
    }.filter(|c| c.is_finite() && *c > 0.0).unwrap_or(1.0);
    let src = Label { trust: if from.is_some() { Trust::Sourced } else { Trust::Template }, provenance: from.into_iter().collect() };
    let (entity, params, bindings, text) = match f.pde.expect("a PDE") {
        Pde::Diffusion => {
            let (coeff, length) = (coeff_value, 1.0);
            labels.insert("heat".into(), src);
            (Entity::Equation { id: "heat".into(), system: EquationSystem::Diffusion { coeff, length } },
             vec![slider("coeff", coeff)], BTreeMap::from([("coeff".to_string(), "heat.coeff".to_string())]),
             format!("${latex}$: a pulse of heat (or concentration) in the middle spreads out; the ends are held at zero."))
        }
        Pde::Wave => {
            let speed = coeff_value.sqrt();
            labels.insert("string".into(), src);
            (Entity::Wave { id: "string".into(), setup: WaveSetup::String { length: 2.0, mode: 2.0, speed } },
             vec![Param::Slider { name: "speed".into(), unit: "m/s".into(), range: (0.1, (speed * 5.0).max(5.0)), default: speed, step: 0.1 }],
             BTreeMap::from([("speed".to_string(), "string.speed".to_string())]),
             format!("${latex}$ is the wave equation: here a standing wave on a 2 m string with wave speed {speed:.2} m/s."))
        }
    };
    let steps = vec![Step { text, highlight: None, set_params: BTreeMap::new(), camera: Some(PLOT_CAMERA), wait_for: None }];
    Built { entity, params, bindings, labels, steps, latex: vec![latex] }
}

pub fn equation_spec(g: &ConceptGraph) -> Option<Session> {
    let b = system(g)?;
    let title = format!("{}: the equations, running", g.of_kind(NodeKind::Concept).next().map(|c| c.label.clone()).unwrap_or_else(|| g.source_id.clone()));
    let source = g.of_kind(NodeKind::Concept).next().and_then(|c| c.provenance.first().cloned()).into_iter().collect();
    let _ = b.latex;
    Some(Session {
        version: 1, seed: 1, title, archetype: "equation".into(), level: Level::Intermediate, source, physics: Physics::default(),
        entities: vec![b.entity], rules: Vec::new(), params: b.params, bindings: b.bindings, interactions: vec![Interaction::Orbit],
        steps: b.steps, quizzes: Vec::new(), labels: b.labels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_derivatives_in_the_usual_notations() {
        let f = find(r"\frac{d^2 x}{dt^2} = -\frac{k}{m} x").unwrap();
        assert_eq!((f.var.as_str(), f.order), ("x", 2));
        assert_eq!(find(r"\ddot{\theta} = -\frac{g}{L} \sin\theta").unwrap().order, 2);
        assert_eq!(find(r"\dot x = -k x").unwrap().var, "x");
        assert_eq!(find(r"\frac{\mathrm{d}N}{\mathrm{d}t} = -\lambda N").unwrap().order, 1);
        assert_eq!(find("x'' = -x").unwrap().order, 2);
        assert_eq!(find(r"\frac{d}{dt} v = g - k v").unwrap().var, "v");
        let newton = find(r"m\ddot{x} = -kx").unwrap();
        assert_eq!((newton.order, newton.rhs.as_str()), (2, r"\frac{-kx}{m}"));
        let d = find(r"\ddot{x} = -\omega^2 x - 2\gamma\dot{x}").unwrap();
        assert!(d.rhs.contains("x_{dot}"), "first derivatives on the right become the rate: {}", d.rhs);
        assert_eq!(find("F = m a"), None);
        assert_eq!(find(r"\frac{dy}{dx} = y"), None, "only time derivatives run");
    }

    #[test]
    fn diffusion_and_wave_equations() {
        let d = find(r"\frac{\partial u}{\partial t} = D \frac{\partial^2 u}{\partial x^2}").unwrap();
        assert_eq!((d.pde, d.rhs.as_str()), (Some(Pde::Diffusion), "D1"));
        let w = find(r"\frac{\partial^2 u}{\partial t^2} = c^2 \frac{\partial^2 u}{\partial x^2}").unwrap();
        assert_eq!(w.pde, Some(Pde::Wave));
    }

    fn graph(md: &str) -> ConceptGraph { lumen_ingest::ingest_markdown("doc.md", md).unwrap().graph }

    #[test]
    fn a_document_with_an_oscillator_equation_runs_it() {
        let g = graph("# Spring\n\nA mass on a spring obeys\n\n$$\\frac{d^2 x}{dt^2} = -\\frac{k}{m} x$$\n\nwith $k = 4$ N/m and $m = 1$ kg.\n");
        let spec = equation_spec(&g).expect("runnable");
        assert!(lumen_core::validate(&spec).is_ok(), "{:?}", lumen_core::validate(&spec).errors);
        let Entity::Equation { system: EquationSystem::Ode { state, constants, .. }, .. } = &spec.entities[0] else { panic!("an ODE") };
        assert_eq!(state, &["x", "x_dot"]);
        assert!(constants.contains_key("k") && constants.contains_key("m"));
        let mut scene = lumen_core::build(&spec, &lumen_core::defaults(&spec)).unwrap();
        for _ in 0..10 { scene.advance(0.1); }
        assert_eq!(scene.equations.len(), 1);
        assert!(scene.equations[0].time() > 0.99);
        assert_eq!(scene.grade, lumen_sim::report::Grade::SimplifiedPreview, "a document's ODE is never graded verified");
    }

    #[test]
    fn a_document_with_the_heat_equation_diffuses() {
        let g = graph("# Heat\n\n$$\\frac{\\partial u}{\\partial t} = D \\frac{\\partial^2 u}{\\partial x^2}$$\n");
        let spec = equation_spec(&g).expect("runnable");
        assert!(matches!(spec.entities[0], Entity::Equation { system: EquationSystem::Diffusion { .. }, .. }));
        let scene = lumen_core::build(&spec, &lumen_core::defaults(&spec)).unwrap();
        assert_eq!(scene.grade, lumen_sim::report::Grade::VerifiedEngineering, "diffusion runs on the verified solver");
    }
}
