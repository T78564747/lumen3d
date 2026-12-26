//! Waves & optics Spec Builder (PRD §6.2.3): standing waves on a string, two-source interference, or
//! refraction, chosen from the document; stated values (wavelength, separation, speed, frequency,
//! refractive indices, angles) are taken from the graph and labelled Sourced, defaults Template.

use crate::corpus;
use crate::mechanics::{label, value};
use lumen_core::graph::{ConceptGraph, NodeKind};
use lumen_core::spec::*;
use lumen_core::units::Dimension;
use std::collections::BTreeMap;

fn step(text: String, camera: Option<CameraSpec>) -> Step { Step { text, highlight: None, set_params: BTreeMap::new(), camera, wait_for: None } }

pub fn waves(g: &ConceptGraph) -> Session {
    let text = corpus(g);
    let title = g.of_kind(NodeKind::Concept).next().map(|c| c.label.clone()).unwrap_or_else(|| g.source_id.clone());
    let source: Vec<Provenance> = g.of_kind(NodeKind::Concept).next().and_then(|c| c.provenance.first().cloned()).into_iter().collect();
    let mut labels = BTreeMap::new();
    let (setup, params, bindings, steps);
    if ["refraction", "snell", "refractive index"].iter().any(|k| text.contains(k)) {
        let n1 = value(g, &["n_1", "n1"], None, 1.0);
        let n2 = value(g, &["n_2", "n2", "n"], None, 1.5);
        let angle = value(g, &["theta_1", "theta", "i"], Some(Dimension::Angle), 40f64.to_radians());
        let deg = angle.v.to_degrees().clamp(0.0, 89.0);
        let out = (n1.v / n2.v * deg.to_radians().sin()).asin().to_degrees();
        setup = WaveSetup::Refraction { n1: n1.v, n2: n2.v, angle_deg: deg };
        params = vec![
            Param::Slider { name: "n1".into(), unit: "".into(), range: (1.0, 2.5), default: n1.v, step: 0.01 },
            Param::Slider { name: "n2".into(), unit: "".into(), range: (1.0, 2.5), default: n2.v, step: 0.01 },
            Param::Slider { name: "angle".into(), unit: "deg".into(), range: (0.0, 89.0), default: deg.round(), step: 1.0 },
        ];
        bindings = [("n1", "medium.n1"), ("n2", "medium.n2"), ("angle", "medium.angle")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<BTreeMap<_, _>>();
        for (k, v) in [("n1", &n1), ("n2", &n2), ("angle", &angle)] { labels.insert(k.to_string(), label(v)); }
        steps = vec![
            step(format!("Light going from n = {:.2} into n = {:.2} at {deg:.0}° bends to {}. Snell's law: n1 sin θ1 = n2 sin θ2.", n1.v, n2.v,
                if out.is_nan() { "total internal reflection".to_string() } else { format!("{out:.1}°") }), Some(CameraSpec { target: [0.0, 0.0, 0.0], yaw_deg: 0.0, pitch_deg: 5.0, distance: 9.0 })),
            step("Swap the indices so light leaves the denser medium, then raise the angle until the ray stops escaping.".into(), None),
        ];
    } else if ["interference", "slit", "fringe"].iter().any(|k| text.contains(k)) {
        let lambda = value(g, &["lambda"], Some(Dimension::Length), 550e-9);
        let d = value(g, &["d"], None, 0.1e-3);
        let screen = value(g, &["L", "D"], None, 1.0);
        let spacing = lambda.v * screen.v / d.v;
        setup = WaveSetup::TwoSource { wavelength: lambda.v, separation: d.v, screen: screen.v };
        params = vec![
            Param::Slider { name: "wavelength".into(), unit: "nm".into(), range: (380.0, 750.0), default: (lambda.v * 1e9).clamp(380.0, 750.0).round(), step: 1.0 },
            Param::Slider { name: "separation".into(), unit: "mm".into(), range: (0.02, 1.0), default: (d.v * 1e3).clamp(0.02, 1.0), step: 0.01 },
        ];
        bindings = [("wavelength", "slits.wavelength"), ("separation", "slits.separation")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        labels.insert("wavelength".into(), label(&lambda));
        labels.insert("separation".into(), label(&d));
        steps = vec![
            step(format!("Two sources {:.2} mm apart with λ = {:.0} nm make bright fringes every λL/d ≈ {:.2} mm on a screen {:.1} m away.", d.v * 1e3, lambda.v * 1e9, spacing * 1e3, screen.v),
                Some(CameraSpec { target: [0.5, 1.2, 0.0], yaw_deg: 40.0, pitch_deg: 20.0, distance: 15.0 })),
            step("Make the wavelength longer or move the sources closer: the fringes spread out.".into(), None),
        ];
    } else {
        let speed = value(g, &["v", "c"], Some(Dimension::Speed), 4.0);
        let length = value(g, &["L", "l"], Some(Dimension::Length), 2.0);
        let mode = value(g, &["n", "m"], None, 3.0);
        let m = mode.v.round().clamp(1.0, 8.0);
        setup = WaveSetup::String { length: length.v, mode: m, speed: speed.v };
        params = vec![
            Param::Slider { name: "mode".into(), unit: "".into(), range: (1.0, 8.0), default: m, step: 1.0 },
            Param::Slider { name: "speed".into(), unit: "m/s".into(), range: (0.5, (speed.v * 3.0).max(10.0).round()), default: speed.v, step: 0.5 },
        ];
        bindings = [("mode", "string.mode"), ("speed", "string.speed")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        labels.insert("mode".into(), label(&mode));
        labels.insert("speed".into(), label(&speed));
        steps = vec![
            step(format!("Mode {m:.0} on a {:.1} m string: wavelength 2L/n = {:.2} m, frequency n·c/(2L) = {:.2} Hz.", length.v, 2.0 * length.v / m, m * speed.v / (2.0 * length.v)),
                Some(CameraSpec { target: [0.0, 1.5, 0.0], yaw_deg: 0.0, pitch_deg: 8.0, distance: (length.v * 2.2).clamp(5.0, 40.0) })),
            step("Change the mode: each step adds one more node (a point that never moves).".into(), None),
        ];
    }
    let id = match setup { WaveSetup::Refraction { .. } => "medium", WaveSetup::TwoSource { .. } => "slits", WaveSetup::String { .. } => "string" };
    labels.insert(id.to_string(), Label { trust: Trust::Template, provenance: Vec::new() });
    Session {
        version: 1, seed: 1, title, archetype: "waves".into(), level: Level::Intro, source, physics: Physics::default(),
        entities: vec![Entity::Wave { id: id.into(), setup }], rules: Vec::new(), params, bindings,
        interactions: vec![Interaction::Orbit], steps, quizzes: Vec::new(), labels,
    }
}
