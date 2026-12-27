//! Models run on lumen-sim's verified solvers (PRD-3 §7 archetypes): an ideal gas, a series circuit, mass-action
//! reactions and a quantum wave packet. Circuits and reactions are solved ahead for the whole run (with the
//! solvers' own error control) and played back; the gas and the wave packet step live.

use crate::spec::{ModelSetup, ReactionSpec};
use crate::units::Dimension;
use lumen_sim::report::Domain;
use std::collections::BTreeMap;

/// Argon atom mass (kg).
pub const GAS_PARTICLE_MASS: f64 = 6.633_5e-26;
pub const MAX_GAS_PARTICLES: u32 = 800;
pub const MAX_SPECIES: usize = 8;
pub const MAX_REACTIONS: usize = 12;
/// Samples in a precomputed run; played back over PLAYBACK_SECONDS.
pub const SAMPLES: usize = 400;
pub const PLAYBACK_SECONDS: f64 = 12.0;

/// The fields params can bind to, with their dimensions.
pub fn fields(setup: &ModelSetup) -> Vec<(String, Dimension)> {
    use Dimension::*;
    let f = |v: &[(&str, Dimension)]| v.iter().map(|(n, d)| (n.to_string(), *d)).collect();
    match setup {
        ModelSetup::Gas { .. } => f(&[("particles", Dimensionless), ("temperature", Temperature), ("box_size", Length)]),
        ModelSetup::Circuit { .. } => f(&[("volts", Voltage), ("ohms", Resistance), ("farads", Capacitance), ("henries", Inductance)]),
        // A first-order rate constant is 1/s; other orders carry concentration units, left unchecked.
        ModelSetup::Reaction { species, reactions, .. } => reactions.iter().enumerate()
            .map(|(i, r)| (format!("k{}", i + 1), if r.reactants.iter().map(|x| x.1).sum::<u32>() == 1 { Frequency } else { Dimensionless }))
            .chain(species.iter().map(|s| (format!("{s}_0"), Concentration))).collect(),
        ModelSetup::WavePacket { .. } => f(&[("box_length", Dimensionless), ("momentum", Dimensionless), ("width", Dimensionless)]),
    }
}

pub fn domain(setup: &ModelSetup) -> Domain {
    match setup { ModelSetup::Gas { .. } => Domain::Thermodynamics, ModelSetup::Circuit { .. } => Domain::Electronics, ModelSetup::Reaction { .. } => Domain::Kinetics, ModelSetup::WavePacket { .. } => Domain::Quantum }
}

pub fn check(setup: &ModelSetup) -> Result<(), String> {
    let pos = |x: f64| x.is_finite() && x > 0.0;
    match setup {
        ModelSetup::Gas { particles, temperature, box_size } => {
            if !(2..=MAX_GAS_PARTICLES).contains(particles) { return Err(format!("2 to {MAX_GAS_PARTICLES} particles")); }
            if !(pos(*temperature) && pos(*box_size)) { return Err("temperature and box size must be > 0".into()); }
        }
        ModelSetup::Circuit { volts, ohms, farads, henries } => {
            if !(volts.is_finite() && pos(*ohms) && pos(*farads) && henries.is_finite() && *henries >= 0.0) { return Err("needs ohms > 0, farads > 0, henries >= 0 and finite volts".into()); }
        }
        ModelSetup::Reaction { species, reactions, initial } => {
            if species.is_empty() || species.len() > MAX_SPECIES { return Err(format!("1 to {MAX_SPECIES} species")); }
            if reactions.is_empty() || reactions.len() > MAX_REACTIONS { return Err(format!("1 to {MAX_REACTIONS} reactions")); }
            if initial.len() != species.len() || initial.iter().any(|c| !c.is_finite() || *c < 0.0) { return Err("one initial concentration >= 0 per species".into()); }
            for r in reactions {
                if !pos(r.k) { return Err("rate constants must be > 0".into()); }
                for (s, order) in r.reactants.iter().chain(&r.products) {
                    if !species.contains(s) { return Err(format!("unknown species {s:?}")); }
                    if !(1..=3).contains(order) { return Err("stoichiometric coefficients 1 to 3".into()); }
                }
                if r.reactants.is_empty() { return Err("a reaction needs a reactant".into()); }
            }
        }
        ModelSetup::WavePacket { box_length, momentum, width } => {
            if !(pos(*box_length) && momentum.is_finite() && pos(*width) && *width < box_length / 4.0) { return Err("needs box length > 0, width > 0 and below a quarter of the box".into()); }
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct ModelRun { pub id: String, pub kind: ModelKind }

#[derive(Clone, Debug)]
pub enum ModelKind {
    Gas { gas: lumen_sim::gas::IdealGas, n: usize, temperature: f64, dt: f64, time: f64 },
    /// Precomputed: (t, capacitor voltage, current) and the circuit's time scale.
    Circuit { samples: Vec<(f64, f64, f64)>, volts: f64, ohms: f64, farads: f64, henries: f64, playhead: f64 },
    /// Precomputed: (t, concentrations).
    Reaction { species: Vec<String>, samples: Vec<(f64, Vec<f64>)>, playhead: f64 },
    Packet { solver: lumen_sim::quantum::Schrodinger1D, dt: f64, time: f64, norm0: f64, box_length: f64 },
}

impl ModelRun {
    /// `overrides`: values bound from params (SI), by field name. The setup must pass `check`.
    pub fn new(id: String, setup: &ModelSetup, overrides: &BTreeMap<String, f64>, seed: u64) -> Result<Self, String> {
        let o = |name: &str, v: f64| overrides.get(name).copied().unwrap_or(v);
        let kind = match setup {
            ModelSetup::Gas { particles, temperature, box_size } => {
                let (n, t, l) = (o("particles", *particles as f64).round().clamp(2.0, MAX_GAS_PARTICLES as f64) as usize, o("temperature", *temperature), o("box_size", *box_size));
                if !(t > 0.0 && l > 0.0) { return Err("temperature and box size must be > 0".into()); }
                let gas = lumen_sim::gas::IdealGas::new(n, GAS_PARTICLE_MASS, l, t, seed);
                // A typical atom crosses the box in about 2 s of playback at 60 frames a second.
                let speed = (lumen_sim::gas::BOLTZMANN * t / GAS_PARTICLE_MASS).sqrt();
                ModelKind::Gas { gas, n, temperature: t, dt: l / speed / 120.0, time: 0.0 }
            }
            ModelSetup::Circuit { volts, ohms, farads, henries } => {
                let (v, r, c, l) = (o("volts", *volts), o("ohms", *ohms), o("farads", *farads), o("henries", *henries));
                if !(r > 0.0 && c > 0.0 && l >= 0.0) { return Err("needs ohms > 0, farads > 0, henries >= 0".into()); }
                ModelKind::Circuit { samples: solve_circuit(v, r, c, l)?, volts: v, ohms: r, farads: c, henries: l, playhead: 0.0 }
            }
            ModelSetup::Reaction { species, reactions, initial } => {
                let ks: Vec<f64> = reactions.iter().enumerate().map(|(i, r)| o(&format!("k{}", i + 1), r.k)).collect();
                let c0: Vec<f64> = species.iter().zip(initial).map(|(s, c)| o(&format!("{s}_0"), *c)).collect();
                ModelKind::Reaction { species: species.clone(), samples: solve_reactions(species, reactions, &ks, &c0)?, playhead: 0.0 }
            }
            ModelSetup::WavePacket { box_length, momentum, width } => {
                let (len, p, w) = (o("box_length", *box_length), o("momentum", *momentum), o("width", *width));
                if !(len > 0.0 && w > 0.0 && w < len / 4.0) { return Err("needs width below a quarter of the box".into()); }
                let mut solver = lumen_sim::quantum::Schrodinger1D::new(0.0, len, 400, 1.0, 1.0);
                let x0 = len / 4.0;
                solver.set_psi(|x| lumen_sim::quantum::Complex::from_polar((-((x - x0) / (2.0 * w)).powi(2)).exp(), p * x));
                let norm0 = solver.norm();
                // The packet crosses the box in about 6 s of playback (or spreads over it, when it barely moves).
                let crossing = len / p.abs().max(1.0 / w);
                ModelKind::Packet { solver, dt: crossing / 360.0, time: 0.0, norm0, box_length: len }
            }
        };
        Ok(Self { id, kind })
    }

    pub fn advance(&mut self, frame_dt: f64) {
        let frame_dt = frame_dt.clamp(0.0, 0.1);
        let k = frame_dt * 60.0; // in 60 Hz frames
        match &mut self.kind {
            ModelKind::Gas { gas, dt, time, .. } => { let n = (k * 2.0).round().max(1.0) as usize; for _ in 0..n { gas.step(*dt / 2.0); } *time += *dt * k; }
            ModelKind::Circuit { playhead, .. } | ModelKind::Reaction { playhead, .. } => *playhead = (*playhead + frame_dt / PLAYBACK_SECONDS) % 1.0,
            ModelKind::Packet { solver, dt, time, .. } => { let n = (k * 2.0).round().max(1.0) as usize; for _ in 0..n { let _ = solver.step(*dt / 2.0); } *time += *dt * k; }
        }
    }

    /// Numbers for the state hash.
    pub fn state(&self) -> Vec<f64> {
        match &self.kind {
            ModelKind::Gas { gas, .. } => gas.positions.iter().flat_map(|p| [p.x, p.y, p.z]).collect(),
            ModelKind::Circuit { playhead, .. } | ModelKind::Reaction { playhead, .. } => vec![*playhead],
            ModelKind::Packet { solver, .. } => solver.psi().iter().map(|c| c.norm_sqr()).collect(),
        }
    }
}

/// The sample at a playhead in 0..1.
pub fn sample_at<T>(samples: &[T], playhead: f64) -> &T { &samples[((playhead * (samples.len() - 1) as f64) as usize).min(samples.len() - 1)] }

/// Switch-on transient of a series R(L)C circuit: (t, capacitor voltage, current) over about six time constants.
pub fn solve_circuit(volts: f64, ohms: f64, farads: f64, henries: f64) -> Result<Vec<(f64, f64, f64)>, String> {
    use lumen_sim::circuit::{Circuit, Element, Waveform, GROUND};
    let tau = ohms * farads;
    let t_end = if henries > 0.0 { 6.0 * tau.max(2.0 * std::f64::consts::PI * (henries * farads).sqrt()).max(2.0 * henries / ohms) } else { 6.0 * tau };
    let mut c = Circuit::new();
    let (top, mid) = (c.node(), c.node());
    let source = c.add(Element::VoltageSource { pos: top, neg: GROUND, volts: Waveform::Pulse { v1: 0.0, v2: volts, delay: 0.0, rise: t_end * 1e-6, fall: t_end * 1e-6, width: 10.0 * t_end, period: 0.0 } }).map_err(|e| format!("{e:?}"))?;
    let cap_top = if henries > 0.0 { let n = c.node(); c.add(Element::Inductor { a: mid, b: n, henries }).map_err(|e| format!("{e:?}"))?; n } else { mid };
    c.add(Element::Resistor { a: top, b: mid, ohms }).map_err(|e| format!("{e:?}"))?;
    c.add(Element::Capacitor { a: cap_top, b: GROUND, farads }).map_err(|e| format!("{e:?}"))?;
    let sols = c.transient(t_end / 4000.0, t_end).map_err(|e| format!("{e:?}"))?;
    let stride = (sols.len() / SAMPLES).max(1);
    Ok(sols.iter().step_by(stride).map(|s| (s.time, s.voltage(cap_top), -c.current(s, source).unwrap_or(0.0))).collect())
}

/// Concentrations over time until the slowest reaction has run about five lifetimes.
pub fn solve_reactions(species: &[String], reactions: &[ReactionSpec], ks: &[f64], c0: &[f64]) -> Result<Vec<(f64, Vec<f64>)>, String> {
    use lumen_sim::kinetics::{Mechanism, Reaction, Tolerance};
    let idx = |s: &str| species.iter().position(|x| x == s).expect("checked");
    let mech = Mechanism { species: species.len(), reactions: reactions.iter().zip(ks).map(|(r, k)| Reaction {
        reactants: r.reactants.iter().map(|(s, n)| (idx(s), *n)).collect(), products: r.products.iter().map(|(s, n)| (idx(s), *n)).collect(), k: *k }).collect() };
    let scale = c0.iter().copied().fold(0.0, f64::max).max(1e-12);
    // Pseudo-first-order lifetimes: 1 / (k * scale^(order-1)).
    let slowest = reactions.iter().zip(ks).map(|(r, k)| { let order: u32 = r.reactants.iter().map(|x| x.1).sum(); 1.0 / (k * scale.powi(order as i32 - 1)) }).fold(0.0, f64::max);
    let t_end = 5.0 * slowest;
    let tol = Tolerance { rtol: 1e-6, atol: 1e-9 * scale };
    let mut c = c0.to_vec();
    let mut out = vec![(0.0, c.clone())];
    for i in 1..=SAMPLES {
        c = mech.integrate(&c, t_end / SAMPLES as f64, tol).map_err(|e| format!("{e:?}"))?;
        out.push((t_end * i as f64 / SAMPLES as f64, c.clone()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference: PV = NkT, within four standard errors of the measured pressure.
    #[test]
    fn the_gas_obeys_the_ideal_gas_law() {
        let mut r = ModelRun::new("gas".into(), &ModelSetup::Gas { particles: 400, temperature: 300.0, box_size: 1e-8 }, &BTreeMap::new(), 7).unwrap();
        for _ in 0..600 { r.advance(1.0 / 60.0); }
        let ModelKind::Gas { gas, n, temperature, .. } = &r.kind else { unreachable!() };
        let expected = *n as f64 * lumen_sim::gas::BOLTZMANN * temperature / gas.volume();
        let (p, se) = (gas.pressure(), gas.pressure_standard_error());
        assert!((p - expected).abs() < 4.0 * se.max(0.02 * expected), "P = {p:e}, NkT/V = {expected:e}, SE {se:e}");
    }

    /// Reference: an RC circuit charges to 1 - 1/e of the source after one time constant.
    #[test]
    fn an_rc_circuit_charges_with_its_time_constant() {
        let s = solve_circuit(5.0, 1e3, 1e-3, 0.0).unwrap();
        let tau = 1.0;
        let at_tau = s.iter().min_by(|a, b| (a.0 - tau).abs().total_cmp(&(b.0 - tau).abs())).unwrap();
        assert!((at_tau.1 / 5.0 - (1.0 - (-at_tau.0 / tau).exp())).abs() < 2e-3, "v(τ) = {} V at t = {}", at_tau.1, at_tau.0);
        assert!((s.last().unwrap().1 - 5.0).abs() < 0.02, "charged after 6τ");
    }

    #[test]
    fn an_rlc_circuit_rings() {
        let s = solve_circuit(1.0, 10.0, 1e-3, 1.0).unwrap(); // underdamped: overshoots the source voltage
        assert!(s.iter().map(|x| x.1).fold(0.0, f64::max) > 1.3);
    }

    /// Reference: A -> B -> C, B(t) = k1 A0 / (k2 - k1) (e^{-k1 t} - e^{-k2 t}).
    #[test]
    fn consecutive_reactions_match_the_analytic_solution() {
        let species: Vec<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
        let r = |a: &str, b: &str, k| ReactionSpec { reactants: vec![(a.into(), 1)], products: vec![(b.into(), 1)], k };
        let reactions = vec![r("A", "B", 1.0), r("B", "C", 0.5)];
        let s = solve_reactions(&species, &reactions, &[1.0, 0.5], &[1.0, 0.0, 0.0]).unwrap();
        for (t, c) in s.iter().step_by(40) {
            let b = 1.0 / (0.5 - 1.0) * ((-t).exp() - (-0.5 * t).exp());
            assert!((c[1] - b).abs() < 1e-4, "B({t}) = {} vs {b}", c[1]);
            assert!((c.iter().sum::<f64>() - 1.0).abs() < 1e-6, "mass is conserved");
        }
    }

    /// Reference: a free Gaussian packet spreads as sigma(t) = sigma0 sqrt(1 + (t / (2 sigma0^2))^2) (hbar = m = 1),
    /// and the norm is conserved, while it is far from the walls.
    #[test]
    fn a_wave_packet_spreads_as_the_exact_solution_and_keeps_its_norm() {
        let w = 1.0;
        let mut r = ModelRun::new("psi".into(), &ModelSetup::WavePacket { box_length: 60.0, momentum: 0.0, width: w }, &BTreeMap::new(), 1).unwrap();
        let ModelKind::Packet { dt, .. } = r.kind else { unreachable!() };
        let frames = (2.0 / dt).round() as usize; // advance about t = 2
        for _ in 0..frames { r.advance(1.0 / 60.0); }
        let ModelKind::Packet { solver, time, norm0, .. } = &r.kind else { unreachable!() };
        let exact = w * (1.0 + (time / (2.0 * w * w)).powi(2)).sqrt();
        assert!((solver.width() - exact).abs() / exact < 0.01, "width {} vs {exact} at t = {time}", solver.width());
        assert!((solver.norm() - norm0).abs() < 1e-6);
    }

    #[test]
    fn checks_refuse_bad_models() {
        assert!(check(&ModelSetup::Gas { particles: 10_000, temperature: 300.0, box_size: 1.0 }).is_err());
        assert!(check(&ModelSetup::Circuit { volts: 1.0, ohms: 0.0, farads: 1.0, henries: 0.0 }).is_err());
        assert!(check(&ModelSetup::Reaction { species: vec!["A".into()], reactions: vec![ReactionSpec { reactants: vec![("X".into(), 1)], products: vec![], k: 1.0 }], initial: vec![1.0] }).is_err());
        assert!(check(&ModelSetup::WavePacket { box_length: 10.0, momentum: 1.0, width: 5.0 }).is_err());
    }
}
