//! Electromagnetism (static fields): Coulomb's law for point charges, Biot-Savart for straight
//! current segments, and field lines traced with fourth-order Runge-Kutta.
//! Limits: electrostatics and magnetostatics in vacuum; no induction, radiation or materials.

use crate::{Decimal, Vec3};
use std::f64::consts::PI;

/// Vacuum permittivity, F/m (CODATA 2018).
pub const EPSILON_0: Decimal = 8.854_187_812_8e-12;
/// Vacuum permeability, H/m.
pub const MU_0: Decimal = 1.256_637_062_12e-6;
/// Coulomb constant 1 / (4 pi epsilon_0).
pub const K_E: Decimal = 1.0 / (4.0 * PI * EPSILON_0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointCharge { pub position: Vec3, pub charge: Decimal }

/// Straight wire from `a` to `b` carrying `current` amps in the a -> b direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurrentSegment { pub a: Vec3, pub b: Vec3, pub current: Decimal }

/// Electric field (V/m) at `p`. Zero contribution from a charge exactly at `p`.
pub fn electric_field(charges: &[PointCharge], p: Vec3) -> Vec3 {
    charges.iter().fold(Vec3::ZERO, |e, c| {
        let r = p - c.position;
        let d = r.length();
        if d < 1e-15 { e } else { e + r * (K_E * c.charge / (d * d * d)) }
    })
}

/// Electric potential (V) at `p`.
pub fn potential(charges: &[PointCharge], p: Vec3) -> Decimal {
    charges.iter().map(|c| { let d = (p - c.position).length(); if d < 1e-15 { 0.0 } else { K_E * c.charge / d } }).sum()
}

/// Magnetic field (T) at `p` from straight current segments (exact finite-segment Biot-Savart).
pub fn magnetic_field(segments: &[CurrentSegment], p: Vec3) -> Vec3 {
    segments.iter().fold(Vec3::ZERO, |bsum, s| {
        let (r1, r2) = (p - s.a, p - s.b);
        let c = r1.cross(r2);
        let c2 = c.dot(c);
        let (l1, l2) = (r1.length(), r2.length());
        if c2 < 1e-30 || l1 < 1e-15 || l2 < 1e-15 { return bsum; } // on the wire's line
        bsum + c * (MU_0 * s.current / (4.0 * PI) * (s.b - s.a).dot(r1 * (1.0 / l1) - r2 * (1.0 / l2)) / c2)
    })
}

/// Follow a field line from `start` in steps of length `ds` (negative ds goes against the field),
/// stopping after `max_steps`, where the field vanishes, or when `stop(point)` is true.
pub fn trace_field_line(field: impl Fn(Vec3) -> Vec3, start: Vec3, ds: Decimal, max_steps: usize, stop: impl Fn(Vec3) -> bool) -> Vec<Vec3> {
    let dir = |p: Vec3| { let f = field(p); let l = f.length(); if l < 1e-300 { None } else { Some(f * (1.0 / l)) } };
    let mut line = vec![start];
    let mut p = start;
    for _ in 0..max_steps {
        let Some(k1) = dir(p) else { break };
        let Some(k2) = dir(p + k1 * (ds / 2.0)) else { break };
        let Some(k3) = dir(p + k2 * (ds / 2.0)) else { break };
        let Some(k4) = dir(p + k3 * ds) else { break };
        p = p + (k1 + k2 * 2.0 + k3 * 2.0 + k4) * (ds / 6.0);
        line.push(p);
        if stop(p) { break; }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(a: Decimal, b: Decimal) -> Decimal { ((a - b) / b).abs() }

    #[test]
    fn point_charge_field_and_potential() {
        let q = [PointCharge { position: Vec3::ZERO, charge: 1e-9 }];
        let p = Vec3::new(0.0, 2.0, 0.0);
        assert!(rel(electric_field(&q, p).y, K_E * 1e-9 / 4.0) < 1e-12);
        assert!(rel(potential(&q, p), K_E * 1e-9 / 2.0) < 1e-12);
        assert!(rel(K_E, 8.987_551_79e9) < 1e-9);
    }

    #[test]
    fn dipole_far_field_on_axis() {
        let (q, d) = (1e-9, 1e-3);
        let charges = [PointCharge { position: Vec3::new(0.0, 0.0, d / 2.0), charge: q }, PointCharge { position: Vec3::new(0.0, 0.0, -d / 2.0), charge: -q }];
        let z = 1.0;
        assert!(rel(electric_field(&charges, Vec3::new(0.0, 0.0, z)).z, 2.0 * K_E * q * d / (z * z * z)) < 1e-5);
    }

    #[test]
    fn long_straight_wire_gives_mu0_i_over_2_pi_d() {
        let wire = [CurrentSegment { a: Vec3::new(0.0, 0.0, -1e4), b: Vec3::new(0.0, 0.0, 1e4), current: 2.0 }];
        let b = magnetic_field(&wire, Vec3::new(0.1, 0.0, 0.0));
        assert!(rel(b.y, MU_0 * 2.0 / (2.0 * PI * 0.1)) < 1e-6, "{b:?}");
        assert!(b.x.abs() < 1e-15 && b.z.abs() < 1e-15, "field circles the wire");
    }

    #[test]
    fn dipole_field_line_runs_from_plus_to_minus() {
        let charges = [PointCharge { position: Vec3::new(-1.0, 0.0, 0.0), charge: 1.0 }, PointCharge { position: Vec3::new(1.0, 0.0, 0.0), charge: -1.0 }];
        let neg = charges[1].position;
        let line = trace_field_line(|p| electric_field(&charges, p), Vec3::new(-0.9, 0.05, 0.0), 0.01, 10_000, |p| (p - neg).length() < 0.05);
        assert!((*line.last().unwrap() - neg).length() < 0.05, "ended at {:?}", line.last());
    }
}
