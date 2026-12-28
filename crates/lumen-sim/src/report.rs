//! Physics grade and validity limits per domain (PRD §6.2.7, §6.8), for `get_state`.
//! The grade is computed, never set: Verified engineering needs verification tests, validation against
//! the PRD's named reference, and error estimates returned with results. Each flag below is true only
//! when the matching tests exist in this crate (see README).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade { VerifiedEngineering, SimplifiedPreview }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    RigidContactFree, RigidContacts, Waves, Optics, Electromagnetism, Thermodynamics, Electronics,
    Quantum, Kinetics, Aeronautics, Fluids, SoftBodies, Plasma, Fracture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DomainInfo {
    pub solver: &'static str,
    /// Tests against exact solutions plus a convergence-order test.
    pub verified: bool,
    /// Agreement with the PRD §6.8 validation reference.
    pub validated: bool,
    /// Results carry an error estimate.
    pub error_estimates: bool,
    pub validation_reference: &'static str,
    /// Where the model stops being valid.
    pub limits: &'static [&'static str],
}

impl DomainInfo {
    /// Previews can never be graded Verified, whatever their tests.
    pub fn grade(&self) -> Grade {
        if self.verified && self.validated && self.error_estimates { Grade::VerifiedEngineering } else { Grade::SimplifiedPreview }
    }
}

pub fn info(d: Domain) -> DomainInfo {
    use Domain::*;
    let i = |solver, verified, validated, error_estimates, validation_reference, limits| DomainInfo { solver, verified, validated, error_estimates, validation_reference, limits };
    match d {
        RigidContactFree => i("native semi-implicit Euler", true, true, true, "closed-form solutions",
            &["no contacts", "first order in time (error ~ g dt t / 2 in free fall)", "error estimates from World::step_with_error"]),
        RigidContacts => i("rapier3d-f64", false, false, false, "none named",
            &["game-style contact model", "drag and fields applied once per step"]),
        Waves => i("leapfrog finite differences", true, true, true, "closed-form modes and interference",
            &["linear, 1D string, fixed ends", "c dt / dx <= 1", "Richardson error estimate from a coarse companion"]),
        Optics => i("geometric ray optics", true, true, true, "Snell's law, thin-lens equation",
            &["no diffraction or polarisation", "paraxial thin lens", "closed-form: error is floating-point rounding only"]),
        Electromagnetism => i("Coulomb / Biot-Savart superposition", true, true, true, "closed-form fields",
            &["static fields in vacuum", "no induction or radiation", "fields closed-form (rounding only); traced field lines carry no estimate"]),
        Thermodynamics => i("ideal-gas particles; Crank-Nicolson diffusion", true, true, true, "ideal gas law; Gaussian diffusion",
            &["ideal gas (no interactions)", "1D diffusion, constant D", "pressure standard error; diffusion step-doubling estimate"]),
        Electronics => i("modified nodal analysis, trapezoidal, adaptive steps", true, true, true, "ngspice-47",
            &["R, C, L, sources, diodes, level-1 MOSFETs only", "no BJTs, body effect or device capacitances", "error estimates from transient_adaptive"]),
        Quantum => i("state vector; Crank-Nicolson Schrodinger", true, true, true, "exact solutions",
            &["at most 20 qubits", "1D, hard walls", "no noise or decoherence", "gates exact; Schrodinger step-doubling estimate"]),
        Kinetics => i("adaptive Rosenbrock (ROS2)", true, true, true, "Cantera 3.2 (CVODES); Robertson benchmark",
            &["isothermal mass action", "no third-body or pressure-dependent rates"]),
        Aeronautics => i("vortex lattice", true, false, false, "NACA reports (pending)",
            &["incompressible, inviscid, thin flat wing", "small angles; no stall or viscous drag"]),
        Fluids => i("weakly compressible SPH (preview)", false, false, false, "none (backend needed)",
            &["compressible, viscosity above water's", "box walls only"]),
        SoftBodies => i("position-based dynamics (preview)", false, false, false, "none",
            &["stiffness not a material modulus", "ground-plane collisions only"]),
        Plasma => i("Boris pusher, single particles", true, true, true, "closed-form cyclotron and drift motion",
            &["non-relativistic", "given fields; no collective plasma", "step-doubling estimate"]),
        Fracture => i("blast impulses and fragmentation (preview)", false, false, false, "none",
            &["no material strength or crack paths", "equal box fragments"]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grade_needs_all_three_and_previews_stay_previews() {
        assert_eq!(info(Domain::Electronics).grade(), Grade::VerifiedEngineering);
        assert_eq!(info(Domain::Kinetics).grade(), Grade::VerifiedEngineering);
        assert_eq!(info(Domain::Waves).grade(), Grade::VerifiedEngineering);
        assert_eq!(info(Domain::Aeronautics).grade(), Grade::SimplifiedPreview, "NACA validation pending");
        for d in [Domain::Fluids, Domain::SoftBodies, Domain::Fracture, Domain::RigidContacts] {
            assert_eq!(info(d).grade(), Grade::SimplifiedPreview);
        }
        assert!(info(Domain::Quantum).limits.iter().any(|l| l.contains("20 qubits")));
    }
}

#[cfg(test)]
mod deferred_tests {
    use super::*;

    /// PRD-3 §7: every domain is verified or listed as deferred in the README; the list matches the code.
    #[test]
    fn every_unverified_domain_is_listed_as_deferred() {
        use Domain::*;
        let readme = include_str!("../README.md");
        let section = &readme[readme.find("## Deferred domains").expect("the section exists")..readme.find("## Still open").expect("next section")];
        let all = [RigidContactFree, RigidContacts, Waves, Optics, Electromagnetism, Thermodynamics, Electronics, Quantum, Kinetics, Aeronautics, Fluids, SoftBodies, Plasma, Fracture];
        let preview: Vec<Domain> = all.iter().copied().filter(|d| info(*d).grade() != Grade::VerifiedEngineering).collect();
        assert_eq!(preview, [RigidContacts, Aeronautics, Fluids, SoftBodies, Fracture]);
        for (d, name) in [(RigidContacts, "contacts"), (Aeronautics, "Aeronautics"), (Fluids, "Fluids"), (SoftBodies, "Soft bodies"), (Fracture, "Fracture")] {
            assert!(preview.contains(&d) && section.contains(name), "{d:?} is listed as deferred");
        }
        assert_eq!(all.len() - preview.len(), 9);
    }
}
