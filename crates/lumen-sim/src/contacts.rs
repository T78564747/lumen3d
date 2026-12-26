//! Collisions: worlds created with `Solver::Rapier` step on rapier3d-f64 (PRD §6.8, §8.2), built with
//! its `enhanced-determinism` feature. `World` stays the source of truth: each step this backend mirrors
//! the bodies and their settings into rapier, steps it, and copies positions and velocities back.
//! Edits made between steps (teleporting a body, setting its velocity, impulses) are detected and pushed.
//!
//! Limits (PRD §6.8: Simplified preview): rapier's contact model is a game-style approximation;
//! gyroscopic torque follows rapier, not `BodySettings::gyroscopic`; drag and electromagnetic forces are
//! applied explicitly once per step.

use crate::dynamics::{BodyType, Environment, RigidBody, Shape};
use crate::{Decimal, Quat, Transform, Vec3};
use rapier3d_f64::math::{Pose, Rotation, Vector};
use rapier3d_f64::prelude::{
    ColliderBuilder, ColliderHandle, MassProperties, PhysicsWorld, RigidBodyBuilder, RigidBodyHandle, RigidBodyType,
};

struct Link {
    body: RigidBodyHandle,
    collider: Option<ColliderHandle>,
    /// Position, velocities and type as last written to or read from rapier: a difference means a user edit.
    seen: (Transform, Vec3, Vec3, BodyType),
}

pub(crate) struct RapierBackend {
    world: PhysicsWorld,
    links: Vec<Option<Link>>,
}

fn to_v(a: Vec3) -> Vector { Vector::new(a.x, a.y, a.z) }
fn from_v(a: Vector) -> Vec3 { Vec3::new(a.x, a.y, a.z) }
fn to_rot(q: Quat) -> Rotation { Rotation::from_xyzw(q.x, q.y, q.z, q.w) }
fn from_rot(r: &Rotation) -> Quat { Quat { x: r.x, y: r.y, z: r.z, w: r.w } }
fn rapier_type(t: BodyType) -> RigidBodyType {
    match t {
        BodyType::Static => RigidBodyType::Fixed,
        BodyType::Kinematic => RigidBodyType::KinematicVelocityBased,
        BodyType::Dynamic => RigidBodyType::Dynamic,
    }
}

impl RapierBackend {
    pub(crate) fn new() -> Self { Self { world: PhysicsWorld::new(), links: Vec::new() } }

    fn create(&mut self, b: &RigidBody) -> Link {
        let builder = match b.body_type {
            BodyType::Static => RigidBodyBuilder::fixed(),
            BodyType::Kinematic => RigidBodyBuilder::kinematic_velocity_based(),
            BodyType::Dynamic => RigidBodyBuilder::dynamic(),
        };
        let mut rb = builder.build();
        rb.set_position(Pose::from_parts(to_v(b.transform.position), to_rot(b.transform.orientation)), false);
        rb.set_linvel(to_v(b.linear_velocity), false);
        rb.set_angvel(to_v(b.angular_velocity), false);
        if b.body_type == BodyType::Dynamic {
            // Mass and inertia come from the body, not from collider density.
            let i = b.inv_inertia_local;
            rb.set_additional_mass_properties(MassProperties::new(Vector::ZERO, 1.0 / b.inv_mass, to_v(Vec3::new(1.0 / i.x, 1.0 / i.y, 1.0 / i.z))), false);
        }
        let body = self.world.insert_body(rb);
        let collider = b.shape.map(|s| {
            let c = match s {
                Shape::Sphere { radius } => ColliderBuilder::ball(radius),
                Shape::Cuboid { half_extents: h } => ColliderBuilder::cuboid(h.x, h.y, h.z),
                Shape::Capsule { half_height, radius } => ColliderBuilder::capsule_y(half_height, radius),
            };
            self.world.insert_collider(c.density(0.0).restitution(b.restitution).friction(b.friction).build(), Some(body))
        });
        Link { body, collider, seen: (b.transform, b.linear_velocity, b.angular_velocity, b.body_type) }
    }

    pub(crate) fn step(&mut self, bodies: &mut [Option<RigidBody>], env: &Environment, dt: Decimal) {
        self.links.resize_with(bodies.len(), || None);
        for (slot, link) in bodies.iter_mut().zip(self.links.iter_mut()) {
            if slot.is_none() && let Some(l) = link.take() {
                self.world.remove_body(l.body); // body was removed from the World
            }
        }
        for i in 0..bodies.len() {
            let Some(b) = bodies[i].as_mut() else { continue };
            if self.links[i].is_none() { self.links[i] = Some(self.create(b)); }
            let link = self.links[i].as_mut().unwrap();
            let rb = &mut self.world.bodies[link.body];
            let (t, v, w, ty) = link.seen;
            if ty != b.body_type { rb.set_body_type(rapier_type(b.body_type), true); }
            if t != b.transform {
                rb.set_position(Pose::from_parts(to_v(b.transform.position), to_rot(b.transform.orientation)), true);
            }
            if v != b.linear_velocity { rb.set_linvel(to_v(b.linear_velocity), true); }
            if w != b.angular_velocity { rb.set_angvel(to_v(b.angular_velocity), true); }
            rb.set_enabled(b.settings.simulate);
            rb.set_gravity_scale(if b.gravity_on(env) { 1.0 } else { 0.0 }, false);
            let damp = b.damping_on(env);
            rb.set_linear_damping(if damp { b.linear_damping } else { 0.0 });
            rb.set_angular_damping(if damp { b.angular_damping } else { 0.0 });
            rb.lock_rotations(!b.settings.rotation, false);
            rb.reset_forces(false);
            rb.reset_torques(false);
            if b.body_type == BodyType::Dynamic && b.settings.simulate {
                let mut f = b.force + b.drag_force(env);
                if b.em_on(env) { f = f + (env.electric_field + b.linear_velocity.cross(env.magnetic_field)) * b.charge; }
                rb.add_force(to_v(f), true);
                rb.add_torque(to_v(b.torque), true);
            }
            if let Some(c) = link.collider {
                let col = &mut self.world.colliders[c];
                col.set_enabled(b.collisions_on(env) && b.settings.simulate);
                col.set_restitution(b.restitution);
                col.set_friction(b.friction);
            }
        }
        self.world.gravity = to_v(env.gravity);
        self.world.integration_parameters.dt = dt;
        self.world.step();
        for i in 0..bodies.len() {
            let (Some(b), Some(link)) = (bodies[i].as_mut(), self.links[i].as_mut()) else { continue };
            let rb = &self.world.bodies[link.body];
            b.prev_transform = b.transform;
            b.transform = Transform { position: from_v(rb.translation()), orientation: from_rot(rb.rotation()) };
            b.linear_velocity = from_v(rb.linvel());
            b.angular_velocity = from_v(rb.angvel());
            b.force = Vec3::ZERO;
            b.torque = Vec3::ZERO;
            link.seen = (b.transform, b.linear_velocity, b.angular_velocity, b.body_type);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{BodyHandle, RigidBody, Shape, Solver, Transform, Vec3, Quat, World};

    fn at(x: f64, y: f64) -> Transform { Transform { position: Vec3::new(x, y, 0.0), orientation: Quat::IDENTITY } }
    fn ground(w: &mut World) -> BodyHandle {
        let mut g = RigidBody::fixed(at(0.0, -0.5));
        g.shape = Some(Shape::Cuboid { half_extents: Vec3::new(10.0, 0.5, 10.0) });
        w.add_body(g)
    }
    fn ball(w: &mut World, y: f64, restitution: f64) -> BodyHandle {
        let mut b = RigidBody::with_shape(at(0.0, y), 1.0, Shape::Sphere { radius: 0.25 });
        b.restitution = restitution;
        w.add_body(b)
    }
    fn run(w: &mut World, seconds: f64) { for _ in 0..(seconds * 120.0) as usize { w.step(1.0 / 120.0); } }

    #[test]
    fn ball_comes_to_rest_on_the_ground() {
        let mut w = World::new(Solver::Rapier);
        ground(&mut w);
        let b = ball(&mut w, 2.0, 0.0);
        run(&mut w, 3.0);
        assert!((w.body(b).transform.position.y - 0.25).abs() < 0.01, "y = {}", w.body(b).transform.position.y);
        assert!(w.body(b).linear_velocity.length() < 0.05);
    }

    #[test]
    fn collisions_switch_per_body_and_for_the_world() {
        let mut w = World::new(Solver::Rapier);
        ground(&mut w);
        let ghost = ball(&mut w, 2.0, 0.0);
        w.body_mut(ghost).settings.collisions = false;
        run(&mut w, 2.0);
        assert!(w.body(ghost).transform.position.y < -1.0, "falls through the ground");

        let mut w = World::new(Solver::Rapier);
        ground(&mut w);
        let b = ball(&mut w, 2.0, 0.0);
        w.settings.collisions = false;
        run(&mut w, 2.0);
        assert!(w.body(b).transform.position.y < -1.0, "master switch off");
    }

    #[test]
    fn restitution_sets_the_bounce() {
        let peak_after_bounce = |e: f64| {
            let mut w = World::new(Solver::Rapier);
            let g = ground(&mut w);
            w.body_mut(g).restitution = e;
            let b = ball(&mut w, 2.25, e); // falls 2 m before touching
            let mut bounced = false;
            let mut peak: f64 = 0.0;
            for _ in 0..360 {
                w.step(1.0 / 120.0);
                let body = w.body(b);
                if body.linear_velocity.y > 0.1 { bounced = true; }
                if bounced { peak = peak.max(body.transform.position.y - 0.25); }
            }
            peak
        };
        assert!(peak_after_bounce(0.0) < 0.05);
        let p = peak_after_bounce(1.0);
        assert!(p > 1.8 && p < 2.2, "elastic bounce returns near the drop height: {p}");
    }

    /// Rapier splits each step into substeps (4 by default), so its free-flight error is smaller than the
    /// native solver's g dt t / 2; both must sit within that bound of the exact parabola.
    #[test]
    fn free_flight_matches_the_exact_parabola_in_both_solvers() {
        let mut native = World::new(crate::Solver::Native);
        let mut rapier = World::new(Solver::Rapier);
        let launch = |w: &mut World| {
            let mut b = RigidBody::with_shape(at(0.0, 0.0), 2.0, Shape::Sphere { radius: 0.1 });
            b.linear_velocity = Vec3::new(3.0, 8.0, 1.0);
            w.add_body(b)
        };
        let (a, b) = (launch(&mut native), launch(&mut rapier));
        run(&mut native, 1.0);
        run(&mut rapier, 1.0);
        let exact = Vec3::new(3.0, 8.0 - 9.81 / 2.0, 1.0);
        let bound = 9.81 * (1.0 / 120.0) / 2.0 + 1e-9;
        for p in [native.body(a).transform.position, rapier.body(b).transform.position] {
            assert!((p - exact).length() <= bound, "{p:?} vs {exact:?}");
        }
        assert!((rapier.body(b).transform.position - exact).length() < (native.body(a).transform.position - exact).length());
    }

    #[test]
    fn edits_between_steps_and_removal_reach_rapier() {
        let mut w = World::new(Solver::Rapier);
        ground(&mut w);
        let b = ball(&mut w, 2.0, 0.0);
        let other = ball(&mut w, 5.0, 0.0);
        run(&mut w, 0.1);
        w.body_mut(b).transform.position = Vec3::new(3.0, 4.0, 0.0); // teleport
        w.body_mut(b).linear_velocity = Vec3::ZERO;
        w.step(1.0 / 120.0);
        assert!((w.body(b).transform.position.x - 3.0).abs() < 1e-9 && w.body(b).transform.position.y > 3.9);
        w.remove_body(other);
        run(&mut w, 3.0);
        assert!((w.body(b).transform.position.y - 0.25).abs() < 0.01, "still simulates after a removal");
    }

    #[test]
    fn a_stack_of_boxes_stays_up() {
        let mut w = World::new(Solver::Rapier);
        ground(&mut w);
        let boxes: Vec<_> = (0..3).map(|i| {
            w.add_body(RigidBody::with_shape(at(0.0, 0.25 + 0.5 * i as f64), 1.0, Shape::Cuboid { half_extents: Vec3::new(0.25, 0.25, 0.25) }))
        }).collect();
        run(&mut w, 3.0);
        let top = w.body(boxes[2]).transform.position;
        assert!((top.y - 1.25).abs() < 0.02 && top.x.abs() < 0.01, "top box at {top:?}");
    }
}
