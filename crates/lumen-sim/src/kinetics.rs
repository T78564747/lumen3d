//! Chemistry: reaction kinetics with mass-action rates, integrated by an adaptive stiff solver.
//! Solver: ROS2, a second-order L-stable Rosenbrock method (Verwer, Spee, Blom & Hundsdorfer,
//! SIAM J. Sci. Comput. 20, 1999) with an embedded first-order error estimate.
//! Benchmark: Robertson's stiff problem (Hairer & Wanner, "Solving ODEs II", 1996).
//!
//! Validation: matches Cantera 3.2 (CVODES) on mass-action mechanisms in `tests/fixtures/cantera`.
//!
//! Limits: constant temperature (use `arrhenius` to set k); ideal mass action, so no third-body,
//! pressure-dependent (falloff) or equilibrium-derived reverse rates (GRI-Mech 3.0 needs all three);
//! concentrations may dip slightly below zero within tolerance.

use crate::linalg::{solve, Singular};
use crate::Decimal;

/// J / (mol K)
pub const GAS_CONSTANT: Decimal = 8.314_462_618;

/// Rate constant k = a * exp(-ea / (R T)); ea in J/mol, t in kelvin.
pub fn arrhenius(a: Decimal, ea: Decimal, t: Decimal) -> Decimal { a * (-ea / (GAS_CONSTANT * t)).exp() }

/// One reaction. Each species appears at most once per side: write 2B as (B, 2).
#[derive(Clone, Debug, PartialEq)]
pub struct Reaction {
    pub reactants: Vec<(usize, u32)>,
    pub products: Vec<(usize, u32)>,
    /// Mass-action rate constant: rate = k * product of [reactant]^order.
    pub k: Decimal,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mechanism { pub species: usize, pub reactions: Vec<Reaction> }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance { pub rtol: Decimal, pub atol: Decimal }

impl Default for Tolerance {
    fn default() -> Self { Self { rtol: 1e-6, atol: 1e-12 } }
}

#[derive(Clone, Debug, PartialEq)]
pub enum KineticsError {
    Invalid(String),
    Singular,
    /// Gave up after `MAX_STEPS` steps or a step size underflow.
    TooManySteps { t: Decimal },
}

impl From<Singular> for KineticsError {
    fn from(_: Singular) -> Self { KineticsError::Singular }
}

const MAX_STEPS: usize = 1_000_000;
const GAMMA: Decimal = 1.0 + std::f64::consts::FRAC_1_SQRT_2;

impl Mechanism {
    fn validate(&self, c: &[Decimal]) -> Result<(), KineticsError> {
        if c.len() != self.species { return Err(KineticsError::Invalid(format!("{} concentrations for {} species", c.len(), self.species))); }
        for r in &self.reactions {
            if !(r.k.is_finite() && r.k >= 0.0) { return Err(KineticsError::Invalid(format!("bad rate constant {}", r.k))); }
            if r.reactants.iter().chain(&r.products).any(|&(s, nu)| s >= self.species || nu == 0) {
                return Err(KineticsError::Invalid(format!("unknown species or zero order in {r:?}")));
            }
        }
        Ok(())
    }

    fn rate(r: &Reaction, c: &[Decimal]) -> Decimal { r.reactants.iter().fold(r.k, |w, &(s, nu)| w * c[s].powi(nu as i32)) }

    /// dc/dt
    pub fn derivatives(&self, c: &[Decimal], out: &mut [Decimal]) {
        out.iter_mut().for_each(|x| *x = 0.0);
        for r in &self.reactions {
            let w = Self::rate(r, c);
            for &(s, nu) in &r.reactants { out[s] -= nu as Decimal * w; }
            for &(s, nu) in &r.products { out[s] += nu as Decimal * w; }
        }
    }

    /// Exact Jacobian d(dc/dt)/dc of the mass-action rates.
    pub fn jacobian(&self, c: &[Decimal]) -> Vec<Vec<Decimal>> {
        let n = self.species;
        let mut j = vec![vec![0.0; n]; n];
        for r in &self.reactions {
            for &(sj, _) in &r.reactants {
                // d rate / d c[sj]
                let d = r.reactants.iter().fold(r.k, |w, &(s, nu)| {
                    if s == sj { w * nu as Decimal * c[s].powi(nu as i32 - 1) } else { w * c[s].powi(nu as i32) }
                });
                for &(s, nu) in &r.reactants { j[s][sj] -= nu as Decimal * d; }
                for &(s, nu) in &r.products { j[s][sj] += nu as Decimal * d; }
            }
        }
        j
    }

    /// Concentrations at t_end, starting from c0 at t = 0.
    pub fn integrate(&self, c0: &[Decimal], t_end: Decimal, tol: Tolerance) -> Result<Vec<Decimal>, KineticsError> {
        Ok(self.integrate_with_error(c0, t_end, tol)?.0)
    }

    /// Like `integrate`, also returning an error estimate: the sum of the accepted steps' largest local errors.
    pub fn integrate_with_error(&self, c0: &[Decimal], t_end: Decimal, tol: Tolerance) -> Result<(Vec<Decimal>, Decimal), KineticsError> {
        self.validate(c0)?;
        ros2(|y, out| self.derivatives(y, out), |y| self.jacobian(y), c0, t_end, tol)
    }
}

/// One ROS2 step: returns (new y, error estimate).
fn ros2_step(f: &impl Fn(&[Decimal], &mut [Decimal]), jac: &impl Fn(&[Decimal]) -> Vec<Vec<Decimal>>, y: &[Decimal], h: Decimal)
    -> Result<(Vec<Decimal>, Vec<Decimal>), Singular> {
    let n = y.len();
    // M = I - gamma h J
    let mut m = jac(y);
    for (i, row) in m.iter_mut().enumerate() {
        for v in row.iter_mut() { *v *= -GAMMA * h; }
        row[i] += 1.0;
    }
    let mut k1 = vec![0.0; n];
    f(y, &mut k1);
    solve(&mut m.clone(), &mut k1)?;
    let y1: Vec<Decimal> = y.iter().zip(&k1).map(|(a, k)| a + h * k).collect();
    let mut k2 = vec![0.0; n];
    f(&y1, &mut k2);
    for (a, b) in k2.iter_mut().zip(&k1) { *a -= 2.0 * b; }
    solve(&mut m, &mut k2)?;
    let y_new = (0..n).map(|i| y[i] + h * (1.5 * k1[i] + 0.5 * k2[i])).collect();
    let err = (0..n).map(|i| h * 0.5 * (k1[i] + k2[i])).collect();
    Ok((y_new, err))
}

/// Integrate dy/dt = f(y) from t = 0 to t_end with adaptive steps (stiff-stable). Returns y(t_end) and an
/// error estimate (sum of the accepted steps' largest local errors).
/// `jac` is the Jacobian of f; ROS2 needs it exact (or close) to keep its order.
pub fn ros2(f: impl Fn(&[Decimal], &mut [Decimal]), jac: impl Fn(&[Decimal]) -> Vec<Vec<Decimal>>, y0: &[Decimal], t_end: Decimal, tol: Tolerance)
    -> Result<(Vec<Decimal>, Decimal), KineticsError> {
    if !(t_end.is_finite() && t_end >= 0.0 && tol.rtol > 0.0 && tol.atol > 0.0) {
        return Err(KineticsError::Invalid(format!("bad end time {t_end} or tolerance {tol:?}")));
    }
    let mut y = y0.to_vec();
    let (mut t, mut h, mut estimate) = (0.0, (t_end * 1e-6).max(1e-12), 0.0);
    for _ in 0..MAX_STEPS {
        if t >= t_end { return Ok((y, estimate)); }
        h = h.min(t_end - t);
        let (y_new, err) = ros2_step(&f, &jac, &y, h)?;
        let e = (err.iter().zip(y.iter().zip(&y_new))
            .map(|(e, (a, b))| (e / (tol.atol + tol.rtol * a.abs().max(b.abs()))).powi(2))
            .sum::<Decimal>() / y.len() as Decimal).sqrt();
        if e <= 1.0 && y_new.iter().all(|v| v.is_finite()) {
            t += h;
            y = y_new;
            estimate += err.iter().fold(0.0, |m: Decimal, v| m.max(v.abs()));
        }
        let factor = if e.is_finite() { (0.9 / e.max(1e-10).sqrt()).clamp(0.2, 5.0) } else { 0.2 };
        h *= factor;
        if h < 1e-14 * t_end.max(1e-300) { return Err(KineticsError::TooManySteps { t }); }
    }
    Err(KineticsError::TooManySteps { t })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(a: Decimal, b: Decimal) -> Decimal { ((a - b) / b).abs() }

    #[test]
    fn first_order_decay_is_exponential() {
        let m = Mechanism { species: 2, reactions: vec![Reaction { reactants: vec![(0, 1)], products: vec![(1, 1)], k: 2.0 }] };
        let c = m.integrate(&[1.0, 0.0], 1.0, Tolerance { rtol: 1e-9, atol: 1e-14 }).unwrap();
        assert!(rel(c[0], (-2.0_f64).exp()) < 1e-6, "{}", c[0]);
        assert!((c[0] + c[1] - 1.0).abs() < 1e-12);
    }

    /// Robertson (1966): A -> B (0.04), B + C -> A + C (1e4), 2B -> B + C (3e7). Reference values at
    /// t = 40 from Hairer & Wanner's test set.
    #[test]
    fn robertson_stiff_benchmark() {
        let r = |reactants: Vec<(usize, u32)>, products: Vec<(usize, u32)>, k| Reaction { reactants, products, k };
        let m = Mechanism { species: 3, reactions: vec![
            r(vec![(0, 1)], vec![(1, 1)], 0.04),
            r(vec![(1, 1), (2, 1)], vec![(0, 1), (2, 1)], 1e4),
            r(vec![(1, 2)], vec![(1, 1), (2, 1)], 3e7),
        ] };
        let c = m.integrate(&[1.0, 0.0, 0.0], 40.0, Tolerance { rtol: 1e-8, atol: 1e-14 }).unwrap();
        assert!(rel(c[0], 0.715_827_068_719_394) < 1e-5, "y1 {}", c[0]);
        assert!(rel(c[1], 9.185_534_764_557_522e-6) < 1e-4, "y2 {}", c[1]);
        assert!(rel(c[2], 0.284_163_745_744_570_1) < 1e-5, "y3 {}", c[2]);
        assert!((c.iter().sum::<Decimal>() - 1.0).abs() < 1e-12, "mass is conserved");
    }

    #[test]
    fn reversible_reaction_reaches_equilibrium_constant() {
        let m = Mechanism { species: 2, reactions: vec![
            Reaction { reactants: vec![(0, 1)], products: vec![(1, 1)], k: 3.0 },
            Reaction { reactants: vec![(1, 1)], products: vec![(0, 1)], k: 1.0 },
        ] };
        let c = m.integrate(&[1.0, 0.0], 20.0, Tolerance::default()).unwrap();
        assert!(rel(c[1] / c[0], 3.0) < 1e-5, "K = kf / kb");
    }

    /// Verification: fixed-step ROS2 error must fall 4x per halved step.
    #[test]
    fn ros2_converges_at_second_order() {
        let f = |y: &[Decimal], out: &mut [Decimal]| out[0] = -y[0] * y[0];
        let jac = |y: &[Decimal]| vec![vec![-2.0 * y[0]]];
        let err = |steps: usize| {
            let mut y = vec![1.0];
            for _ in 0..steps { y = ros2_step(&f, &jac, &y, 1.0 / steps as Decimal).unwrap().0; }
            (y[0] - 0.5).abs() // y' = -y^2, y(0) = 1 -> y(1) = 1/2
        };
        let (e1, e2, e3) = (err(20), err(40), err(80));
        for ratio in [e1 / e2, e2 / e3] { assert!((3.7..4.3).contains(&ratio), "ratio {ratio} ({e1:e} {e2:e} {e3:e})"); }
    }

    #[test]
    fn arrhenius_follows_its_formula() {
        let (a, ea) = (1e13, 1e5);
        let ratio = arrhenius(a, ea, 310.0) / arrhenius(a, ea, 300.0);
        assert!(rel(ratio, (ea / GAS_CONSTANT * (1.0 / 300.0 - 1.0 / 310.0)).exp()) < 1e-12);
    }

    #[test]
    fn invalid_mechanisms_are_rejected() {
        let m = Mechanism { species: 1, reactions: vec![Reaction { reactants: vec![(3, 1)], products: vec![], k: 1.0 }] };
        assert!(matches!(m.integrate(&[1.0], 1.0, Tolerance::default()), Err(KineticsError::Invalid(_))));
        let m = Mechanism { species: 1, reactions: vec![Reaction { reactants: vec![(0, 1)], products: vec![], k: -1.0 }] };
        assert!(matches!(m.integrate(&[1.0], 1.0, Tolerance::default()), Err(KineticsError::Invalid(_))));
    }
}

#[cfg(test)]
mod cantera_validation {
    //! PRD §6.8 validation: the same mechanisms integrated by Cantera 3.2 (CVODES, rtol 1e-12), from
    //! `tests/fixtures/cantera` (regenerate with `generate.py`).
    use super::*;

    fn fixture(text: &str) -> Vec<Vec<Decimal>> {
        text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| l.split_whitespace().map(|v| v.parse().unwrap()).collect()).collect()
    }
    fn r(reactants: Vec<(usize, u32)>, products: Vec<(usize, u32)>, k: Decimal) -> Reaction { Reaction { reactants, products, k } }

    /// Integrate segment by segment (the system is autonomous) and return the worst error relative to
    /// each value, with an absolute floor of 1e-12 kmol/m^3.
    fn worst(m: &Mechanism, c0: Vec<Decimal>, reference: &[Vec<Decimal>]) -> Decimal {
        let tol = Tolerance { rtol: 1e-10, atol: 1e-16 };
        let (mut c, mut t, mut worst) = (c0, 0.0, 0.0_f64);
        for row in reference {
            let (ours, est) = m.integrate_with_error(&c, row[0] - t, tol).unwrap();
            assert!(est.is_finite());
            for (a, b) in ours.iter().zip(&row[1..]) { worst = worst.max((a - b).abs() / (b.abs() + 1e-12)); }
            c = ours;
            t = row[0];
        }
        worst
    }

    #[test]
    fn robertson_matches_cantera() {
        let m = Mechanism { species: 3, reactions: vec![
            r(vec![(0, 1)], vec![(1, 1)], 0.04),
            r(vec![(1, 1), (2, 1)], vec![(0, 1), (2, 1)], 1e4),
            r(vec![(1, 2)], vec![(1, 1), (2, 1)], 3e7),
        ] };
        let w = worst(&m, vec![1.0, 0.0, 0.0], &fixture(include_str!("../tests/fixtures/cantera/robertson.txt")));
        assert!(w < 1e-5, "worst relative difference {w:e}");
    }

    #[test]
    fn reversible_network_matches_cantera() {
        // P + Q <=> R (2.0 / 0.5), R -> S (0.3), 2S -> T (1.5)
        let m = Mechanism { species: 5, reactions: vec![
            r(vec![(0, 1), (1, 1)], vec![(2, 1)], 2.0),
            r(vec![(2, 1)], vec![(0, 1), (1, 1)], 0.5),
            r(vec![(2, 1)], vec![(3, 1)], 0.3),
            r(vec![(3, 2)], vec![(4, 1)], 1.5),
        ] };
        let w = worst(&m, vec![1.0, 0.6, 0.0, 0.0, 0.0], &fixture(include_str!("../tests/fixtures/cantera/network.txt")));
        assert!(w < 1e-6, "worst relative difference {w:e}");
    }
}
