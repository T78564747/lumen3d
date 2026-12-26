//! Geometric optics: reflection, refraction (Snell's law, total internal reflection) and the thin lens.
//! Limits: rays only (no diffraction or polarisation); paraxial thin lens.

use crate::{Decimal, Vec3};

/// Mirror `dir` about a surface with unit `normal`.
pub fn reflect(dir: Vec3, normal: Vec3) -> Vec3 { dir - normal * (2.0 * dir.dot(normal)) }

/// Bend unit ray `dir` passing from index `n1` into `n2` through a surface with unit `normal`
/// (pointing back toward the incoming ray). None means total internal reflection.
pub fn refract(dir: Vec3, normal: Vec3, n1: Decimal, n2: Decimal) -> Option<Vec3> {
    let r = n1 / n2;
    let cos_i = -dir.dot(normal);
    let sin2_t = r * r * (1.0 - cos_i * cos_i);
    if sin2_t > 1.0 { return None; }
    Some(dir * r + normal * (r * cos_i - (1.0 - sin2_t).sqrt()))
}

/// Thin lens: image distance from 1/f = 1/d_object + 1/d_image (real-is-positive convention).
/// None when the object sits at the focal point (image at infinity).
pub fn thin_lens_image(focal_length: Decimal, object_distance: Decimal) -> Option<Decimal> {
    let inv = 1.0 / focal_length - 1.0 / object_distance;
    if inv.abs() < 1e-15 { None } else { Some(1.0 / inv) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snells_law_holds() {
        let n = Vec3::new(0.0, 1.0, 0.0);
        for deg in [10.0_f64, 30.0, 60.0] {
            let i = deg.to_radians();
            let dir = Vec3::new(i.sin(), -i.cos(), 0.0);
            let t = refract(dir, n, 1.0, 1.5).unwrap();
            assert!((t.length() - 1.0).abs() < 1e-12);
            assert!((1.0 * i.sin() - 1.5 * t.x).abs() < 1e-12, "n1 sin i = n2 sin t");
        }
    }

    #[test]
    fn total_internal_reflection_beyond_critical_angle() {
        let n = Vec3::new(0.0, 1.0, 0.0);
        let critical = (1.0_f64 / 1.5).asin();
        let ray = |a: Decimal| Vec3::new(a.sin(), -a.cos(), 0.0);
        assert!(refract(ray(critical - 0.01), n, 1.5, 1.0).is_some());
        assert!(refract(ray(critical + 0.01), n, 1.5, 1.0).is_none());
    }

    #[test]
    fn reflection_and_thin_lens() {
        let r = reflect(Vec3::new(1.0, -1.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(r, Vec3::new(1.0, 1.0, 0.0));
        assert!((thin_lens_image(0.1, 0.3).unwrap() - 0.15).abs() < 1e-12);
        assert!(thin_lens_image(0.1, 0.1).is_none());
    }
}
