//! Waves: the 1D wave equation u_tt = c^2 u_xx on a string with fixed ends, by the leapfrog
//! finite-difference scheme (second order in space and time), plus two-source interference.
//!
//! Error estimate (`enable_error_estimate`): a coarse companion string (every other point, twice the
//! time step) runs alongside; the scheme is second order in dx and dt together, so
//! (fine - coarse) / 3 estimates the fine solution's error (Richardson extrapolation).
//!
//! Limits: linear waves, uniform speed, fixed (u = 0) ends; stable only for c dt / dx <= 1 (checked).

use crate::{Decimal, Vec3};

#[derive(Clone, Debug)]
pub struct WaveString {
    pub speed: Decimal,
    /// Displacement at each interior point (ends are fixed at 0).
    u: Vec<Decimal>,
    u_prev: Vec<Decimal>,
    length: Decimal,
    dx: Decimal,
    started: bool,
    /// Coarse companion for the error estimate, and fine steps taken since `pluck`.
    coarse: Option<Box<WaveString>>,
    steps: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum WaveError { Unstable { courant: Decimal } }

impl WaveString {
    /// `n` interior points on a string of `length`.
    pub fn new(length: Decimal, n: usize, speed: Decimal) -> Self {
        assert!(length > 0.0 && n >= 2 && speed > 0.0, "invalid string");
        let dx = length / (n + 1) as Decimal;
        Self { speed, u: vec![0.0; n], u_prev: vec![0.0; n], length, dx, started: false, coarse: None, steps: 0 }
    }

    /// Run a coarse companion so `error_estimate` works. Needs an odd number of points (so every other
    /// point lines up); call before `pluck`.
    pub fn enable_error_estimate(&mut self) {
        let n = self.u.len();
        assert!(!n.is_multiple_of(2) && n >= 5, "error estimate needs an odd number of points (>= 5), got {n}");
        self.coarse = Some(Box::new(WaveString::new(self.length, (n - 1) / 2, self.speed)));
    }

    /// Estimated largest displacement error of the fine solution; available after an even number of steps.
    pub fn error_estimate(&self) -> Option<Decimal> {
        let c = self.coarse.as_ref()?;
        if !self.steps.is_multiple_of(2) { return None; }
        Some(c.u.iter().enumerate().map(|(j, v)| (self.u[2 * j + 1] - v).abs()).fold(0.0, Decimal::max) / 3.0)
    }
    pub fn x(&self, i: usize) -> Decimal { (i + 1) as Decimal * self.dx }
    pub fn length(&self) -> Decimal { self.length }
    pub fn displacement(&self) -> &[Decimal] { &self.u }

    /// Start from displacement f(x) at rest.
    pub fn pluck(&mut self, f: impl Fn(Decimal) -> Decimal) { self.pluck_with(&f); }

    fn pluck_with(&mut self, f: &dyn Fn(Decimal) -> Decimal) {
        self.u = (0..self.u.len()).map(|i| f(self.x(i))).collect();
        self.u_prev = self.u.clone();
        self.started = false;
        self.steps = 0;
        if let Some(c) = self.coarse.as_mut() { c.pluck_with(f); }
    }

    fn laplacian(&self, i: usize) -> Decimal {
        let left = if i > 0 { self.u[i - 1] } else { 0.0 };
        let right = self.u.get(i + 1).copied().unwrap_or(0.0);
        (left - 2.0 * self.u[i] + right) / (self.dx * self.dx)
    }

    pub fn step(&mut self, dt: Decimal) -> Result<(), WaveError> {
        let courant = self.speed * dt / self.dx;
        if courant > 1.0 { return Err(WaveError::Unstable { courant }); }
        let c2 = self.speed * self.speed * dt * dt;
        let next: Vec<Decimal> = (0..self.u.len()).map(|i| {
            // First step from rest: u(-dt) = u(+dt) gives u1 = u0 + 0.5 c^2 dt^2 u_xx.
            if self.started { 2.0 * self.u[i] - self.u_prev[i] + c2 * self.laplacian(i) } else { self.u[i] + 0.5 * c2 * self.laplacian(i) }
        }).collect();
        self.u_prev = std::mem::replace(&mut self.u, next);
        self.started = true;
        self.steps += 1;
        if self.steps.is_multiple_of(2) && let Some(c) = self.coarse.as_mut() { c.step(2.0 * dt)?; }
        Ok(())
    }
}

/// Time-averaged intensity at `p` from two equal, in-phase point sources (amplitude falls as 1/r).
pub fn two_source_intensity(p: Vec3, s1: Vec3, s2: Vec3, wavelength: Decimal) -> Decimal {
    let k = std::f64::consts::TAU / wavelength;
    let (r1, r2) = ((p - s1).length(), (p - s2).length());
    let (a1, a2) = (1.0 / r1, 1.0 / r2);
    a1 * a1 + a2 * a2 + 2.0 * a1 * a2 * (k * (r1 - r2)).cos()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn mode_error(n_points: usize, courant: Decimal) -> Decimal {
        let (l, c, mode) = (1.0, 2.0, 3.0);
        let mut s = WaveString::new(l, n_points, c);
        s.pluck(|x| (mode * PI * x / l).sin());
        let dt = courant * s.dx / c;
        let t_end = 0.4;
        let steps = (t_end / dt).round() as usize;
        for _ in 0..steps { s.step(dt).unwrap(); }
        let t = steps as Decimal * dt;
        (0..n_points).map(|i| (s.displacement()[i] - (mode * PI * s.x(i) / l).sin() * (mode * PI * c * t / l).cos()).abs()).fold(0.0, Decimal::max)
    }

    #[test]
    fn standing_wave_matches_exact_solution() {
        assert!(mode_error(199, 0.5) < 1e-3);
    }

    /// Verification: halving dx (and dt with it) cuts the error 4x.
    #[test]
    fn leapfrog_converges_at_second_order() {
        let (e1, e2, e3) = (mode_error(49, 0.5), mode_error(99, 0.5), mode_error(199, 0.5));
        for ratio in [e1 / e2, e2 / e3] { assert!((3.6..4.4).contains(&ratio), "ratio {ratio} ({e1:e} {e2:e} {e3:e})"); }
    }

    /// The Richardson estimate must track the true error and fall 4x when the grid is refined.
    #[test]
    fn error_estimate_tracks_the_true_error() {
        let run = |n: usize| {
            let (l, c, mode) = (1.0, 2.0, 3.0);
            let mut s = WaveString::new(l, n, c);
            s.enable_error_estimate();
            s.pluck(|x| (mode * PI * x / l).sin());
            let dt = 0.5 * s.dx / c;
            let steps = 2 * ((0.4 / dt) / 2.0).round() as usize;
            for _ in 0..steps { s.step(dt).unwrap(); }
            let t = steps as Decimal * dt;
            let truth = (0..n).map(|i| (s.displacement()[i] - (mode * PI * s.x(i) / l).sin() * (mode * PI * c * t / l).cos()).abs()).fold(0.0, Decimal::max);
            (s.error_estimate().unwrap(), truth)
        };
        for n in [99, 199] {
            let (est, truth) = run(n);
            assert!(est > 0.5 * truth && est < 2.0 * truth, "n={n}: estimate {est:e} vs true {truth:e}");
        }
        assert!(run(99).0 / run(199).0 > 3.5);
    }

    #[test]
    fn unstable_time_step_is_refused() {
        let mut s = WaveString::new(1.0, 99, 1.0);
        assert!(matches!(s.step(0.02), Err(WaveError::Unstable { .. })));
    }

    #[test]
    fn interference_maxima_follow_d_sin_theta_equals_m_lambda() {
        let (d, lambda, screen) = (1e-3, 5e-7, 10.0);
        let (s1, s2) = (Vec3::new(0.0, d / 2.0, 0.0), Vec3::new(0.0, -d / 2.0, 0.0));
        for m in 0..4 {
            let theta = (m as Decimal * lambda / d).asin();
            let y = screen * theta.tan();
            let at = |y: Decimal| two_source_intensity(Vec3::new(screen, y, 0.0), s1, s2, lambda);
            let dy = lambda * screen / d / 50.0;
            assert!(at(y) > at(y + dy) && at(y) > at(y - dy), "bright fringe {m} at y = {y}");
        }
    }
}
