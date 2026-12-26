//! Diffusion / heat equation in 1D, du/dt = D d^2u/dx^2, by Crank-Nicolson (unconditionally stable,
//! second order in time and space).
//! Limits: 1D, constant D, fixed-value (Dirichlet) ends.

use crate::linalg::solve_tridiagonal;
use crate::Decimal;

#[derive(Clone, Debug)]
pub struct Diffusion1D {
    pub diffusivity: Decimal,
    /// Values at interior points.
    u: Vec<Decimal>,
    x_min: Decimal,
    dx: Decimal,
    /// Fixed values at the two ends.
    pub boundary: (Decimal, Decimal),
}

impl Diffusion1D {
    pub fn new(x_min: Decimal, x_max: Decimal, n: usize, diffusivity: Decimal) -> Self {
        assert!(x_max > x_min && n >= 3 && diffusivity > 0.0, "invalid grid or diffusivity");
        Self { diffusivity, u: vec![0.0; n], x_min, dx: (x_max - x_min) / (n + 1) as Decimal, boundary: (0.0, 0.0) }
    }
    pub fn x(&self, i: usize) -> Decimal { self.x_min + (i + 1) as Decimal * self.dx }
    pub fn values(&self) -> &[Decimal] { &self.u }
    pub fn set(&mut self, f: impl Fn(Decimal) -> Decimal) { self.u = (0..self.u.len()).map(|i| f(self.x(i))).collect(); }
    /// Integral of u (total heat or mass).
    pub fn total(&self) -> Decimal { self.u.iter().sum::<Decimal>() * self.dx }

    /// Step by dt as two dt/2 steps and return an error estimate (largest difference from one dt step, / 3).
    pub fn step_with_error(&mut self, dt: Decimal) -> Decimal {
        let mut full = self.clone();
        full.step(dt);
        self.step(dt / 2.0);
        self.step(dt / 2.0);
        self.u.iter().zip(&full.u).map(|(a, b)| (a - b).abs()).fold(0.0, Decimal::max) / 3.0
    }

    pub fn step(&mut self, dt: Decimal) {
        let n = self.u.len();
        let r = self.diffusivity * dt / (2.0 * self.dx * self.dx);
        let (b0, b1) = self.boundary;
        let at = |i: isize| if i < 0 { b0 } else if i as usize >= n { b1 } else { self.u[i as usize] };
        let mut rhs: Vec<Decimal> = (0..n as isize).map(|i| r * at(i - 1) + (1.0 - 2.0 * r) * at(i) + r * at(i + 1)).collect();
        rhs[0] += r * b0;
        rhs[n - 1] += r * b1;
        solve_tridiagonal(&vec![-r; n], &vec![1.0 + 2.0 * r; n], &vec![-r; n], &mut rhs);
        self.u = rhs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    /// Exact solution for a Gaussian of unit mass that started as a point at time -t0.
    fn gaussian(x: Decimal, d: Decimal, t: Decimal) -> Decimal { (-(x * x) / (4.0 * d * t)).exp() / (4.0 * PI * d * t).sqrt() }

    fn run(n: usize, steps: usize) -> (Diffusion1D, Decimal) {
        let (d, t0, t_end) = (0.5, 0.1, 0.5);
        let mut s = Diffusion1D::new(-10.0, 10.0, n, d);
        s.set(|x| gaussian(x, d, t0));
        for _ in 0..steps { s.step(t_end / steps as Decimal); }
        let err = (0..n).map(|i| (s.values()[i] - gaussian(s.x(i), d, t0 + t_end)).abs()).fold(0.0, Decimal::max);
        (s, err)
    }

    #[test]
    fn gaussian_spreads_as_predicted_and_mass_is_conserved() {
        let (s, err) = run(999, 500);
        assert!(err < 1e-4, "max error {err}");
        assert!((s.total() - 1.0).abs() < 1e-6, "total {}", s.total());
    }

    /// Verification: halving dx and dt together cuts the error 4x.
    #[test]
    fn crank_nicolson_converges_at_second_order() {
        let (e1, e2, e3) = (run(199, 50).1, run(399, 100).1, run(799, 200).1);
        for ratio in [e1 / e2, e2 / e3] { assert!((3.6..4.4).contains(&ratio), "ratio {ratio} ({e1:e} {e2:e} {e3:e})"); }
    }

    #[test]
    fn step_error_estimates_are_small_and_shrink_with_dt() {
        let mk = || { let mut s = Diffusion1D::new(-10.0, 10.0, 399, 0.5); s.set(|x| gaussian(x, 0.5, 0.1)); s };
        let (e1, e2) = (mk().step_with_error(0.02), mk().step_with_error(0.01));
        assert!(e1 > 0.0 && e2 < e1 / 3.0, "{e1:e} then {e2:e}: local error falls about 8x per halving");
    }

    #[test]
    fn steady_state_between_two_temperatures_is_linear() {
        let mut s = Diffusion1D::new(0.0, 1.0, 49, 1.0);
        s.boundary = (100.0, 0.0);
        for _ in 0..2000 { s.step(0.01); }
        for i in 0..49 { assert!((s.values()[i] - 100.0 * (1.0 - s.x(i))).abs() < 1e-6); }
    }
}
