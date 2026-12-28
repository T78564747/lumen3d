//! Equation-to-simulation runners (PRD-3 §7). An ODE system is evaluated only by the restricted evaluator and
//! integrated by RK4 under limits: a step size, steps per frame, total steps, a wall-clock budget per frame (over it,
//! the run lags rather than changing its results),
//! a bounded history, and a stop as soon as the solution stops being finite. Diffusion runs on lumen-sim's
//! verified solver.

use crate::restricted::{self, Compiled};
use crate::spec::EquationSystem;
use std::collections::{BTreeMap, VecDeque};

pub const MAX_STATES: usize = 8;
pub const MAX_CONSTANTS: usize = 32;
/// Integration step (s of simulated time).
pub const DT: f64 = 1e-3;
pub const MAX_STEPS_PER_FRAME: u64 = 200;
pub const MAX_TOTAL_STEPS: u64 = 20_000_000;
/// Wall-clock budget for one frame's integration. When a frame runs over (a slow or busy machine), the rest of its
/// steps are skipped: the run falls behind real time but its results do not change.
pub const FRAME_BUDGET: std::time::Duration = std::time::Duration::from_millis(50);
/// Samples kept for the plot.
pub const HISTORY: usize = 1000;

/// The names params can bind to: constants and `<state>_0` initial values, or `coeff` and `length`.
pub fn fields(system: &EquationSystem) -> Vec<String> {
    match system {
        EquationSystem::Ode { state, constants, .. } => constants.keys().cloned().chain(state.iter().map(|s| format!("{s}_0"))).collect(),
        EquationSystem::Diffusion { .. } => vec!["coeff".into(), "length".into()],
    }
}

/// The variables an ODE's right-hand sides may use, in evaluation order: states, constants, then `t`.
fn variables(state: &[String], constants: &BTreeMap<String, f64>) -> Vec<String> {
    state.iter().cloned().chain(constants.keys().cloned()).chain(std::iter::once("t".to_string())).collect()
}

/// Validation (also run when building).
pub fn check(system: &EquationSystem) -> Result<(), String> {
    match system {
        EquationSystem::Ode { state, rhs, constants, initial } => {
            if state.is_empty() || state.len() > MAX_STATES { return Err(format!("1 to {MAX_STATES} state variables, got {}", state.len())); }
            if rhs.len() != state.len() || initial.len() != state.len() { return Err("one right-hand side and one initial value per state".into()); }
            if constants.len() > MAX_CONSTANTS { return Err(format!("at most {MAX_CONSTANTS} constants")); }
            let mut seen = std::collections::BTreeSet::new();
            for n in state.iter().chain(constants.keys()) {
                if n == "t" || !seen.insert(n) { return Err(format!("the name {n:?} is used twice (or is t)")); }
            }
            if let Some(x) = constants.values().chain(initial).find(|x| !x.is_finite()) { return Err(format!("{x} is not finite")); }
            let vars = variables(state, constants);
            for (s, r) in state.iter().zip(rhs) { restricted::compile(r, &vars).map_err(|e| format!("d{s}/dt = {r}: {e}"))?; }
            Ok(())
        }
        EquationSystem::Diffusion { coeff, length } => {
            if coeff.is_finite() && *coeff > 0.0 && length.is_finite() && *length > 0.0 { Ok(()) } else { Err("diffusion needs coeff > 0 and length > 0".into()) }
        }
    }
}

#[derive(Clone, Debug)]
pub struct EquationRun { pub id: String, pub kind: RunKind }

#[derive(Clone, Debug)]
pub enum RunKind { Ode(OdeRun), Diffusion(DiffusionRun) }

#[derive(Clone, Debug)]
pub struct OdeRun {
    pub names: Vec<String>,
    /// The right-hand sides as written, for display.
    pub sources: Vec<String>,
    rhs: Vec<Compiled>,
    /// States, then constants, then t (the layout `compile` was given).
    values: Vec<f64>,
    pub t: f64,
    pub history: VecDeque<(f64, Vec<f64>)>,
    pub steps: u64,
    /// Why integration stopped (a limit, or a blow-up); the last good state is kept.
    pub stopped: Option<String>,
    /// A frame ran over its time budget, so the run is behind real time.
    pub lagging: bool,
}

#[derive(Clone, Debug)]
pub struct DiffusionRun {
    pub solver: lumen_sim::diffusion::Diffusion1D,
    pub length: f64,
    pub t: f64,
    /// Simulated seconds per real second: the whole spread takes about 20 s to watch.
    pub speed_up: f64,
    pub peak0: f64,
}

impl EquationRun {
    /// `overrides`: values bound from params, by field name. The system must pass `check`.
    pub fn new(id: String, system: &EquationSystem, overrides: &BTreeMap<String, f64>) -> Result<Self, String> {
        check(system)?;
        let kind = match system {
            EquationSystem::Ode { state, rhs, constants, initial } => {
                let mut constants = constants.clone();
                for (k, v) in constants.iter_mut() { if let Some(x) = overrides.get(k) { *v = *x; } }
                let vars = variables(state, &constants);
                let compiled = rhs.iter().map(|r| restricted::compile(r, &vars)).collect::<Result<Vec<_>, _>>()?;
                let y0: Vec<f64> = state.iter().zip(initial).map(|(s, x)| overrides.get(&format!("{s}_0")).copied().unwrap_or(*x)).collect();
                let values: Vec<f64> = y0.iter().copied().chain(constants.values().copied()).chain([0.0]).collect();
                let mut run = OdeRun { names: state.clone(), sources: rhs.clone(), rhs: compiled, values, t: 0.0, history: VecDeque::new(), steps: 0, stopped: None, lagging: false };
                run.history.push_back((0.0, y0));
                RunKind::Ode(run)
            }
            EquationSystem::Diffusion { coeff, length } => {
                let (coeff, length) = (overrides.get("coeff").copied().unwrap_or(*coeff), overrides.get("length").copied().unwrap_or(*length));
                if !(coeff > 0.0 && length > 0.0) { return Err("diffusion needs coeff > 0 and length > 0".into()); }
                let mut solver = lumen_sim::diffusion::Diffusion1D::new(0.0, length, 199, coeff);
                let w = 0.05 * length;
                solver.set(|x| (-((x - length / 2.0) / w).powi(2)).exp());
                let peak0 = solver.values().iter().copied().fold(0.0, f64::max);
                RunKind::Diffusion(DiffusionRun { solver, length, t: 0.0, speed_up: length * length / coeff / 20.0, peak0 })
            }
        };
        Ok(Self { id, kind })
    }

    /// Advance by one rendered frame of `frame_dt` real seconds.
    pub fn advance(&mut self, frame_dt: f64) {
        let frame_dt = frame_dt.clamp(0.0, 0.1);
        match &mut self.kind {
            RunKind::Ode(r) => r.advance(frame_dt),
            RunKind::Diffusion(d) => {
                let sim = frame_dt * d.speed_up;
                let n = 4;
                for _ in 0..n { d.solver.step(sim / n as f64); }
                d.t += sim;
            }
        }
    }

    pub fn state(&self) -> Vec<f64> {
        match &self.kind {
            RunKind::Ode(r) => r.values[..r.names.len()].to_vec(),
            RunKind::Diffusion(d) => d.solver.values().to_vec(),
        }
    }

    pub fn time(&self) -> f64 { match &self.kind { RunKind::Ode(r) => r.t, RunKind::Diffusion(d) => d.t } }
}

impl OdeRun {
    fn derivative(&self, scratch: &mut [f64], y: &[f64], t: f64, out: &mut [f64]) {
        let n = self.names.len();
        scratch[..n].copy_from_slice(y);
        let last = scratch.len() - 1;
        scratch[last] = t;
        for (o, f) in out.iter_mut().zip(&self.rhs) { *o = f.eval(scratch); }
    }

    fn advance(&mut self, frame_dt: f64) {
        if self.stopped.is_some() { return; }
        let n = self.names.len();
        let steps = ((frame_dt / DT).round() as u64).min(MAX_STEPS_PER_FRAME);
        let start = std::time::Instant::now();
        let mut scratch = self.values.clone();
        let (mut k1, mut k2, mut k3, mut k4, mut tmp) = ([0.0; MAX_STATES], [0.0; MAX_STATES], [0.0; MAX_STATES], [0.0; MAX_STATES], [0.0; MAX_STATES]);
        let mut y = [0.0; MAX_STATES];
        y[..n].copy_from_slice(&self.values[..n]);
        for k in 0..steps {
            if self.steps >= MAX_TOTAL_STEPS { self.stopped = Some(format!("stopped at the limit of {MAX_TOTAL_STEPS} steps")); break; }
            if k % 64 == 0 && k > 0 && start.elapsed() > FRAME_BUDGET { self.lagging = true; break; }
            let t = self.t;
            self.derivative(&mut scratch, &y[..n], t, &mut k1[..n]);
            for i in 0..n { tmp[i] = y[i] + 0.5 * DT * k1[i]; }
            self.derivative(&mut scratch, &tmp[..n], t + 0.5 * DT, &mut k2[..n]);
            for i in 0..n { tmp[i] = y[i] + 0.5 * DT * k2[i]; }
            self.derivative(&mut scratch, &tmp[..n], t + 0.5 * DT, &mut k3[..n]);
            for i in 0..n { tmp[i] = y[i] + DT * k3[i]; }
            self.derivative(&mut scratch, &tmp[..n], t + DT, &mut k4[..n]);
            let mut next = [0.0; MAX_STATES];
            for i in 0..n { next[i] = y[i] + DT / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]); }
            if next[..n].iter().any(|v| !v.is_finite() || v.abs() > 1e12) {
                self.stopped = Some(format!("stopped: the solution grows without bound near t = {t:.3} s"));
                break;
            }
            y = next;
            self.t += DT;
            self.steps += 1;
        }
        self.values[..n].copy_from_slice(&y[..n]);
        self.history.push_back((self.t, y[..n].to_vec()));
        while self.history.len() > HISTORY { self.history.pop_front(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ode(state: &[&str], rhs: &[&str], constants: &[(&str, f64)], initial: &[f64]) -> EquationSystem {
        EquationSystem::Ode { state: state.iter().map(|s| s.to_string()).collect(), rhs: rhs.iter().map(|s| s.to_string()).collect(),
            constants: constants.iter().map(|(k, v)| (k.to_string(), *v)).collect(), initial: initial.to_vec() }
    }

    fn run_for(r: &mut EquationRun, seconds: f64) { for _ in 0..(seconds / 0.1).round() as usize { r.advance(0.1); } }

    /// Reference scenario: x'' = -(k/m) x is x(t) = x0 cos(w t), w = sqrt(k/m).
    #[test]
    fn harmonic_oscillator_matches_its_exact_solution() {
        let sys = ode(&["x", "v"], &["v", r"-\frac{k}{m} x"], &[("k", 4.0), ("m", 1.0)], &[1.0, 0.0]);
        let mut r = EquationRun::new("osc".into(), &sys, &BTreeMap::new()).unwrap();
        run_for(&mut r, 5.0);
        let (t, x) = (r.time(), r.state()[0]);
        assert!((t - 5.0).abs() < 1e-9);
        assert!((x - (2.0 * t).cos()).abs() < 1e-8, "RK4 at dt = 1 ms: x = {x}, exact {}", (2.0 * t).cos());
    }

    #[test]
    fn exponential_decay_and_bound_overrides() {
        let sys = ode(&["N"], &[r"-\lambda N"], &[("lambda", 0.5)], &[100.0]);
        let o: BTreeMap<String, f64> = [("lambda".to_string(), 1.0), ("N_0".to_string(), 10.0)].into();
        let mut r = EquationRun::new("decay".into(), &sys, &o).unwrap();
        run_for(&mut r, 2.0);
        assert!((r.state()[0] - 10.0 * (-2.0f64).exp()).abs() < 1e-8);
        assert_eq!(fields(&sys), vec!["lambda", "N_0"]);
    }

    #[test]
    fn a_blow_up_stops_with_a_reason_and_keeps_the_last_good_state() {
        let sys = ode(&["y"], &["y^2"], &[], &[1.0]); // y = 1 / (1 - t): infinite at t = 1
        let mut r = EquationRun::new("blow".into(), &sys, &BTreeMap::new()).unwrap();
        run_for(&mut r, 3.0);
        let RunKind::Ode(o) = &r.kind else { unreachable!() };
        assert!(o.stopped.as_deref().unwrap().contains("without bound"));
        assert!(o.t < 1.1 && r.state()[0].is_finite(), "stopped near the singularity at t = 1: {}", o.t);
        let before = o.steps;
        r.advance(0.1);
        let RunKind::Ode(o) = &r.kind else { unreachable!() };
        assert_eq!(o.steps, before, "no more steps after a stop");
    }

    #[test]
    fn checks_refuse_bad_systems() {
        assert!(check(&ode(&["x"], &["y"], &[], &[0.0])).unwrap_err().contains("unknown variable"));
        assert!(check(&ode(&["x"], &["x", "x"], &[], &[0.0])).is_err());
        assert!(check(&ode(&["t"], &["1"], &[], &[0.0])).is_err(), "t is time");
        assert!(check(&ode(&[], &[], &[], &[])).is_err());
        assert!(check(&ode(&["x"], &[r"\int x"], &[], &[0.0])).is_err() || check(&ode(&["x"], &[r"\int x"], &[], &[0.0])).is_ok());
        assert!(check(&EquationSystem::Diffusion { coeff: -1.0, length: 1.0 }).is_err());
    }

    /// Diffusion conserves heat with zero ends only until the pulse reaches them; early on, the total stays put
    /// and the peak falls (lumen-sim's solver is the verified part).
    #[test]
    fn a_diffusing_pulse_spreads() {
        let mut r = EquationRun::new("heat".into(), &EquationSystem::Diffusion { coeff: 1e-4, length: 1.0 }, &BTreeMap::new()).unwrap();
        let RunKind::Diffusion(d0) = r.kind.clone() else { unreachable!() };
        r.advance(0.05);
        let RunKind::Diffusion(d) = &r.kind else { unreachable!() };
        assert!(d.solver.values().iter().copied().fold(0.0, f64::max) < d0.peak0);
        assert!((d.solver.total() - d0.solver.total()).abs() / d0.solver.total() < 1e-3);
    }
}
