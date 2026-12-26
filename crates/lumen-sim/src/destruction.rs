//! Explosions and fracture preview on rigid bodies.
//! - `blast`: radial impulse falling off as 1/r^2 (simplified; not the Kingery-Bulmash blast curves).
//! - `fracture`: splits a box body into n x n x n box fragments, conserving mass, linear momentum and
//!   angular momentum exactly (fragments keep the rigid motion v + w x r).
//!
//! Limits (PRD §6.8: Simplified preview): no material strength, crack paths or energy release; fragments
//! are equal boxes; needs contacts (rapier3d) for debris to land.

use crate::{box_inertia, BodyHandle, BodyType, Decimal, RigidBody, Transform, Vec3, World};

/// Push every dynamic body away from `center` with impulse `impulse_at_1m / max(r, min_distance)^2`.
pub fn blast(world: &mut World, center: Vec3, impulse_at_1m: Decimal, min_distance: Decimal) {
    assert!(min_distance > 0.0, "min_distance must be positive");
    for (_, b) in world.bodies_mut() {
        if b.body_type != BodyType::Dynamic { continue; }
        let r = b.transform.position - center;
        let d = r.length();
        let dir = if d < 1e-12 { Vec3::new(0.0, 1.0, 0.0) } else { r * (1.0 / d) };
        let p = b.transform.position;
        b.apply_impulse_at_point(dir * (impulse_at_1m / d.max(min_distance).powi(2)), p);
    }
}

/// Replace a dynamic box body (with these local `half_extents`) by `n^3` fragments. Returns their handles.
pub fn fracture(world: &mut World, h: BodyHandle, half_extents: Vec3, n: usize) -> Vec<BodyHandle> {
    assert!(n >= 1, "need at least one fragment per axis");
    assert_eq!(world.body(h).body_type, BodyType::Dynamic, "only dynamic bodies can fracture");
    let body = world.remove_body(h);
    let m = body.mass() / (n * n * n) as Decimal;
    let piece = half_extents * (1.0 / n as Decimal);
    let (q, x, v, w) = (body.transform.orientation, body.transform.position, body.linear_velocity, body.angular_velocity);
    let mut out = Vec::with_capacity(n * n * n);
    for i in 0..n { for j in 0..n { for k in 0..n {
        let local = Vec3::new(
            -half_extents.x + piece.x * (2 * i + 1) as Decimal,
            -half_extents.y + piece.y * (2 * j + 1) as Decimal,
            -half_extents.z + piece.z * (2 * k + 1) as Decimal);
        let r = q * local;
        let mut frag = RigidBody::dynamic(Transform { position: x + r, orientation: q }, m, box_inertia(m, piece));
        frag.linear_velocity = v + w.cross(r);
        frag.angular_velocity = w;
        frag.linear_damping = body.linear_damping;
        frag.angular_damping = body.angular_damping;
        frag.settings = body.settings;
        frag.drag = body.drag;
        frag.shape = Some(crate::Shape::Cuboid { half_extents: piece });
        frag.restitution = body.restitution;
        frag.friction = body.friction;
        frag.charge = body.charge / (n * n * n) as Decimal;
        out.push(world.add_body(frag));
    } } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Quat;

    fn total(world: &World, f: impl Fn(&RigidBody) -> Vec3) -> Vec3 { world.bodies().fold(Vec3::ZERO, |s, (_, b)| s + f(b)) }

    #[test]
    fn fracture_conserves_mass_and_momentum() {
        let mut w = World::default();
        let half = Vec3::new(0.5, 0.3, 0.2);
        let t = Transform { position: Vec3::new(1.0, 2.0, 3.0), orientation: Quat::from_axis_angle(Vec3::new(1.0, 2.0, 0.5), 0.8) };
        let mut body = RigidBody::dynamic(t, 12.0, box_inertia(12.0, half));
        body.linear_velocity = Vec3::new(1.0, -2.0, 0.5);
        body.angular_velocity = Vec3::new(0.3, 2.0, -1.0);
        let h = w.add_body(body);
        let (p0, l0) = (total(&w, |b| b.linear_momentum()), total(&w, |b| b.angular_momentum()));
        let frags = fracture(&mut w, h, half, 3);
        assert_eq!(frags.len(), 27);
        let mass: Decimal = w.bodies().map(|(_, b)| b.mass()).sum();
        assert!((mass - 12.0).abs() < 1e-12);
        assert!((total(&w, |b| b.linear_momentum()) - p0).length() < 1e-12);
        assert!((total(&w, |b| b.angular_momentum()) - l0).length() < 1e-9, "parallel-axis theorem makes this exact");
    }

    #[test]
    fn blast_pushes_radially_with_inverse_square_falloff() {
        let mut w = World::default();
        let ball = |w: &mut World, x: Decimal| w.add_body(RigidBody::dynamic(Transform { position: Vec3::new(x, 0.0, 0.0), orientation: Quat::IDENTITY }, 1.0, Vec3::new(1.0, 1.0, 1.0)));
        let (near, far) = (ball(&mut w, 1.0), ball(&mut w, -2.0));
        let wall = w.add_body(RigidBody::fixed(Transform { position: Vec3::new(0.0, 3.0, 0.0), orientation: Quat::IDENTITY }));
        blast(&mut w, Vec3::ZERO, 8.0, 0.1);
        assert!((w.body(near).linear_velocity - Vec3::new(8.0, 0.0, 0.0)).length() < 1e-12);
        assert!((w.body(far).linear_velocity - Vec3::new(-2.0, 0.0, 0.0)).length() < 1e-12, "4x weaker at twice the distance");
        assert_eq!(w.body(wall).linear_velocity, Vec3::ZERO);
    }
}
