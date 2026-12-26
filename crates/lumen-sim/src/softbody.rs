//! Soft-body preview: position-based dynamics (Müller, Heidelberger, Hennix & Ratcliff, "Position Based
//! Dynamics", 2007): particles joined by distance constraints, for ropes, cloth and jelly.
//! Limits (why PRD §6.8 caps it at Simplified preview): stiffness depends on iteration count and time
//! step, not on a real material modulus; collisions only with a ground plane.

use crate::{Decimal, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Constraint { pub a: usize, pub b: usize, pub rest_length: Decimal }

#[derive(Clone, Debug)]
pub struct SoftBody {
    pub positions: Vec<Vec3>,
    pub velocities: Vec<Vec3>,
    /// 0 pins a particle in place.
    pub inverse_masses: Vec<Decimal>,
    pub constraints: Vec<Constraint>,
    /// 0..=1 fraction of each constraint error fixed per iteration.
    pub stiffness: Decimal,
    pub iterations: usize,
    pub gravity: Vec3,
    /// Velocity damping per second, applied like rigid-body damping: v / (1 + damping * dt).
    pub damping: Decimal,
    pub ground_y: Option<Decimal>,
}

impl SoftBody {
    fn from_points(positions: Vec<Vec3>, particle_mass: Decimal, constraints: Vec<Constraint>) -> Self {
        assert!(particle_mass > 0.0, "particle mass must be positive");
        let n = positions.len();
        Self { positions, velocities: vec![Vec3::ZERO; n], inverse_masses: vec![1.0 / particle_mass; n], constraints,
            stiffness: 1.0, iterations: 20, gravity: Vec3::new(0.0, -9.81, 0.0), damping: 0.0, ground_y: None }
    }

    /// A rope of `segments` links from `start` to `end`.
    pub fn rope(start: Vec3, end: Vec3, segments: usize, total_mass: Decimal) -> Self {
        assert!(segments >= 1, "a rope needs at least one segment");
        let pts: Vec<Vec3> = (0..=segments).map(|i| start + (end - start) * (i as Decimal / segments as Decimal)).collect();
        let rest = (end - start).length() / segments as Decimal;
        let cons = (0..segments).map(|i| Constraint { a: i, b: i + 1, rest_length: rest }).collect();
        Self::from_points(pts, total_mass / (segments + 1) as Decimal, cons)
    }

    /// A cloth sheet in the x-z plane at height `origin.y`, `nx` x `nz` particles, with structural and shear links.
    pub fn cloth(origin: Vec3, width: Decimal, depth: Decimal, nx: usize, nz: usize, total_mass: Decimal) -> Self {
        assert!(nx >= 2 && nz >= 2, "cloth needs at least 2x2 particles");
        let id = |i: usize, k: usize| k * nx + i;
        let pts: Vec<Vec3> = (0..nz).flat_map(|k| (0..nx).map(move |i| (i, k)))
            .map(|(i, k)| origin + Vec3::new(width * i as Decimal / (nx - 1) as Decimal, 0.0, depth * k as Decimal / (nz - 1) as Decimal)).collect();
        let mut cons = Vec::new();
        let mut link = |a: usize, b: usize| cons.push(Constraint { a, b, rest_length: (pts[a] - pts[b]).length() });
        for k in 0..nz {
            for i in 0..nx {
                if i + 1 < nx { link(id(i, k), id(i + 1, k)); }
                if k + 1 < nz { link(id(i, k), id(i, k + 1)); }
                if i + 1 < nx && k + 1 < nz { link(id(i, k), id(i + 1, k + 1)); link(id(i + 1, k), id(i, k + 1)); }
            }
        }
        Self::from_points(pts, total_mass / (nx * nz) as Decimal, cons)
    }

    pub fn pin(&mut self, i: usize) { self.inverse_masses[i] = 0.0; }

    pub fn step(&mut self, dt: Decimal) {
        let old = self.positions.clone();
        let mut p: Vec<Vec3> = (0..old.len()).map(|i| {
            if self.inverse_masses[i] > 0.0 { self.velocities[i] = (self.velocities[i] + self.gravity * dt) * (1.0 / (1.0 + self.damping * dt)); }
            old[i] + self.velocities[i] * dt
        }).collect();
        for _ in 0..self.iterations {
            for c in &self.constraints {
                let (wa, wb) = (self.inverse_masses[c.a], self.inverse_masses[c.b]);
                let d = p[c.b] - p[c.a];
                let len = d.length();
                if wa + wb == 0.0 || len < 1e-12 { continue; }
                let corr = d * (self.stiffness * (len - c.rest_length) / ((wa + wb) * len));
                p[c.a] = p[c.a] + corr * wa;
                p[c.b] = p[c.b] - corr * wb;
            }
            if let Some(g) = self.ground_y {
                for q in &mut p { q.y = q.y.max(g); }
            }
        }
        for i in 0..p.len() { self.velocities[i] = (p[i] - old[i]) * (1.0 / dt); }
        self.positions = p;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hanging_rope_keeps_its_length_and_hangs_straight_down() {
        let mut r = SoftBody::rope(Vec3::new(0.0, 5.0, 0.0), Vec3::new(2.0, 5.0, 0.0), 20, 1.0);
        r.pin(0);
        r.iterations = 50;
        r.damping = 2.0; // starts horizontal and swings like a pendulum; damping lets it settle
        for _ in 0..2400 { r.step(1.0 / 240.0); }
        for c in &r.constraints {
            let len = (r.positions[c.b] - r.positions[c.a]).length();
            assert!((len - c.rest_length).abs() < 0.01 * c.rest_length, "link {len} vs {}", c.rest_length);
        }
        let bottom = r.positions.last().unwrap();
        assert!((bottom.y - 3.0).abs() < 0.05 && bottom.x.abs() < 0.05, "hangs 2 m below the pin: {bottom:?}");
    }

    #[test]
    fn falling_cloth_stops_on_the_ground_and_stays_finite() {
        let mut c = SoftBody::cloth(Vec3::new(0.0, 1.0, 0.0), 1.0, 1.0, 10, 10, 0.5);
        c.ground_y = Some(0.0);
        for _ in 0..600 { c.step(1.0 / 120.0); }
        assert!(c.positions.iter().all(|p| p.y >= 0.0 && p.y < 1e-3 && p.x.is_finite()));
    }
}
