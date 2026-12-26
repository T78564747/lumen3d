//! Plasma preview: charged particles in electric and magnetic fields, pushed with the Boris method
//! (Boris 1970), the standard particle pusher of particle-in-cell codes. It conserves speed exactly in
//! a pure magnetic field.
//! Limits: non-relativistic; fields are given, so particles do not create fields or interact. That is
//! single-particle motion, not a collective plasma (PRD §6.8: collective plasma needs a PIC backend).

use crate::{Decimal, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChargedParticle { pub position: Vec3, pub velocity: Vec3, pub charge: Decimal, pub mass: Decimal }

impl ChargedParticle {
    /// One Boris step with the fields `e` (V/m) and `b` (T) at the particle.
    pub fn boris_step(&mut self, e: Vec3, b: Vec3, dt: Decimal) {
        let h = self.charge / self.mass * dt / 2.0;
        let v_minus = self.velocity + e * h;
        let t = b * h;
        let s = t * (2.0 / (1.0 + t.dot(t)));
        let v_prime = v_minus + v_minus.cross(t);
        let v_plus = v_minus + v_prime.cross(s);
        self.velocity = v_plus + e * h;
        self.position = self.position + self.velocity * dt;
    }

    /// One step as two half steps, returning an error estimate on position (difference from a full step, / 3).
    pub fn boris_step_with_error(&mut self, e: Vec3, b: Vec3, dt: Decimal) -> Decimal {
        let mut full = *self;
        full.boris_step(e, b, dt);
        self.boris_step(e, b, dt / 2.0);
        self.boris_step(e, b, dt / 2.0);
        (self.position - full.position).length() / 3.0
    }

    /// Advance `steps` steps in fields given as a function of position: `fields(x) -> (E, B)`.
    pub fn push(&mut self, fields: impl Fn(Vec3) -> (Vec3, Vec3), dt: Decimal, steps: usize) {
        for _ in 0..steps {
            let (e, b) = fields(self.position);
            self.boris_step(e, b, dt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn cyclotron_orbit_radius_period_and_speed() {
        let (q, m, b, v) = (1.0, 1.0, 2.0, 3.0);
        let radius = m * v / (q * b);
        let period = TAU * m / (q * b);
        let mut p = ChargedParticle { position: Vec3::ZERO, velocity: Vec3::new(v, 0.0, 0.0), charge: q, mass: m };
        let centre = Vec3::new(0.0, -radius, 0.0); // positive charge, B along +z: clockwise seen from +z
        let steps = 2000;
        for _ in 0..steps {
            p.boris_step(Vec3::ZERO, Vec3::new(0.0, 0.0, b), period / steps as Decimal);
            assert!(((p.velocity.length() - v) / v).abs() < 1e-12, "speed conserved exactly");
        }
        assert!(((p.position - centre).length() - radius).abs() < 1e-3 * radius, "stays on the circle");
        assert!(p.position.length() < 1e-3 * radius, "back to the start after one period: {:?}", p.position);
    }

    #[test]
    fn e_cross_b_drift_velocity() {
        let (e, b) = (Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 2.0));
        let drift = e.cross(b) * (1.0 / b.dot(b)); // (0.5, 0, 0)
        let mut p = ChargedParticle { position: Vec3::ZERO, velocity: Vec3::ZERO, charge: 1.0, mass: 1.0 };
        let period = TAU / 2.0;
        let (steps_per_orbit, orbits) = (1000, 20);
        p.push(|_| (e, b), period / steps_per_orbit as Decimal, steps_per_orbit * orbits);
        let mean = p.position * (1.0 / (period * orbits as Decimal));
        assert!((mean - drift).length() < 1e-3, "mean velocity {mean:?} vs drift {drift:?}");
    }

    #[test]
    fn error_estimate_is_positive_and_shrinks_with_dt() {
        let start = ChargedParticle { position: Vec3::ZERO, velocity: Vec3::new(1.0, 0.0, 0.0), charge: 1.0, mass: 1.0 };
        let b = Vec3::new(0.0, 0.0, 1.0);
        let (mut p1, mut p2) = (start, start);
        let (e1, e2) = (p1.boris_step_with_error(Vec3::ZERO, b, 0.1), p2.boris_step_with_error(Vec3::ZERO, b, 0.05));
        assert!(e1 > 0.0 && e2 < e1 / 3.0, "{e1:e} then {e2:e}");
    }

    #[test]
    fn uniform_electric_field_accelerates_linearly() {
        let mut p = ChargedParticle { position: Vec3::ZERO, velocity: Vec3::ZERO, charge: 2.0, mass: 4.0 };
        p.push(|_| (Vec3::new(3.0, 0.0, 0.0), Vec3::ZERO), 0.01, 100);
        assert!((p.velocity.x - 2.0 * 3.0 / 4.0 * 1.0).abs() < 1e-12, "v = qE t / m");
    }
}
