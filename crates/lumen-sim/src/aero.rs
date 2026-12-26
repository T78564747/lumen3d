//! Aeronautics: vortex lattice method (VLM) for the lift and induced drag of a thin wing.
//! Method: Katz & Plotkin, "Low-Speed Aerodynamics" (2001), ch. 12 (horseshoe vortices on panels,
//! bound vortex at 1/4 panel chord, control point at 3/4); induced drag in the Trefftz plane.
//! Spanwise: cosine-spaced strip edges with control points at the cosine midpoints (converges with
//! refinement; plain midpoints drift because the thin tip panels are badly shaped).
//! Verified: exact thin-airfoil limit (2 pi) and elliptic span efficiency e = 1. Not yet validated
//! against lifting-surface or NACA wind-tunnel data (PRD §6.8).
//!
//! Limits: incompressible, inviscid, thin flat (uncambered, planar) wing, small angles of attack;
//! no stall, no viscous (profile) drag, no compressibility. Results are coefficients, so they do not
//! depend on speed or air density.

use crate::linalg::{solve, Singular};
use crate::{Decimal, Vec3};
use std::f64::consts::PI;

#[derive(Clone, Debug, PartialEq)]
pub struct WingResult {
    /// Lift coefficient L / (0.5 rho V^2 S).
    pub cl: Decimal,
    /// Induced drag coefficient.
    pub cdi: Decimal,
    /// Oswald span efficiency e = CL^2 / (pi AR CDi); 1 for an elliptic load.
    pub span_efficiency: Decimal,
    pub area: Decimal,
    pub aspect_ratio: Decimal,
    /// (y, circulation of that spanwise strip), tip to tip, per unit freestream speed.
    pub span_loading: Vec<(Decimal, Decimal)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AeroError { Invalid(String), Singular }

impl From<Singular> for AeroError {
    fn from(_: Singular) -> Self { AeroError::Singular }
}

/// Velocity induced at `p` by a straight vortex segment a -> b of unit strength (Biot-Savart).
fn segment(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let (r1, r2) = (p - a, p - b);
    let c = r1.cross(r2);
    let c2 = c.dot(c);
    let (l1, l2) = (r1.length(), r2.length());
    if c2 < 1e-20 || l1 < 1e-12 || l2 < 1e-12 { return Vec3::ZERO; } // on the vortex line
    let r0 = b - a;
    c * (r0.dot(r1 * (1.0 / l1) - r2 * (1.0 / l2)) / (4.0 * PI * c2))
}

/// Solve a wing at angle of attack `alpha` (radians).
/// `planform(y)` gives (x of the leading edge, chord) at span station y in [-span/2, span/2]; x points downstream.
/// Uses `n_span` spanwise strips (cosine-spaced, finer at the tips) of `n_chord` panels each.
pub fn vortex_lattice(span: Decimal, planform: impl Fn(Decimal) -> (Decimal, Decimal), alpha: Decimal, n_span: usize, n_chord: usize)
    -> Result<WingResult, AeroError> {
    if !(span.is_finite() && span > 0.0 && alpha.is_finite() && n_span >= 2 && n_chord >= 1) {
        return Err(AeroError::Invalid(format!("span {span}, alpha {alpha}, panels {n_span}x{n_chord}")));
    }
    let edges: Vec<Decimal> = (0..=n_span).map(|k| -0.5 * span * (PI * k as Decimal / n_span as Decimal).cos()).collect();
    let far = 1e4 * span; // trailing legs end far downstream (stand-in for infinity)
    struct Panel { a: Vec3, b: Vec3, control: Vec3, strip: usize }
    let mut panels = Vec::new();
    let mut area = 0.0;
    for j in 0..n_span {
        let (ya, yb) = (edges[j], edges[j + 1]);
        let ym = -0.5 * span * (PI * (j as Decimal + 0.5) / n_span as Decimal).cos();
        let ((xa, ca), (xb, cb), (xm, cm)) = (planform(ya), planform(yb), planform(ym));
        if !(ca >= 0.0 && cb >= 0.0 && cm > 0.0 && [xa, xb, xm].iter().all(|v| v.is_finite())) {
            return Err(AeroError::Invalid(format!("bad planform near y = {ym}")));
        }
        area += cm * (yb - ya);
        for k in 0..n_chord {
            let f = |c: Decimal, s: Decimal| c * (k as Decimal + s) / n_chord as Decimal;
            panels.push(Panel {
                a: Vec3::new(xa + f(ca, 0.25), ya, 0.0),
                b: Vec3::new(xb + f(cb, 0.25), yb, 0.0),
                control: Vec3::new(xm + f(cm, 0.75), ym, 0.0),
                strip: j,
            });
        }
    }
    let horseshoe = |p: Vec3, q: &Panel| {
        let (fa, fb) = (q.a + Vec3::new(far, 0.0, 0.0), q.b + Vec3::new(far, 0.0, 0.0));
        segment(p, fa, q.a) + segment(p, q.a, q.b) + segment(p, q.b, fb)
    };
    // No flow through the wing at each control point: w_induced = -V sin(alpha), with V = 1.
    let mut a: Vec<Vec<Decimal>> = panels.iter().map(|pi| panels.iter().map(|pj| horseshoe(pi.control, pj).z).collect()).collect();
    let mut gamma = vec![-alpha.sin(); panels.len()];
    solve(&mut a, &mut gamma)?;

    let mut strip = vec![0.0; n_span];
    for (p, g) in panels.iter().zip(&gamma) { strip[p.strip] += g; }
    // Kutta-Joukowski (rho = V = 1): L = sum of strip circulation x strip width.
    let lift: Decimal = (0..n_span).map(|j| strip[j] * (edges[j + 1] - edges[j])).sum();
    // Trefftz plane: vortices shed at strip edges with strength = jump in circulation; downwash at the
    // lifting line w(y) = (1/4 pi) sum s_k / (y - e_k); D = sum G w dy.
    let shed: Vec<Decimal> = (0..=n_span).map(|k| {
        let right = if k < n_span { strip[k] } else { 0.0 };
        let left = if k > 0 { strip[k - 1] } else { 0.0 };
        right - left
    }).collect();
    let drag: Decimal = (0..n_span).map(|j| {
        let ym = -0.5 * span * (PI * (j as Decimal + 0.5) / n_span as Decimal).cos();
        let w: Decimal = shed.iter().zip(&edges).map(|(s, e)| s / (ym - e)).sum::<Decimal>() / (4.0 * PI);
        strip[j] * w * (edges[j + 1] - edges[j])
    }).sum();
    let (cl, cdi) = (lift / (0.5 * area), drag / (0.5 * area));
    let aspect_ratio = span * span / area;
    Ok(WingResult {
        cl, cdi, area, aspect_ratio,
        span_efficiency: cl * cl / (PI * aspect_ratio * cdi),
        span_loading: (0..n_span).map(|j| (-0.5 * span * (PI * (j as Decimal + 0.5) / n_span as Decimal).cos(), strip[j])).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALPHA: Decimal = 2.0 * PI / 180.0;
    /// Prandtl lifting-line lift slope of an elliptic wing (exact as aspect ratio -> infinity).
    fn lifting_line(ar: Decimal) -> Decimal { 2.0 * PI * ar / (ar + 2.0) }
    fn rectangle(chord: Decimal) -> impl Fn(Decimal) -> (Decimal, Decimal) { move |_| (0.0, chord) }
    fn ellipse(span: Decimal, ar: Decimal) -> impl Fn(Decimal) -> (Decimal, Decimal) {
        let c0 = 4.0 * span / (PI * ar);
        move |y| { let c = c0 * (1.0 - (2.0 * y / span).powi(2)).max(0.0).sqrt(); (-0.25 * c, c) }
    }

    #[test]
    fn very_long_wing_reaches_thin_airfoil_limit() {
        let r = vortex_lattice(1000.0, rectangle(1.0), ALPHA, 100, 1).unwrap();
        let slope = r.cl / ALPHA;
        assert!(((slope - lifting_line(1000.0)) / lifting_line(1000.0)).abs() < 0.01, "CL_alpha {slope}, 2D limit is 2 pi");
    }

    #[test]
    fn elliptic_wing_has_span_efficiency_one() {
        let r = vortex_lattice(8.0, ellipse(8.0, 8.0), ALPHA, 120, 4).unwrap();
        assert!((r.span_efficiency - 1.0).abs() < 0.01, "e = {}", r.span_efficiency);
        assert!((r.aspect_ratio - 8.0).abs() < 0.01);
        let slope = r.cl / ALPHA;
        assert!(slope < lifting_line(8.0) && slope > 0.9 * lifting_line(8.0), "lifting line over-predicts at finite AR: {slope}");
    }

    #[test]
    fn rectangular_wing_is_less_efficient_than_elliptic() {
        let rect = vortex_lattice(8.0, rectangle(1.0), ALPHA, 120, 4).unwrap();
        let ell = vortex_lattice(8.0, ellipse(8.0, 8.0), ALPHA, 120, 4).unwrap();
        assert!(rect.cl < ell.cl, "rectangular {} vs elliptic {}", rect.cl, ell.cl);
        assert!((0.9..1.0).contains(&rect.span_efficiency), "e = {}", rect.span_efficiency);
    }

    #[test]
    fn mesh_refinement_converges_and_load_is_symmetric() {
        let coarse = vortex_lattice(8.0, rectangle(1.0), ALPHA, 30, 4).unwrap();
        let fine = vortex_lattice(8.0, rectangle(1.0), ALPHA, 60, 4).unwrap();
        assert!(((coarse.cl - fine.cl) / fine.cl).abs() < 0.002, "{} vs {}", coarse.cl, fine.cl);
        let l = &fine.span_loading;
        for i in 0..l.len() / 2 { assert!((l[i].1 - l[l.len() - 1 - i].1).abs() < 1e-9 * l[l.len() / 2].1); }
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        assert!(vortex_lattice(-1.0, rectangle(1.0), ALPHA, 10, 2).is_err());
        assert!(vortex_lattice(8.0, rectangle(-1.0), ALPHA, 10, 2).is_err());
    }
}
