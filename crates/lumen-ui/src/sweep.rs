//! "Change X, watch Y" (PRD-3 §7 proportionality graphs): run the session headlessly across one slider's range
//! and measure a quantity of the scene at each value.

use lumen_core::build::{build, defaults, ParamValue, Scene};
use lumen_core::equation::RunKind;
use lumen_core::model::ModelKind;
use lumen_core::spec::{Param, Session};
use std::collections::BTreeMap;

/// Values of X tried across the slider's range.
pub const POINTS: usize = 13;
/// Simulated seconds per measurement for live scenes (frames of 1/60 s).
const HORIZON_FRAMES: usize = 600;

#[derive(Clone, Debug, PartialEq)]
pub enum Observable { MaxHeight(String), Distance(String), FinalSpeed(String), EquationPeak(usize, String), EquationPeriod(usize, String), GasPressure, CircuitRiseTime, ReactionPeak(usize, String), ReactionPeakTime(usize, String), PacketWidth }

impl Observable {
    pub fn name(&self) -> String {
        match self {
            Observable::MaxHeight(b) => format!("highest point of {b} (m)"), Observable::Distance(b) => format!("horizontal distance of {b} (m)"),
            Observable::FinalSpeed(b) => format!("speed of {b} after 10 s (m/s)"), Observable::EquationPeak(_, n) => format!("largest |{n}|"),
            Observable::EquationPeriod(_, n) => format!("period of {n} (s)"), Observable::GasPressure => "pressure (Pa)".into(),
            Observable::CircuitRiseTime => "time to 63% of the final voltage (s)".into(), Observable::ReactionPeak(_, s) => format!("peak [{s}] (mol/L)"),
            Observable::ReactionPeakTime(_, s) => format!("time of peak [{s}] (s)"), Observable::PacketWidth => "packet width after 10 s".into(),
        }
    }
}

/// What can be measured in this scene.
pub fn observables(scene: &Scene) -> Vec<Observable> {
    let mut out = Vec::new();
    for (id, _) in &scene.bodies {
        if scene.world.body(scene.handle(id).expect("listed")).body_type != lumen_sim::BodyType::Dynamic { continue; }
        out.extend([Observable::MaxHeight(id.clone()), Observable::Distance(id.clone()), Observable::FinalSpeed(id.clone())]);
    }
    for e in &scene.equations {
        if let RunKind::Ode(r) = &e.kind { for (i, n) in r.names.iter().enumerate() { out.extend([Observable::EquationPeak(i, n.clone()), Observable::EquationPeriod(i, n.clone())]); } }
    }
    for m in &scene.models {
        match &m.kind {
            ModelKind::Gas { .. } => out.push(Observable::GasPressure),
            ModelKind::Circuit { .. } => out.push(Observable::CircuitRiseTime),
            ModelKind::Reaction { species, .. } => for (i, s) in species.iter().enumerate() { out.extend([Observable::ReactionPeak(i, s.clone()), Observable::ReactionPeakTime(i, s.clone())]); },
            ModelKind::Packet { .. } => out.push(Observable::PacketWidth),
        }
    }
    out
}

/// Build the scene with `params` and measure `obs`; None when it cannot be measured (e.g. no full period).
pub fn measure(spec: &Session, params: &BTreeMap<String, ParamValue>, obs: &Observable) -> Option<f64> {
    let mut scene = build(spec, params).ok()?;
    let body = |scene: &Scene, id: &str| scene.handle(id).map(|h| scene.world.body(h).transform.position);
    match obs {
        Observable::CircuitRiseTime => return scene.models.iter().find_map(|m| match &m.kind {
            ModelKind::Circuit { samples, .. } => { let end = samples.last()?.1; samples.iter().find(|s| s.1 >= 0.632 * end).map(|s| s.0) }
            _ => None,
        }),
        Observable::ReactionPeak(i, _) | Observable::ReactionPeakTime(i, _) => return scene.models.iter().find_map(|m| match &m.kind {
            ModelKind::Reaction { samples, .. } => {
                let best = samples.iter().max_by(|a, b| a.1[*i].total_cmp(&b.1[*i]))?;
                Some(if matches!(obs, Observable::ReactionPeak(..)) { best.1[*i] / 1e3 } else { best.0 })
            }
            _ => None,
        }),
        _ => {}
    }
    let (mut max_y, mut start, mut crossings, mut peak) = (f64::MIN, None, Vec::new(), 0.0f64);
    let mut prev: Option<f64> = None;
    for _ in 0..HORIZON_FRAMES {
        scene.advance(1.0 / 60.0);
        match obs {
            Observable::MaxHeight(b) | Observable::Distance(b) => {
                let p = body(&scene, b)?;
                start.get_or_insert(p);
                max_y = max_y.max(p.y);
            }
            Observable::EquationPeak(i, _) | Observable::EquationPeriod(i, _) => {
                let e = scene.equations.first()?;
                let (t, x) = (e.time(), e.state()[*i]);
                peak = peak.max(x.abs());
                if let Some(p) = prev && p < 0.0 && x >= 0.0 { crossings.push(t); }
                prev = Some(x);
            }
            _ => {}
        }
    }
    Some(match obs {
        Observable::MaxHeight(_) => max_y,
        Observable::Distance(b) => { let (s, e) = (start?, body(&scene, b)?); ((e.x - s.x).powi(2) + (e.z - s.z).powi(2)).sqrt() }
        Observable::FinalSpeed(b) => scene.world.body(scene.handle(b)?).linear_velocity.length(),
        Observable::EquationPeak(..) => peak,
        Observable::EquationPeriod(..) => { if crossings.len() < 2 { return None; } (crossings[crossings.len() - 1] - crossings[0]) / (crossings.len() - 1) as f64 }
        Observable::GasPressure => scene.models.iter().find_map(|m| match &m.kind { ModelKind::Gas { gas, .. } => Some(gas.pressure()), _ => None })?,
        Observable::PacketWidth => scene.models.iter().find_map(|m| match &m.kind { ModelKind::Packet { solver, .. } => Some(solver.width()), _ => None })?,
        _ => unreachable!("handled above"),
    })
}

/// Y at evenly spaced values of slider `x` across its range, the other params as given.
pub fn sweep(spec: &Session, params: &BTreeMap<String, ParamValue>, x: &str, obs: &Observable) -> Vec<(f64, f64)> {
    let Some(Param::Slider { range: (lo, hi), step, .. }) = spec.params.iter().find(|p| p.name() == x) else { return Vec::new() };
    let mut p = if params.is_empty() { defaults(spec) } else { params.clone() };
    (0..POINTS).filter_map(|k| {
        let mut v = lo + (hi - lo) * k as f64 / (POINTS - 1) as f64;
        if *step > 0.0 { v = (lo + ((v - lo) / step).round() * step).clamp(*lo, *hi); }
        p.insert(x.to_string(), ParamValue::Number(v));
        measure(spec, &p, obs).filter(|y| y.is_finite()).map(|y| (v, y))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Measured against theory: an oscillator's period is 2π/√(k/m) (m = 1).
    #[test]
    fn an_oscillators_period_falls_as_k_rises() {
        let g = lumen_ingest::ingest_markdown("s.md", "# Spring\n\n$$\\frac{d^2 x}{dt^2} = -\\frac{k}{m} x$$\n\nwith $k = 4$ N/m and $m = 1$ kg.\n").unwrap().graph;
        let spec = lumen_gen::generate(&g, "equation").unwrap();
        let scene = build(&spec, &defaults(&spec)).unwrap();
        let obs = observables(&scene).into_iter().find(|o| matches!(o, Observable::EquationPeriod(0, _))).unwrap();
        let pts = sweep(&spec, &defaults(&spec), "k", &obs);
        assert!(pts.len() >= 8, "{pts:?}");
        for (k, period) in &pts {
            let exact = 2.0 * std::f64::consts::PI / k.sqrt();
            if exact < 4.0 { assert!((period - exact).abs() / exact < 0.02, "k = {k}: T = {period}, exact {exact}"); }
        }
    }

    #[test]
    fn circuit_rise_time_is_proportional_to_r() {
        let g = lumen_ingest::ingest_markdown("c.md", "# RC\n\nA resistor and a capacitor in a circuit.\n").unwrap().graph;
        let spec = lumen_gen::generate(&g, "circuits").unwrap();
        let pts = sweep(&spec, &defaults(&spec), "R", &Observable::CircuitRiseTime);
        let c = 1e-3; // template capacitance
        for (r_kohm, t) in pts.iter().filter(|p| p.0 > 0.0) { assert!((t - r_kohm * 1e3 * c).abs() / (r_kohm * 1e3 * c) < 0.02, "R = {r_kohm} kΩ: {t} s"); }
    }
}
