//! Spec Builders for the M3 archetypes (PRD-3 §7): electromagnetism (a charged particle in a magnetic field),
//! thermodynamics (an ideal gas), circuits (a switched RC/RLC circuit), kinetics (A -> B -> C) and quantum (a wave
//! packet in a box). Stated values come from the document (Sourced), the rest are template defaults.

use crate::corpus;
use crate::mechanics::{label, value, Value};
use lumen_core::graph::{ConceptGraph, NodeKind};
use lumen_core::spec::*;
use lumen_core::units::Dimension;
use std::collections::BTreeMap;

fn step(text: String, camera: Option<CameraSpec>) -> Step { Step { text, highlight: None, set_params: BTreeMap::new(), camera, wait_for: None } }

fn slider(name: &str, unit: &str, range: (f64, f64), default: f64, step: f64) -> Param {
    Param::Slider { name: name.into(), unit: unit.into(), range, default: default.clamp(range.0, range.1), step }
}

fn bindings(pairs: &[(&str, &str)]) -> BTreeMap<String, String> { pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }

fn shell(g: &ConceptGraph, archetype: &str, entities: Vec<Entity>, params: Vec<Param>, bindings: BTreeMap<String, String>, steps: Vec<Step>, labels: BTreeMap<String, Label>) -> Session {
    let title = g.of_kind(NodeKind::Concept).next().map(|c| c.label.clone()).unwrap_or_else(|| g.source_id.clone());
    let source = g.of_kind(NodeKind::Concept).next().and_then(|c| c.provenance.first().cloned()).into_iter().collect();
    Session { version: 1, seed: 1, title, archetype: archetype.into(), level: Level::Intro, source, physics: Physics::default(), entities, rules: Vec::new(),
        params, bindings, interactions: vec![Interaction::Orbit], steps, quizzes: Vec::new(), labels }
}

fn labelled(pairs: &[(&str, &Value)], extra: &[&str]) -> BTreeMap<String, Label> {
    let mut l: BTreeMap<String, Label> = pairs.iter().map(|(k, v)| (k.to_string(), label(v))).collect();
    for e in extra { l.insert(e.to_string(), Label { trust: Trust::Template, provenance: Vec::new() }); }
    l
}

/// A charged particle circling in a uniform magnetic field: r = mv/(qB), T = 2πm/(qB).
pub fn electromagnetism(g: &ConceptGraph) -> Session {
    let (mut b, mut v, mut q, mut m) = (value(g, &["B"], Some(Dimension::MagneticField), 1.0), value(g, &["v", "v_0"], Some(Dimension::Speed), 2.0),
        value(g, &["q"], Some(Dimension::Charge), 1.0), value(g, &["m"], Some(Dimension::Mass), 1.0));
    let r_doc = m.v * v.v / (q.v * b.v).abs();
    let mut note = String::new();
    if !(r_doc.is_finite() && (0.3..=5.0).contains(&r_doc)) {
        // Microscopic orbits (an electron) do not fit on screen: same physics at a visible scale.
        if r_doc.is_finite() { note = format!(" (The document's values give r = {r_doc:.3e} m; shown at a visible scale.)"); }
        (b, v, q, m) = (Value { v: 1.0, from: None }, Value { v: 2.0, from: None }, Value { v: 1.0, from: None }, Value { v: 1.0, from: None });
    }
    let r = m.v * v.v / (q.v * b.v);
    let period = 2.0 * std::f64::consts::PI * m.v / (q.v * b.v);
    let ion = Body { id: "ion".into(), shape: ShapeSpec::Sphere(0.15), mass: m.v, material: None, position: [0.0, 1.5, -r], velocity: [v.v, 0.0, 0.0],
        fixed: false, restitution: None, friction: None, charge: q.v, settings: None };
    let mut spec = shell(g, "electromagnetism", vec![Entity::Body(ion)],
        vec![slider("B", "T", (0.2, 3.0), b.v, 0.05), slider("speed", "m/s", (0.5, 6.0), v.v, 0.1), slider("charge", "C", (0.2, 3.0), q.v, 0.05), slider("mass", "kg", (0.2, 3.0), m.v, 0.05)],
        bindings(&[("B", "world.magnetic_field.y"), ("speed", "ion.velocity.x"), ("charge", "ion.charge"), ("mass", "ion.mass")]),
        vec![step(format!("A charge q = {:.2} C moving at {:.2} m/s across a field B = {:.2} T circles with radius r = mv/(qB) = {r:.2} m, once every 2πm/(qB) = {period:.2} s.{note}", q.v, v.v, b.v),
                  Some(CameraSpec { target: [0.0, 1.5, 0.0], yaw_deg: 0.0, pitch_deg: 60.0, distance: (r * 5.0).clamp(6.0, 30.0) })),
             step("Double the field: the circle halves and the period halves. Double the speed: a bigger circle, the same period.".into(), None)],
        labelled(&[("B", &b), ("speed", &v), ("charge", &q), ("mass", &m)], &["ion"]));
    spec.physics.settings = Some(WorldSwitches { gravity: false, drag: false, damping: false, collisions: false, electromagnetism: true });
    spec.physics.fields = Some(Fields { electric: [0.0; 3], magnetic: [0.0, b.v, 0.0] });
    spec
}

/// An ideal gas in a box: pressure measured from wall impacts against NkT/V.
pub fn thermodynamics(g: &ConceptGraph) -> Session {
    let t = value(g, &["T"], Some(Dimension::Temperature), 300.0);
    let n = 300.0;
    let l = 10e-9;
    shell(g, "thermodynamics", vec![Entity::Model { id: "gas".into(), setup: ModelSetup::Gas { particles: n as u32, temperature: t.v, box_size: l } }],
        vec![slider("temperature", "K", (20.0, 2000.0), t.v, 10.0), slider("particles", "", (20.0, 800.0), n, 10.0), slider("box", "nm", (5.0, 40.0), l * 1e9, 1.0)],
        bindings(&[("temperature", "gas.temperature"), ("particles", "gas.particles"), ("box", "gas.box_size")]),
        vec![step(format!("{n:.0} argon atoms at {:.0} K in a {:.0} nm box. The pressure comes from the atoms hitting the walls; compare it with the ideal gas law PV = NkT.", t.v, l * 1e9),
                  Some(CameraSpec { target: [0.0, 2.0, 0.0], yaw_deg: 30.0, pitch_deg: 20.0, distance: 10.0 })),
             step("Heat the gas: the atoms move faster and the pressure rises in proportion to T. Shrink the box: the same atoms hit the walls more often.".into(), None)],
        labelled(&[("temperature", &t)], &["gas"]))
}

/// A series RC (or RLC) circuit switched onto a DC source.
pub fn circuits(g: &ConceptGraph) -> Session {
    let text = corpus(g);
    let r = value(g, &["R"], Some(Dimension::Resistance), 1e3);
    let c = value(g, &["C"], Some(Dimension::Capacitance), 1e-3);
    let v = value(g, &["V", "V_0", "E", "varepsilon"], Some(Dimension::Voltage), 5.0);
    let l = value(g, &["L"], Some(Dimension::Inductance), if ["inductor", "inductance", "rlc"].iter().any(|k| text.contains(k)) { 1.0 } else { 0.0 });
    let tau = r.v * c.v;
    let what = if l.v > 0.0 { format!("an RLC circuit (L = {:.3} H): the capacitor voltage can overshoot and ring before it settles", l.v) } else { format!("an RC circuit: the capacitor charges with time constant τ = RC = {tau:.3} s, reaching 63% of the source after τ") };
    shell(g, "circuits", vec![Entity::Model { id: "circuit".into(), setup: ModelSetup::Circuit { volts: v.v, ohms: r.v, farads: c.v, henries: l.v } }],
        vec![slider("V", "V", (0.5, 24.0), v.v, 0.5), slider("R", "kohm", (0.01, 100.0), r.v / 1e3, 0.01), slider("C", "uF", (1.0, 10000.0), c.v * 1e6, 1.0), slider("L", "mH", (0.0, 5000.0), l.v * 1e3, 10.0)],
        bindings(&[("V", "circuit.volts"), ("R", "circuit.ohms"), ("C", "circuit.farads"), ("L", "circuit.henries")]),
        vec![step(format!("A {:.1} V source switched onto {:.0} Ω and {:.0} µF: {what}. The plot shows the capacitor voltage and the current.", v.v, r.v, c.v * 1e6),
                  Some(CameraSpec { target: [0.0, 2.2, 0.5], yaw_deg: 0.0, pitch_deg: 8.0, distance: 13.0 })),
             step("Raise R or C: everything slows down. Add inductance: watch the voltage overshoot and oscillate.".into(), None)],
        labelled(&[("V", &v), ("R", &r), ("C", &c), ("L", &l)], &["circuit"]))
}

/// Consecutive first-order reactions A -> B -> C.
pub fn kinetics(g: &ConceptGraph) -> Session {
    let k1 = value(g, &["k_1", "k1", "k"], Some(Dimension::Frequency), 1.0);
    let k2 = value(g, &["k_2", "k2"], None, k1.v / 2.0);
    let a0 = value(g, &["A_0", "c_0"], Some(Dimension::Concentration), 1000.0);
    let r = |a: &str, b: &str, k| ReactionSpec { reactants: vec![(a.into(), 1)], products: vec![(b.into(), 1)], k };
    let t_max = (k1.v / k2.v).ln() / (k1.v - k2.v);
    shell(g, "kinetics", vec![Entity::Model { id: "reactor".into(), setup: ModelSetup::Reaction {
            species: vec!["A".into(), "B".into(), "C".into()], reactions: vec![r("A", "B", k1.v), r("B", "C", k2.v)], initial: vec![a0.v, 0.0, 0.0] } }],
        vec![slider("k1", "1/s", (0.05, 10.0), k1.v, 0.05), slider("k2", "1/s", (0.05, 10.0), k2.v, 0.05), slider("A_0", "mol/L", (0.1, 5.0), a0.v / 1e3, 0.1)],
        bindings(&[("k1", "reactor.k1"), ("k2", "reactor.k2"), ("A_0", "reactor.A_0")]),
        vec![step(format!("A turns into B (k1 = {:.2}/s), and B into C (k2 = {:.2}/s). B builds up, peaks at t = ln(k1/k2)/(k1 - k2) = {t_max:.2} s, then runs down.", k1.v, k2.v),
                  Some(CameraSpec { target: [0.0, 2.2, 0.5], yaw_deg: 0.0, pitch_deg: 8.0, distance: 13.0 })),
             step("Make k2 much larger than k1: B never accumulates (the steady-state approximation). Make it smaller: B piles up.".into(), None)],
        labelled(&[("k1", &k1), ("k2", &k2), ("A_0", &a0)], &["reactor"]))
}

/// A Gaussian wave packet in a box (natural units).
pub fn quantum(_g: &ConceptGraph) -> Session {
    shell(_g, "quantum", vec![Entity::Model { id: "packet".into(), setup: ModelSetup::WavePacket { box_length: 40.0, momentum: 2.0, width: 1.5 } }],
        vec![slider("momentum", "", (0.0, 5.0), 2.0, 0.1), slider("width", "", (0.5, 5.0), 1.5, 0.1)],
        bindings(&[("momentum", "packet.momentum"), ("width", "packet.width")]),
        vec![step("A particle in a box, as a wave packet: the curve is the probability density |ψ|². It moves, spreads, and reflects off the walls, while the total probability stays 1.".into(),
                  Some(CameraSpec { target: [0.0, 2.2, 0.5], yaw_deg: 0.0, pitch_deg: 8.0, distance: 13.0 })),
             step("Make the packet narrower: it spreads faster (a sharper position means a wider spread of momentum: the uncertainty principle).".into(), None)],
        labelled(&[], &["packet", "momentum", "width"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_sim::report::Grade;

    fn graph(md: &str) -> ConceptGraph { lumen_ingest::ingest_markdown("doc.md", md).unwrap().graph }

    /// Each archetype: the document selects it, its Spec validates and builds, and the grade is computed.
    fn builds(md: &str, archetype: &str) -> (Session, lumen_core::build::Scene) {
        let g = graph(md);
        let chosen = match crate::select(&g) { crate::Choice::Chosen(s) => s.archetype, crate::Choice::Offer(l) => l[0].archetype.clone(), crate::Choice::ConceptMap => "concept_map".into() };
        assert_eq!(chosen, archetype, "{:?}", crate::suggest(&g).iter().map(|s| (s.archetype.clone(), s.score)).collect::<Vec<_>>());
        let spec = crate::generate(&g, archetype).unwrap();
        let scene = lumen_core::build(&spec, &lumen_core::defaults(&spec)).unwrap();
        (spec, scene)
    }

    /// Reference scenario: after one period 2πm/(qB) the charge is back where it started, on a circle of radius mv/(qB).
    #[test]
    fn electromagnetism_cyclotron_orbit() {
        let (spec, mut scene) = builds("# Charged particles in a magnetic field\n\nThe Lorentz force $F = q v B$ bends a charged particle into a circle of radius $r = \\frac{m v}{q B}$; the cyclotron frequency is $\\omega = \\frac{q B}{m}$. The magnetic field and the electric field act on the electric charge.\n", "electromagnetism");
        assert_eq!(scene.grade, Grade::VerifiedEngineering);
        let h = scene.handle("ion").unwrap();
        let start = scene.world.body(h).transform.position;
        let (r, period) = (2.0, 2.0 * std::f64::consts::PI); // defaults: m = q = B = 1, v = 2
        let mut max_z: f64 = 0.0;
        let dt = scene.world.fixed_dt;
        let n = (period / dt).round() as usize;
        for _ in 0..n { scene.step(dt); max_z = max_z.max(scene.world.body(h).transform.position.z); }
        let end = scene.world.body(h).transform.position;
        assert!((end - start).length() < 0.01 * r, "back to the start after one period: {:?} vs {:?}", end, start);
        assert!((max_z - r).abs() < 0.01 * r, "radius {max_z} vs {r}");
        assert_eq!(spec.labels["B"].trust, Trust::Template);
    }

    #[test]
    fn thermodynamics_gas() {
        let (_, scene) = builds("# The ideal gas law\n\nKinetic theory explains the ideal gas law $P V = N k T$: the pressure of a gas comes from molecules hitting the walls, at a temperature $T = 300$ K. The Boltzmann constant links temperature and energy.\n", "thermodynamics");
        assert_eq!(scene.grade, Grade::VerifiedEngineering);
        assert_eq!(scene.models.len(), 1);
    }

    #[test]
    fn circuits_rc() {
        let (spec, scene) = builds("# RC circuits\n\nA resistor and a capacitor in a circuit: Ohm's law $V = I R$ and the time constant $\\tau = R C$. With $R = 2$ kΩ and $C = 470$ µF the capacitor charges from a $V = 9$ V battery.\n", "circuits");
        assert_eq!(scene.grade, Grade::VerifiedEngineering);
        assert_eq!(spec.labels["V"].trust, Trust::Sourced, "the stated voltage is used");
    }

    #[test]
    fn kinetics_consecutive() {
        let (_, scene) = builds("# Reaction kinetics\n\nThe reaction rate follows a rate law; the rate constant obeys the Arrhenius equation $k = A e^{-E/(R T)}$. A reactant A forms B, which forms C, each step first-order.\n", "kinetics");
        assert_eq!(scene.grade, Grade::VerifiedEngineering);
    }

    #[test]
    fn quantum_packet() {
        let (_, scene) = builds("# Quantum mechanics\n\nIn quantum mechanics a particle in a box is described by a wave function obeying the Schrödinger equation. The uncertainty principle $\\Delta x \\Delta p \\ge \\hbar / 2$ limits a wave packet; de Broglie: $\\lambda = h / p$.\n", "quantum");
        assert_eq!(scene.grade, Grade::VerifiedEngineering);
    }
}
