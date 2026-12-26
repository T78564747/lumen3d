//! Thermodynamics: an ideal gas as point particles in a box. Pressure is measured from the momentum
//! the particles hand to the walls, so the ideal gas law PV = NkT is an outcome, not an input.
//! Limits: ideal gas (no particle-particle forces or collisions, so no approach to equilibrium from a
//! non-Maxwellian start); classical; elastic walls.

use crate::{Decimal, Rng, Vec3};

/// Boltzmann constant, J/K (exact, SI 2019).
pub const BOLTZMANN: Decimal = 1.380_649e-23;

#[derive(Clone, Debug)]
pub struct IdealGas {
    pub positions: Vec<Vec3>,
    pub velocities: Vec<Vec3>,
    pub particle_mass: Decimal,
    pub box_size: Decimal,
    wall_impulse: Decimal,
    elapsed: Decimal,
    /// Running mean and sum of squared deviations of the per-step pressure samples (Welford).
    samples: (u64, Decimal, Decimal),
}

impl IdealGas {
    /// `n` particles spread uniformly, velocities drawn from the Maxwell-Boltzmann distribution at `temperature`.
    pub fn new(n: usize, particle_mass: Decimal, box_size: Decimal, temperature: Decimal, seed: u64) -> Self {
        assert!(n > 0 && particle_mass > 0.0 && box_size > 0.0 && temperature >= 0.0, "invalid gas");
        let mut rng = Rng::new(seed);
        let sigma = (BOLTZMANN * temperature / particle_mass).sqrt();
        let positions = (0..n).map(|_| Vec3::new(rng.uniform(), rng.uniform(), rng.uniform()) * box_size).collect();
        let velocities = (0..n).map(|_| Vec3::new(rng.normal(), rng.normal(), rng.normal()) * sigma).collect();
        Self { positions, velocities, particle_mass, box_size, wall_impulse: 0.0, elapsed: 0.0, samples: (0, 0.0, 0.0) }
    }

    /// shortcut: a particle is assumed to cross at most one wall per axis per step (|v| dt < box size); smaller dt if needed.
    pub fn step(&mut self, dt: Decimal) {
        let (l, m) = (self.box_size, self.particle_mass);
        let before = self.wall_impulse;
        for (p, v) in self.positions.iter_mut().zip(&mut self.velocities) {
            *p = *p + *v * dt;
            for (x, vx) in [(&mut p.x, &mut v.x), (&mut p.y, &mut v.y), (&mut p.z, &mut v.z)] {
                if *x < 0.0 { *x = -*x; } else if *x > l { *x = 2.0 * l - *x; } else { continue; }
                self.wall_impulse += 2.0 * m * vx.abs();
                *vx = -*vx;
            }
        }
        self.elapsed += dt;
        let x = (self.wall_impulse - before) / (dt * 6.0 * l * l);
        let (n, mean, m2) = &mut self.samples;
        *n += 1;
        let d = x - *mean;
        *mean += d / *n as Decimal;
        *m2 += d * (x - *mean);
    }

    /// Standard error of `pressure()` (Pa), treating per-step samples as independent: an estimate,
    /// slightly low when consecutive steps are correlated.
    pub fn pressure_standard_error(&self) -> Decimal {
        let (n, _, m2) = self.samples;
        if n < 2 { return Decimal::INFINITY; }
        (m2 / (n - 1) as Decimal / n as Decimal).sqrt()
    }

    /// Average pressure on the walls since the start (Pa): impulse / (time * wall area).
    pub fn pressure(&self) -> Decimal { self.wall_impulse / (self.elapsed * 6.0 * self.box_size * self.box_size) }

    /// Kinetic temperature: (2/3) mean kinetic energy / k.
    pub fn temperature(&self) -> Decimal {
        let ke: Decimal = self.velocities.iter().map(|v| 0.5 * self.particle_mass * v.dot(*v)).sum();
        2.0 * ke / (3.0 * self.positions.len() as Decimal * BOLTZMANN)
    }

    pub fn volume(&self) -> Decimal { self.box_size.powi(3) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ideal_gas_law_emerges_from_wall_collisions() {
        let helium = 6.646_477e-27;
        let mut gas = IdealGas::new(2000, helium, 1e-6, 300.0, 42);
        assert!((gas.temperature() - 300.0).abs() / 300.0 < 0.05, "sampled T {}", gas.temperature());
        for _ in 0..5000 { gas.step(1e-11); }
        let pv = gas.pressure() * gas.volume();
        let nkt = gas.positions.len() as Decimal * BOLTZMANN * gas.temperature();
        assert!((pv - nkt).abs() / nkt < 0.02, "PV {pv:e} vs NkT {nkt:e}");
        let se = gas.pressure_standard_error() * gas.volume();
        assert!(se > 0.0 && (pv - nkt).abs() < 5.0 * se, "difference {:e} within 5 standard errors {se:e}", (pv - nkt).abs());
    }

    #[test]
    fn same_seed_same_gas() {
        let (a, b) = (IdealGas::new(10, 1.0, 1.0, 1.0, 9), IdealGas::new(10, 1.0, 1.0, 1.0, 9));
        assert_eq!(a.velocities, b.velocities);
    }

    #[test]
    fn walls_conserve_energy_and_contain_particles() {
        let mut gas = IdealGas::new(200, 1e-26, 1e-6, 300.0, 1);
        let t0 = gas.temperature();
        for _ in 0..2000 { gas.step(1e-11); }
        assert!((gas.temperature() - t0).abs() < 1e-9 * t0);
        assert!(gas.positions.iter().all(|p| [p.x, p.y, p.z].iter().all(|&c| (0.0..=1e-6).contains(&c))));
    }
}
