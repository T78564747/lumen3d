//! Quantum: exact state-vector simulation of qubits, and the 1D time-dependent Schrödinger equation.
//! Sources: Nielsen & Chuang, "Quantum Computation and Quantum Information" (gates, measurement);
//! Crank & Nicolson (1947) and Goldberg, Schey & Schwartz, Am. J. Phys. 35 (1967) (wave packets).
//!
//! Limits: at most `MAX_QUBITS` (PRD §6.8: 2^20 amplitudes = 16 MB); no noise or decoherence;
//! Schrödinger is 1D, non-relativistic, with hard walls (psi = 0) at both ends of the grid.

use crate::linalg::Singular;
use crate::{Decimal, Rng};
use std::ops::{Add, Div, Mul, Sub};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Complex { pub re: Decimal, pub im: Decimal }

impl Complex {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };
    pub const ONE: Self = Self { re: 1.0, im: 0.0 };
    pub const I: Self = Self { re: 0.0, im: 1.0 };
    pub const fn new(re: Decimal, im: Decimal) -> Self { Self { re, im } }
    /// r * e^(i theta)
    pub fn from_polar(r: Decimal, theta: Decimal) -> Self { Self::new(r * theta.cos(), r * theta.sin()) }
    pub fn conj(self) -> Self { Self::new(self.re, -self.im) }
    pub fn norm_sqr(self) -> Decimal { self.re * self.re + self.im * self.im }
    pub fn arg(self) -> Decimal { self.im.atan2(self.re) }
}

impl Add for Complex { type Output = Self; fn add(self, o: Self) -> Self { Self::new(self.re + o.re, self.im + o.im) } }
impl Sub for Complex { type Output = Self; fn sub(self, o: Self) -> Self { Self::new(self.re - o.re, self.im - o.im) } }
impl Mul for Complex {
    type Output = Self;
    fn mul(self, o: Self) -> Self { Self::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re) }
}
impl Mul<Decimal> for Complex { type Output = Self; fn mul(self, s: Decimal) -> Self { Self::new(self.re * s, self.im * s) } }
impl Div for Complex {
    type Output = Self;
    fn div(self, o: Self) -> Self { (self * o.conj()) * (1.0 / o.norm_sqr()) }
}

/// A one-qubit gate: a 2x2 unitary matrix.
pub type Gate = [[Complex; 2]; 2];

pub mod gates {
    use super::{Complex, Gate};
    use crate::Decimal;
    const O: Complex = Complex::ZERO;
    const L: Complex = Complex::ONE;
    pub fn x() -> Gate { [[O, L], [L, O]] }
    pub fn y() -> Gate { [[O, Complex::new(0.0, -1.0)], [Complex::I, O]] }
    pub fn z() -> Gate { [[L, O], [O, Complex::new(-1.0, 0.0)]] }
    pub fn h() -> Gate { let s = std::f64::consts::FRAC_1_SQRT_2; [[L * s, L * s], [L * s, L * -s]] }
    pub fn phase(theta: Decimal) -> Gate { [[L, O], [O, Complex::from_polar(1.0, theta)]] }
    pub fn s() -> Gate { phase(std::f64::consts::FRAC_PI_2) }
    pub fn t() -> Gate { phase(std::f64::consts::FRAC_PI_4) }
    pub fn rx(theta: Decimal) -> Gate {
        let (c, s) = ((theta / 2.0).cos(), (theta / 2.0).sin());
        [[L * c, Complex::new(0.0, -s)], [Complex::new(0.0, -s), L * c]]
    }
    pub fn ry(theta: Decimal) -> Gate {
        let (c, s) = ((theta / 2.0).cos(), (theta / 2.0).sin());
        [[L * c, L * -s], [L * s, L * c]]
    }
    pub fn rz(theta: Decimal) -> Gate { [[Complex::from_polar(1.0, -theta / 2.0), O], [O, Complex::from_polar(1.0, theta / 2.0)]] }
}

/// PRD §6.8 limit: 2^20 amplitudes x 16 bytes = 16 MB.
pub const MAX_QUBITS: usize = 20;

/// n qubits; qubit q is bit q of the basis-state index (qubit 0 = least significant bit).
#[derive(Clone, Debug, PartialEq)]
pub struct QubitRegister { n: usize, amps: Vec<Complex> }

impl QubitRegister {
    /// All qubits in |0>.
    pub fn new(n: usize) -> Self {
        assert!((1..=MAX_QUBITS).contains(&n), "qubit count must be 1..={MAX_QUBITS}, got {n}");
        let mut amps = vec![Complex::ZERO; 1 << n];
        amps[0] = Complex::ONE;
        Self { n, amps }
    }
    pub fn qubits(&self) -> usize { self.n }
    pub fn amplitude(&self, basis: usize) -> Complex { self.amps[basis] }

    pub fn apply(&mut self, g: Gate, target: usize) { self.apply_masked(g, target, 0); }

    /// Apply `g` to `target` only where `control` is 1.
    pub fn apply_controlled(&mut self, g: Gate, control: usize, target: usize) {
        assert_ne!(control, target, "control and target must differ");
        assert!(control < self.n, "qubit {control} out of range");
        self.apply_masked(g, target, 1 << control);
    }

    pub fn cnot(&mut self, control: usize, target: usize) { self.apply_controlled(gates::x(), control, target); }

    fn apply_masked(&mut self, g: Gate, target: usize, control_mask: usize) {
        assert!(target < self.n, "qubit {target} out of range");
        let bit = 1 << target;
        for i in 0..self.amps.len() {
            if i & bit != 0 || i & control_mask != control_mask { continue; }
            let (a0, a1) = (self.amps[i], self.amps[i | bit]);
            self.amps[i] = g[0][0] * a0 + g[0][1] * a1;
            self.amps[i | bit] = g[1][0] * a0 + g[1][1] * a1;
        }
    }

    /// Probability of each basis state (Born rule).
    pub fn probabilities(&self) -> Vec<Decimal> { self.amps.iter().map(|a| a.norm_sqr()).collect() }

    pub fn probability_one(&self, qubit: usize) -> Decimal {
        self.amps.iter().enumerate().filter(|(i, _)| i & (1 << qubit) != 0).map(|(_, a)| a.norm_sqr()).sum()
    }

    /// Measure one qubit: returns the result and collapses the state.
    pub fn measure(&mut self, qubit: usize, rng: &mut Rng) -> bool {
        let p1 = self.probability_one(qubit);
        let one = rng.uniform() < p1;
        let keep = if one { p1 } else { 1.0 - p1 };
        let scale = 1.0 / keep.sqrt();
        for (i, a) in self.amps.iter_mut().enumerate() {
            *a = if (i & (1 << qubit) != 0) == one { *a * scale } else { Complex::ZERO };
        }
        one
    }

    pub fn norm(&self) -> Decimal { self.amps.iter().map(|a| a.norm_sqr()).sum::<Decimal>().sqrt() }
}

/// 1D time-dependent Schrödinger equation i hbar dpsi/dt = H psi, H = -hbar^2/(2m) d^2/dx^2 + V(x),
/// stepped by Crank-Nicolson (unitary, second order in time and space).
#[derive(Clone, Debug)]
pub struct Schrodinger1D {
    pub hbar: Decimal,
    pub mass: Decimal,
    /// V at each interior grid point.
    pub potential: Vec<Decimal>,
    psi: Vec<Complex>,
    x_min: Decimal,
    dx: Decimal,
}

impl Schrodinger1D {
    /// `n` interior points strictly between the walls at x_min and x_max.
    pub fn new(x_min: Decimal, x_max: Decimal, n: usize, hbar: Decimal, mass: Decimal) -> Self {
        assert!(n >= 3 && x_max > x_min && hbar > 0.0 && mass > 0.0, "invalid grid or constants");
        let dx = (x_max - x_min) / (n + 1) as Decimal;
        Self { hbar, mass, potential: vec![0.0; n], psi: vec![Complex::ZERO; n], x_min, dx }
    }

    pub fn x(&self, i: usize) -> Decimal { self.x_min + (i + 1) as Decimal * self.dx }
    pub fn psi(&self) -> &[Complex] { &self.psi }

    /// Set psi from a function of x, then normalise.
    pub fn set_psi(&mut self, f: impl Fn(Decimal) -> Complex) {
        self.psi = (0..self.psi.len()).map(|i| f(self.x(i))).collect();
        let n = self.norm().sqrt();
        for p in &mut self.psi { *p = *p * (1.0 / n); }
    }

    /// Integral of |psi|^2 (1 when normalised; CN keeps it to round-off).
    pub fn norm(&self) -> Decimal { self.psi.iter().map(|p| p.norm_sqr()).sum::<Decimal>() * self.dx }

    fn kinetic(&self) -> Decimal { self.hbar * self.hbar / (2.0 * self.mass * self.dx * self.dx) }

    fn h_apply(&self, i: usize) -> Complex {
        let k = self.kinetic();
        let left = if i > 0 { self.psi[i - 1] } else { Complex::ZERO };
        let right = self.psi.get(i + 1).copied().unwrap_or(Complex::ZERO);
        self.psi[i] * (2.0 * k + self.potential[i]) - (left + right) * k
    }

    /// <psi|H|psi>
    pub fn energy(&self) -> Decimal {
        (0..self.psi.len()).map(|i| (self.psi[i].conj() * self.h_apply(i)).re).sum::<Decimal>() * self.dx / self.norm()
    }

    pub fn mean_position(&self) -> Decimal {
        (0..self.psi.len()).map(|i| self.x(i) * self.psi[i].norm_sqr()).sum::<Decimal>() * self.dx / self.norm()
    }

    /// Standard deviation of position.
    pub fn width(&self) -> Decimal {
        let m = self.mean_position();
        ((0..self.psi.len()).map(|i| (self.x(i) - m).powi(2) * self.psi[i].norm_sqr()).sum::<Decimal>() * self.dx / self.norm()).sqrt()
    }

    /// Step by dt as two dt/2 steps and return an error estimate (largest |psi| difference from a single
    /// dt step, / 3 since Crank-Nicolson is second order).
    pub fn step_with_error(&mut self, dt: Decimal) -> Result<Decimal, Singular> {
        let mut full = self.clone();
        full.step(dt)?;
        self.step(dt / 2.0)?;
        self.step(dt / 2.0)?;
        Ok(self.psi.iter().zip(&full.psi).map(|(a, b)| (*a - *b).norm_sqr().sqrt()).fold(0.0, Decimal::max) / 3.0)
    }

    /// (1 + i dt H / 2 hbar) psi_new = (1 - i dt H / 2 hbar) psi_old
    pub fn step(&mut self, dt: Decimal) -> Result<(), Singular> {
        let n = self.psi.len();
        let a = Complex::new(0.0, dt / (2.0 * self.hbar));
        let rhs: Vec<Complex> = (0..n).map(|i| self.psi[i] - a * self.h_apply(i)).collect();
        let k = self.kinetic();
        let off = a * -k;
        let diag: Vec<Complex> = self.potential.iter().map(|&v| Complex::ONE + a * (2.0 * k + v)).collect();
        self.psi = solve_tridiagonal_complex(off, &diag, rhs)?;
        Ok(())
    }
}

/// Thomas algorithm for a tridiagonal system with constant off-diagonals.
fn solve_tridiagonal_complex(off: Complex, diag: &[Complex], mut rhs: Vec<Complex>) -> Result<Vec<Complex>, Singular> {
    let n = rhs.len();
    let mut c = vec![Complex::ZERO; n];
    let mut beta = diag[0];
    if beta.norm_sqr() == 0.0 { return Err(Singular); }
    rhs[0] = rhs[0] / beta;
    for i in 1..n {
        c[i - 1] = off / beta;
        beta = diag[i] - off * c[i - 1];
        if beta.norm_sqr() == 0.0 { return Err(Singular); }
        rhs[i] = (rhs[i] - off * rhs[i - 1]) / beta;
    }
    for i in (0..n - 1).rev() { let next = rhs[i + 1]; rhs[i] = rhs[i] - c[i] * next; }
    Ok(rhs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn close(a: Decimal, b: Decimal, tol: Decimal) -> bool { (a - b).abs() < tol }

    #[test]
    fn hadamard_and_bell_state() {
        let mut q = QubitRegister::new(2);
        q.apply(gates::h(), 0);
        q.cnot(0, 1);
        let p = q.probabilities();
        assert!(close(p[0], 0.5, 1e-15) && close(p[3], 0.5, 1e-15) && p[1] == 0.0 && p[2] == 0.0);
    }

    #[test]
    fn ghz_state_of_three_qubits() {
        let mut q = QubitRegister::new(3);
        q.apply(gates::h(), 0);
        q.cnot(0, 1);
        q.cnot(1, 2);
        let p = q.probabilities();
        assert!(close(p[0], 0.5, 1e-15) && close(p[7], 0.5, 1e-15));
        assert!(close(p.iter().sum(), 1.0, 1e-15));
    }

    #[test]
    fn measuring_one_bell_qubit_fixes_the_other() {
        for seed in 0..20 {
            let mut q = QubitRegister::new(2);
            q.apply(gates::h(), 0);
            q.cnot(0, 1);
            let first = q.measure(0, &mut Rng::new(seed));
            assert!(close(q.probability_one(1), if first { 1.0 } else { 0.0 }, 1e-12));
            assert!(close(q.norm(), 1.0, 1e-12));
        }
    }

    #[test]
    fn rotation_gives_sin_squared_probability() {
        for theta in [0.3, 1.0, 2.5] {
            let mut q = QubitRegister::new(1);
            q.apply(gates::ry(theta), 0);
            assert!(close(q.probability_one(0), (theta / 2.0).sin().powi(2), 1e-14));
        }
    }

    #[test]
    fn gate_identities_and_norm() {
        let mut q = QubitRegister::new(4);
        let mut rng = Rng::new(7);
        for _ in 0..200 {
            let t = (rng.uniform() * 4.0) as usize;
            match (rng.uniform() * 6.0) as usize {
                0 => q.apply(gates::h(), t),
                1 => q.apply(gates::rx(rng.uniform() * 6.0), t),
                2 => q.apply(gates::rz(rng.uniform() * 6.0), t),
                3 => q.apply(gates::t(), t),
                4 => q.apply(gates::y(), t),
                _ => q.cnot(t, (t + 1) % 4),
            }
        }
        assert!(close(q.norm(), 1.0, 1e-12), "unitary gates keep the norm");
        let before = q.clone();
        for g in [gates::x(), gates::z(), gates::h()] { q.apply(g, 2); q.apply(g, 2); }
        for i in 0..16 { assert!((q.amplitude(i) - before.amplitude(i)).norm_sqr() < 1e-24, "X, Z, H are their own inverses"); }
    }

    #[test]
    #[should_panic(expected = "qubit count")]
    fn more_than_twenty_qubits_is_refused() { QubitRegister::new(21); }

    fn well_ground_state(n: usize) -> Schrodinger1D {
        let mut s = Schrodinger1D::new(0.0, 1.0, n, 1.0, 1.0);
        s.set_psi(|x| Complex::new((PI * x).sin(), 0.0));
        s
    }

    #[test]
    fn infinite_well_ground_state_energy_and_stationarity() {
        let mut s = well_ground_state(999);
        assert!(close(s.energy(), PI * PI / 2.0, 1e-4 * PI * PI / 2.0), "E1 = pi^2 hbar^2 / (2 m L^2)");
        let start: Vec<Decimal> = s.psi().iter().map(|p| p.norm_sqr()).collect();
        for _ in 0..500 { s.step(1e-3).unwrap(); }
        let max_change = s.psi().iter().zip(&start).map(|(p, q)| (p.norm_sqr() - q).abs()).fold(0.0, Decimal::max);
        assert!(max_change < 1e-9, "eigenstate density does not change: {max_change}");
        assert!(close(s.norm(), 1.0, 1e-12));
    }

    /// Verification: the sampled sine is an exact eigenvector of the discrete H, with eigenvalue
    /// E_d = (hbar^2 / (m dx^2)) (1 - cos(pi dx)); CN's phase error against E_d t must fall 4x per halved dt.
    #[test]
    fn crank_nicolson_phase_converges_at_second_order() {
        let n = 99;
        let dx = 1.0 / (n + 1) as Decimal;
        let e_d = (1.0 - (PI * dx).cos()) / (dx * dx);
        let t_end = 0.5;
        let phase_error = |steps: usize| {
            let mut s = well_ground_state(n);
            let start = s.psi().to_vec();
            for _ in 0..steps { s.step(t_end / steps as Decimal).unwrap(); }
            let overlap = start.iter().zip(s.psi()).fold(Complex::ZERO, |acc, (a, b)| acc + a.conj() * *b);
            let exact = Complex::from_polar(1.0, -e_d * t_end);
            (overlap / exact).arg().abs()
        };
        let (e1, e2, e3) = (phase_error(100), phase_error(200), phase_error(400));
        for ratio in [e1 / e2, e2 / e3] { assert!((3.9..4.1).contains(&ratio), "ratio {ratio} ({e1:e} {e2:e} {e3:e})"); }
    }

    #[test]
    fn step_error_estimate_tracks_the_true_error() {
        let n = 99;
        let dx = 1.0 / (n + 1) as Decimal;
        let e_d = (1.0 - (PI * dx).cos()) / (dx * dx);
        let mut s = well_ground_state(n);
        let start = s.psi().to_vec();
        let dt = 0.01;
        let est = s.step_with_error(dt).unwrap();
        let exact: Vec<Complex> = start.iter().map(|p| *p * Complex::from_polar(1.0, -e_d * dt)).collect();
        let truth = s.psi().iter().zip(&exact).map(|(a, b)| (*a - *b).norm_sqr().sqrt()).fold(0.0, Decimal::max);
        assert!(est > 0.2 * truth && est < 5.0 * truth, "estimate {est:e} vs true {truth:e}");
    }

    #[test]
    fn free_gaussian_packet_moves_and_spreads_as_predicted() {
        let (sigma0, k0) = (1.0, 2.0);
        let mut s = Schrodinger1D::new(-40.0, 60.0, 1999, 1.0, 1.0);
        s.set_psi(|x| Complex::from_polar((-(x * x) / (4.0 * sigma0 * sigma0)).exp(), k0 * x));
        assert!(close(s.width(), sigma0, 1e-6));
        let t = 5.0;
        for _ in 0..1000 { s.step(t / 1000.0).unwrap(); }
        let width = sigma0 * (1.0 + (t / (2.0 * sigma0 * sigma0)).powi(2)).sqrt();
        assert!(close(s.width(), width, 0.01 * width), "width {} vs {width}", s.width());
        assert!(close(s.mean_position(), k0 * t, 0.01 * k0 * t), "centre {} vs {}", s.mean_position(), k0 * t);
        assert!(close(s.norm(), 1.0, 1e-10));
    }
}
