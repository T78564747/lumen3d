//! Fluid preview: weakly compressible smoothed-particle hydrodynamics (Müller, Charypar & Gross,
//! "Particle-Based Fluid Simulation for Interactive Applications", 2003): poly6 kernel for density,
//! spiky kernel gradient for pressure, viscosity-kernel Laplacian for viscosity, in a box.
//! Walls use mirror ghost particles (each particle near a wall is reflected across it, with its normal
//! velocity flipped: free-slip), so particles at a wall still see a full neighbourhood.
//! Limits (PRD §6.8: Simplified preview): compressible, with a stiffness chosen for looks rather than
//! the real speed of sound; no surface tension; box walls only (corners mirror across one wall at a
//! time); viscosity well above water's, for stability. Engineering answers need the finite-volume backend.

use crate::{Decimal, Vec3};
use std::f64::consts::PI;

/// Uniform grid over the points' bounding box, cells at least one smoothing radius wide: a point's
/// neighbours are in its 27 surrounding cells, so lookups are O(1) instead of scanning every particle.
/// Built by counting sort, so iteration order (and every sum) is deterministic.
struct Grid { min: Vec3, cell: Decimal, dims: [usize; 3], start: Vec<usize>, items: Vec<usize> }

impl Grid {
    fn new(points: &[Vec3], h: Decimal) -> Self {
        let (mut lo, mut hi) = (Vec3::new(Decimal::MAX, Decimal::MAX, Decimal::MAX), Vec3::new(Decimal::MIN, Decimal::MIN, Decimal::MIN));
        for p in points {
            lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        if points.is_empty() { lo = Vec3::ZERO; hi = Vec3::ZERO; }
        // Bigger cells stay correct (just slower); grow them if the points are spread very thin.
        let mut cell = h;
        let dims = loop {
            let d = [((hi.x - lo.x) / cell) as usize + 1, ((hi.y - lo.y) / cell) as usize + 1, ((hi.z - lo.z) / cell) as usize + 1];
            if d[0] * d[1] * d[2] <= 8 * points.len() + 64 { break d; }
            cell *= 1.5;
        };
        let mut g = Self { min: lo, cell, dims, start: vec![0; dims[0] * dims[1] * dims[2] + 1], items: vec![0; points.len()] };
        let cells: Vec<usize> = points.iter().map(|p| g.index(g.coords(*p))).collect();
        for &c in &cells { g.start[c + 1] += 1; }
        for c in 0..g.start.len() - 1 { g.start[c + 1] += g.start[c]; }
        let mut fill = g.start.clone();
        for (i, &c) in cells.iter().enumerate() { g.items[fill[c]] = i; fill[c] += 1; }
        g
    }
    fn coords(&self, p: Vec3) -> [usize; 3] {
        let f = |v: Decimal, lo: Decimal, n: usize| (((v - lo) / self.cell).max(0.0) as usize).min(n - 1);
        [f(p.x, self.min.x, self.dims[0]), f(p.y, self.min.y, self.dims[1]), f(p.z, self.min.z, self.dims[2])]
    }
    fn index(&self, c: [usize; 3]) -> usize { (c[2] * self.dims[1] + c[1]) * self.dims[0] + c[0] }
    fn near(&self, p: Vec3) -> impl Iterator<Item = usize> + '_ {
        let c = self.coords(p);
        let span = |i: usize, n: usize| i.saturating_sub(1)..(i + 2).min(n);
        span(c[2], self.dims[2]).flat_map(move |z| span(c[1], self.dims[1]).flat_map(move |y| span(c[0], self.dims[0]).map(move |x| [x, y, z])))
            .flat_map(|cc| { let k = self.index(cc); self.items[self.start[k]..self.start[k + 1]].iter().copied() })
    }
}

#[derive(Clone, Debug)]
pub struct SphFluid {
    pub positions: Vec<Vec3>,
    pub velocities: Vec<Vec3>,
    pub densities: Vec<Decimal>,
    pub particle_mass: Decimal,
    /// Smoothing radius h.
    pub smoothing: Decimal,
    pub rest_density: Decimal,
    /// Pressure = stiffness * (density - rest density), never below 0.
    pub stiffness: Decimal,
    pub viscosity: Decimal,
    pub gravity: Vec3,
    pub box_min: Vec3,
    pub box_max: Vec3,
    /// Fraction of normal speed kept when bouncing off a wall.
    pub wall_restitution: Decimal,
}

impl SphFluid {
    /// A block of particles on a cubic lattice with `spacing`, mass set so the block starts at rest density.
    pub fn block(min: Vec3, counts: (usize, usize, usize), spacing: Decimal, rest_density: Decimal) -> Self {
        let mut positions = Vec::new();
        for i in 0..counts.0 { for j in 0..counts.1 { for k in 0..counts.2 {
            positions.push(min + Vec3::new(i as Decimal, j as Decimal, k as Decimal) * spacing);
        } } }
        let n = positions.len();
        Self { positions, velocities: vec![Vec3::ZERO; n], densities: vec![rest_density; n],
            particle_mass: rest_density * spacing.powi(3), smoothing: 2.0 * spacing, rest_density,
            stiffness: 200.0, viscosity: 10.0, gravity: Vec3::new(0.0, -9.81, 0.0),
            box_min: Vec3::new(-1e9, -1e9, -1e9), box_max: Vec3::new(1e9, 1e9, 1e9), wall_restitution: 0.3 }
    }

    fn poly6(&self, r2: Decimal) -> Decimal {
        let h2 = self.smoothing * self.smoothing;
        if r2 >= h2 { 0.0 } else { 315.0 / (64.0 * PI * self.smoothing.powi(9)) * (h2 - r2).powi(3) }
    }

    /// Mirror images (source index, position, velocity) of particles within one smoothing radius of a wall.
    fn ghosts(&self) -> Vec<(usize, Vec3, Vec3)> {
        let h = self.smoothing;
        let mut g = Vec::new();
        for (j, (&p, &v)) in self.positions.iter().zip(&self.velocities).enumerate() {
            for axis in 0..3 {
                let (x, lo, hi) = match axis { 0 => (p.x, self.box_min.x, self.box_max.x), 1 => (p.y, self.box_min.y, self.box_max.y), _ => (p.z, self.box_min.z, self.box_max.z) };
                for wall in [lo, hi] {
                    if (x - wall).abs() >= h { continue; }
                    let (mut q, mut u) = (p, v);
                    match axis { 0 => { q.x = 2.0 * wall - q.x; u.x = -u.x } 1 => { q.y = 2.0 * wall - q.y; u.y = -u.y } _ => { q.z = 2.0 * wall - q.z; u.z = -u.z } }
                    g.push((j, q, u));
                }
            }
        }
        g
    }

    /// Real particles followed by wall ghosts, as (source index, position, velocity), with a grid over them.
    fn neighbourhood(&self) -> (Vec<(usize, Vec3, Vec3)>, Grid) {
        let all: Vec<(usize, Vec3, Vec3)> = (0..self.positions.len()).map(|j| (j, self.positions[j], self.velocities[j])).chain(self.ghosts()).collect();
        let pts: Vec<Vec3> = all.iter().map(|a| a.1).collect();
        (all, Grid::new(&pts, self.smoothing))
    }

    pub fn compute_densities(&mut self) {
        let n = self.neighbourhood();
        self.densities_with(&n);
    }

    fn densities_with(&mut self, (all, grid): &(Vec<(usize, Vec3, Vec3)>, Grid)) {
        self.densities = self.positions.iter().map(|&pi| {
            grid.near(pi).map(|k| { let r = pi - all[k].1; self.particle_mass * self.poly6(r.dot(r)) }).sum()
        }).collect();
    }

    /// Pressure + viscosity force on each particle (gravity not included).
    pub fn internal_forces(&self) -> Vec<Vec3> { self.forces_with(&self.neighbourhood()) }

    fn forces_with(&self, (all, grid): &(Vec<(usize, Vec3, Vec3)>, Grid)) -> Vec<Vec3> {
        let h = self.smoothing;
        let spiky = -45.0 / (PI * h.powi(6));
        let visc = 45.0 / (PI * h.powi(6));
        // Clamped at 0: negative pressure at the free surface makes particles clump and burst (tensile instability).
        let pressure: Vec<Decimal> = self.densities.iter().map(|d| (self.stiffness * (d - self.rest_density)).max(0.0)).collect();
        (0..self.positions.len()).map(|i| {
            let mut f = Vec3::ZERO;
            for (j, pj, vj) in grid.near(self.positions[i]).map(|k| all[k]) {
                let r = self.positions[i] - pj;
                let d = r.length();
                if d >= h || d < 1e-12 { continue; } // also skips i itself
                // Symmetric forms, so pair forces between real particles are equal and opposite.
                let grad = r * (spiky * (h - d).powi(2) / d);
                f = f - grad * (self.particle_mass * self.particle_mass * (pressure[i] + pressure[j]) / (2.0 * self.densities[i] * self.densities[j]));
                f = f + (vj - self.velocities[i]) * (self.viscosity * self.particle_mass * self.particle_mass * visc * (h - d) / (self.densities[i] * self.densities[j]));
            }
            f
        }).collect()
    }

    pub fn step(&mut self, dt: Decimal) {
        let neighbourhood = self.neighbourhood(); // positions and velocities are fixed until the update below
        self.densities_with(&neighbourhood);
        let forces = self.forces_with(&neighbourhood);
        for i in 0..self.positions.len() {
            self.velocities[i] = self.velocities[i] + (forces[i] * (1.0 / self.particle_mass) + self.gravity) * dt;
            self.positions[i] = self.positions[i] + self.velocities[i] * dt;
            let (p, v) = (&mut self.positions[i], &mut self.velocities[i]);
            for (x, vx, lo, hi) in [(&mut p.x, &mut v.x, self.box_min.x, self.box_max.x), (&mut p.y, &mut v.y, self.box_min.y, self.box_max.y), (&mut p.z, &mut v.z, self.box_min.z, self.box_max.z)] {
                if *x < lo { *x = lo; *vx = -*vx * self.wall_restitution; }
                if *x > hi { *x = hi; *vx = -*vx * self.wall_restitution; }
            }
        }
    }

    pub fn total_momentum(&self) -> Vec3 { self.velocities.iter().fold(Vec3::ZERO, |s, v| s + *v * self.particle_mass) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rng;

    #[test]
    fn interior_density_of_a_lattice_is_near_rest_density() {
        let mut f = SphFluid::block(Vec3::ZERO, (9, 9, 9), 0.05, 1000.0);
        f.compute_densities();
        let centre = 4 * 81 + 4 * 9 + 4;
        assert!((f.densities[centre] - 1000.0).abs() / 1000.0 < 0.05, "density {}", f.densities[centre]);
    }

    /// The grid must find exactly the neighbours a brute-force scan finds.
    #[test]
    fn grid_neighbours_match_brute_force() {
        let mut rng = Rng::new(11);
        let pts: Vec<Vec3> = (0..500).map(|_| Vec3::new(rng.uniform(), rng.uniform() - 0.5, rng.uniform() * 2.0)).collect();
        let h = 0.15;
        let grid = Grid::new(&pts, h);
        for p in pts.iter().take(50) {
            let mut fast: Vec<usize> = grid.near(*p).filter(|&k| (pts[k] - *p).length() < h).collect();
            let mut slow: Vec<usize> = (0..pts.len()).filter(|&k| (pts[k] - *p).length() < h).collect();
            fast.sort_unstable();
            slow.sort_unstable();
            assert_eq!(fast, slow);
        }
    }

    #[test]
    fn internal_forces_conserve_momentum() {
        let mut f = SphFluid::block(Vec3::ZERO, (5, 5, 5), 0.05, 1000.0);
        let mut rng = Rng::new(3);
        for (p, v) in f.positions.iter_mut().zip(&mut f.velocities) {
            *p = *p + Vec3::new(rng.normal(), rng.normal(), rng.normal()) * 0.01;
            *v = Vec3::new(rng.normal(), rng.normal(), rng.normal());
        }
        f.compute_densities();
        let total = f.internal_forces().iter().fold(Vec3::ZERO, |s, x| s + *x);
        let scale = f.internal_forces().iter().map(|x| x.length()).fold(0.0, Decimal::max);
        assert!(total.length() < 1e-9 * scale, "net internal force {total:?}");
    }

    /// The water must spread, come to rest, and fill the box floor to height = volume / floor area
    /// (mean particle height half of that), not compress or gain energy.
    #[test]
    fn dam_break_settles_to_hydrostatic_level() {
        let spacing = 0.05;
        let mut f = SphFluid::block(Vec3::new(0.025, 0.025, 0.025), (6, 8, 4), spacing, 1000.0);
        f.box_min = Vec3::ZERO;
        f.box_max = Vec3::new(0.6, 0.6, 0.2);
        for _ in 0..4000 { f.step(1.0 / 1000.0); }
        let inside = f.positions.iter().all(|p| p.x >= 0.0 && p.x <= 0.6 && p.y >= 0.0 && p.y <= 0.6 && p.z >= 0.0 && p.z <= 0.2);
        assert!(inside && f.positions.iter().all(|p| p.x.is_finite()));
        let n = f.positions.len() as Decimal;
        let level = n * spacing.powi(3) / (0.6 * 0.2);
        let mean_y = f.positions.iter().map(|p| p.y).sum::<Decimal>() / n;
        assert!((mean_y - level / 2.0).abs() < 0.25 * level / 2.0, "mean height {mean_y} vs {}", level / 2.0);
        let vmax = f.velocities.iter().map(|v| v.length()).fold(0.0, Decimal::max);
        assert!(vmax < 0.5, "should be nearly at rest, max speed {vmax}");
    }
}
