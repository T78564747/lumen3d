//! Rigid bodies in a space (`World`), with per-object physics settings.
//! The native solver is ported from ReactPhysics3D `systems/DynamicsSystem.cpp`, `body/RigidBody.cpp`
//! and `PhysicsWorld::update()`; scenes with collisions use the rapier3d-f64 solver (`contacts`).
//! Bodies' origins are their centres of mass.
//!
//! Physics settings: every body has `BodySettings` (on/off switches per effect) and the world has
//! `WorldSettings` (master switches). An effect acts on a body only when both switches are on.

use crate::{Decimal, Quat, Transform, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyType {
    /// Never moves (the ground, walls).
    Static,
    /// Moved only by setting its velocity (e.g. an object held by the mouse); ignores forces and gravity.
    Kinematic,
    /// Moved by forces, gravity and impulses.
    Dynamic,
}

/// Quadratic air drag F = -0.5 * air_density * coefficient * area * |v| * v.
/// Not in ReactPhysics3D; it is the Lumen3D Session Spec's `Drag` rule (sphere: coefficient 0.47).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag { pub coefficient: Decimal, pub area: Decimal }

/// Collision shape, centred on the body's centre of mass. Needed for collisions (rapier solver).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Sphere { radius: Decimal },
    Cuboid { half_extents: Vec3 },
    /// Along the local y axis: a cylinder of half height `half_height` with hemispherical caps.
    Capsule { half_height: Decimal, radius: Decimal },
}

impl Shape {
    /// Principal moments of inertia of the solid shape with this mass.
    pub fn inertia(self, mass: Decimal) -> Vec3 {
        match self {
            Shape::Sphere { radius } => sphere_inertia(mass, radius),
            Shape::Cuboid { half_extents } => box_inertia(mass, half_extents),
            Shape::Capsule { half_height, radius } => {
                // Split the mass by volume between the cylinder and the two caps (one sphere).
                let (r, h) = (radius, 2.0 * half_height);
                let (v_cyl, v_sph) = (std::f64::consts::PI * r * r * h, 4.0 / 3.0 * std::f64::consts::PI * r * r * r);
                let (mc, ms) = (mass * v_cyl / (v_cyl + v_sph), mass * v_sph / (v_cyl + v_sph));
                let axial = mc * r * r / 2.0 + ms * 2.0 * r * r / 5.0;
                // Caps: each hemisphere's centre of mass sits 3r/8 from its flat face.
                let side = mc * (h * h / 12.0 + r * r / 4.0) + ms * (2.0 * r * r / 5.0 + h * h / 4.0 + 3.0 * h * r / 8.0);
                Vec3::new(side, axial, side)
            }
        }
    }
}

/// On/off physics switches for one object. All on by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodySettings {
    /// Off: the body is frozen where it is and ignores forces, impulses and collisions.
    pub simulate: bool,
    pub gravity: bool,
    /// Air drag (needs `RigidBody::drag` set).
    pub drag: bool,
    /// Linear and angular damping.
    pub damping: bool,
    /// Off: the body never turns.
    pub rotation: bool,
    /// Gyroscopic torque w x (I w), which makes lopsided bodies tumble correctly (native solver).
    pub gyroscopic: bool,
    /// Off: `apply_force`, `apply_torque` and `apply_impulse_at_point` are ignored (mouse pushes, blasts).
    pub external_forces: bool,
    /// Collides with other bodies (rapier solver only; needs `RigidBody::shape`).
    pub collisions: bool,
    /// Lorentz force q (E + v x B) from the world's fields on the body's charge.
    pub electromagnetism: bool,
}

impl Default for BodySettings {
    fn default() -> Self {
        Self { simulate: true, gravity: true, drag: true, damping: true, rotation: true, gyroscopic: true,
            external_forces: true, collisions: true, electromagnetism: true }
    }
}

/// Master switches for the whole space. All on by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldSettings { pub gravity: bool, pub drag: bool, pub damping: bool, pub collisions: bool, pub electromagnetism: bool }

impl Default for WorldSettings {
    fn default() -> Self { Self { gravity: true, drag: true, damping: true, collisions: true, electromagnetism: true } }
}

/// Fixed when the world is created (PRD §6.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Solver {
    /// Own semi-implicit Euler; no collisions.
    Native,
    /// rapier3d-f64; collisions between bodies that have shapes.
    Rapier,
}

/// What the solvers need from the world each step.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Environment {
    pub gravity: Vec3,
    pub air_density: Decimal,
    pub electric_field: Vec3,
    pub magnetic_field: Vec3,
    pub settings: WorldSettings,
}

/// Solid sphere inertia about its centre (rp3d `SphereShape`): 0.4 * m * r^2 on each axis.
pub fn sphere_inertia(mass: Decimal, radius: Decimal) -> Vec3 {
    let d = 0.4 * mass * radius * radius;
    Vec3::new(d, d, d)
}

/// Solid box inertia from its half extents (rp3d `BoxShape`).
pub fn box_inertia(mass: Decimal, half: Vec3) -> Vec3 {
    let (x, y, z) = (half.x * half.x, half.y * half.y, half.z * half.z);
    Vec3::new(y + z, x + z, x + y) * (mass / 3.0)
}

#[derive(Clone, Debug)]
pub struct RigidBody {
    pub body_type: BodyType,
    pub transform: Transform,
    pub linear_velocity: Vec3,
    pub angular_velocity: Vec3,
    /// Slows motion like friction with the air, per second (rp3d default 0).
    pub linear_damping: Decimal,
    pub angular_damping: Decimal,
    pub settings: BodySettings,
    pub drag: Option<Drag>,
    pub shape: Option<Shape>,
    /// Bounciness in collisions, 0..=1 (rapier default 0).
    pub restitution: Decimal,
    /// Coulomb friction coefficient in collisions (rapier default 0.5).
    pub friction: Decimal,
    /// Electric charge in coulombs.
    pub charge: Decimal,
    pub(crate) inv_mass: Decimal,
    pub(crate) inv_inertia_local: Vec3,
    pub(crate) force: Vec3,
    pub(crate) torque: Vec3,
    pub(crate) prev_transform: Transform,
}

impl RigidBody {
    fn new(body_type: BodyType, transform: Transform) -> Self {
        Self {
            body_type, transform, linear_velocity: Vec3::ZERO, angular_velocity: Vec3::ZERO,
            linear_damping: 0.0, angular_damping: 0.0, settings: BodySettings::default(), drag: None,
            shape: None, restitution: 0.0, friction: 0.5, charge: 0.0,
            inv_mass: 0.0, inv_inertia_local: Vec3::ZERO, force: Vec3::ZERO, torque: Vec3::ZERO,
            prev_transform: transform,
        }
    }

    /// `inertia_local`: resistance to spinning about each local axis, e.g. from `sphere_inertia`.
    pub fn dynamic(transform: Transform, mass: Decimal, inertia_local: Vec3) -> Self {
        let ok = |v: Decimal| v.is_finite() && v > 0.0;
        assert!(ok(mass), "mass must be positive and finite, got {mass}");
        assert!(ok(inertia_local.x) && ok(inertia_local.y) && ok(inertia_local.z),
            "inertia must be positive and finite, got {inertia_local:?}");
        let i = inertia_local;
        Self { inv_mass: 1.0 / mass, inv_inertia_local: Vec3::new(1.0 / i.x, 1.0 / i.y, 1.0 / i.z),
            ..Self::new(BodyType::Dynamic, transform) }
    }
    /// A dynamic body whose inertia comes from its collision shape.
    pub fn with_shape(transform: Transform, mass: Decimal, shape: Shape) -> Self {
        Self { shape: Some(shape), ..Self::dynamic(transform, mass, shape.inertia(mass)) }
    }
    /// Move the body to `t` at once (no interpolated sweep from where it was), e.g. when a user drags it.
    pub fn teleport(&mut self, t: Transform) { self.transform = t; self.prev_transform = t; }
    pub fn kinematic(transform: Transform) -> Self { Self::new(BodyType::Kinematic, transform) }
    pub fn fixed(transform: Transform) -> Self { Self::new(BodyType::Static, transform) }

    /// Infinite for static and kinematic bodies.
    pub fn mass(&self) -> Decimal { if self.inv_mass == 0.0 { Decimal::INFINITY } else { 1.0 / self.inv_mass } }

    /// I_world^-1 * v = R * (I_local^-1 (x) (R^-1 * v)): rp3d's computeWorldInertiaTensorInverse
    /// without building the 3x3 matrix.
    fn inv_inertia_world_mul(&self, v: Vec3) -> Vec3 {
        let q = self.transform.orientation;
        q * self.inv_inertia_local.mul_elem(q.inverse() * v)
    }

    /// Push at the centre of mass during the next step only (cleared after it, like rp3d).
    /// Call it from `World::advance`'s `before_step` so it is applied on every step.
    pub fn apply_force(&mut self, force: Vec3) {
        let p = self.transform.position;
        self.apply_force_at_point(force, p);
    }

    /// Push at a world point: off-centre pushes also spin the body (torque = r x F).
    pub fn apply_force_at_point(&mut self, force: Vec3, world_point: Vec3) {
        if !self.takes_external_forces() { return; }
        self.force = self.force + force;
        self.torque = self.torque + (world_point - self.transform.position).cross(force);
    }

    pub fn apply_torque(&mut self, torque: Vec3) {
        if !self.takes_external_forces() { return; }
        self.torque = self.torque + torque;
    }

    /// Instant change of momentum (a hit, a mouse throw). Impulse = force * duration.
    pub fn apply_impulse_at_point(&mut self, impulse: Vec3, world_point: Vec3) {
        if !self.takes_external_forces() { return; }
        self.linear_velocity = self.linear_velocity + impulse * self.inv_mass;
        if self.settings.rotation {
            let r = world_point - self.transform.position;
            self.angular_velocity = self.angular_velocity + self.inv_inertia_world_mul(r.cross(impulse));
        }
    }

    fn takes_external_forces(&self) -> bool {
        self.body_type == BodyType::Dynamic && self.settings.simulate && self.settings.external_forces
    }

    pub(crate) fn gravity_on(&self, env: &Environment) -> bool { env.settings.gravity && self.settings.gravity }
    pub(crate) fn damping_on(&self, env: &Environment) -> bool { env.settings.damping && self.settings.damping }
    pub(crate) fn em_on(&self, env: &Environment) -> bool {
        env.settings.electromagnetism && self.settings.electromagnetism && self.charge != 0.0
    }
    pub(crate) fn collisions_on(&self, env: &Environment) -> bool { env.settings.collisions && self.settings.collisions }

    pub(crate) fn drag_force(&self, env: &Environment) -> Vec3 {
        match self.drag {
            Some(d) if env.settings.drag && self.settings.drag => {
                // shortcut: explicit drag, unstable if 0.5*rho*Cd*A*|v|*dt/m nears 1 (very light, very fast bodies); upgrade to an implicit update if specs need that.
                let v = self.linear_velocity;
                v * (-0.5 * env.air_density * d.coefficient * d.area * v.length())
            }
            _ => Vec3::ZERO,
        }
    }

    /// Gyroscopic step by the implicit midpoint rule on Euler's equations in body axes:
    /// I (w2 - w1) + dt wm x (I wm) = 0, wm = (w1 + w2) / 2, solved by Newton iteration.
    /// The midpoint rule conserves quadratic invariants, so torque-free spin keeps |L| and the
    /// rotational energy exactly (to solver tolerance); the explicit form gains energy and blows up.
    fn gyroscopic(&self, w: Vec3, dt: Decimal) -> Vec3 {
        let q = self.transform.orientation;
        let inv = self.inv_inertia_local;
        let i = Vec3::new(1.0 / inv.x, 1.0 / inv.y, 1.0 / inv.z);
        let w1 = q.inverse() * w;
        let mut w2 = w1;
        for _ in 0..8 {
            let m = (w1 + w2) * 0.5;
            let im = i.mul_elem(m);
            let g = i.mul_elem(w2 - w1) + m.cross(im) * dt;
            // dg/dw2 = I + (dt/2) (skew(m) I - skew(I m))
            let h = 0.5 * dt;
            let mut j = vec![
                vec![i.x, h * (-m.z * i.y + im.z), h * (m.y * i.z - im.y)],
                vec![h * (m.z * i.x - im.z), i.y, h * (-m.x * i.z + im.x)],
                vec![h * (-m.y * i.x + im.y), h * (m.x * i.y - im.x), i.z],
            ];
            let mut d = vec![g.x, g.y, g.z];
            if crate::linalg::solve(&mut j, &mut d).is_err() { return w; }
            let step = Vec3::new(d[0], d[1], d[2]);
            w2 = w2 - step;
            if step.length() <= 1e-14 * w2.length().max(1e-300) { break; }
        }
        q * w2
    }

    /// Linear momentum m * v (zero for static and kinematic bodies).
    pub fn linear_momentum(&self) -> Vec3 {
        if self.inv_mass == 0.0 { Vec3::ZERO } else { self.linear_velocity * (1.0 / self.inv_mass) }
    }

    /// Angular momentum about the world origin: I_world * w + x * (m * v).
    pub fn angular_momentum(&self) -> Vec3 {
        if self.inv_mass == 0.0 { return Vec3::ZERO; }
        let q = self.transform.orientation;
        let i = self.inv_inertia_local;
        let spin = q * Vec3::new(1.0 / i.x, 1.0 / i.y, 1.0 / i.z).mul_elem(q.inverse() * self.angular_velocity);
        spin + self.transform.position.cross(self.linear_momentum())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BodyHandle(usize);

/// Most simulated time `advance` catches up in one call, so a long pause (breakpoint,
/// laptop asleep) does not freeze the app running thousands of steps.
const MAX_CATCH_UP: Decimal = 0.25;

pub struct World {
    /// rp3d default: (0, -9.81, 0) m/s^2.
    pub gravity: Vec3,
    /// kg/m^3 (sea-level air); only used by bodies with `drag`.
    pub air_density: Decimal,
    /// Uniform electric field, V/m, acting on charged bodies.
    pub electric_field: Vec3,
    /// Uniform magnetic field, T, acting on charged bodies.
    pub magnetic_field: Vec3,
    /// Master physics switches for every body in the space.
    pub settings: WorldSettings,
    /// Seconds per step used by `advance`.
    pub fixed_dt: Decimal,
    bodies: Vec<Option<RigidBody>>, // None = removed; keeps other handles valid
    accumulator: Decimal,
    rapier: Option<Box<crate::contacts::RapierBackend>>,
}

impl Default for World {
    fn default() -> Self { Self::new(Solver::Native) }
}

impl World {
    pub fn new(solver: Solver) -> Self {
        Self { gravity: Vec3::new(0.0, -9.81, 0.0), air_density: 1.225, electric_field: Vec3::ZERO, magnetic_field: Vec3::ZERO,
            settings: WorldSettings::default(), fixed_dt: 1.0 / 120.0, // PRD §6.2.5
            bodies: Vec::new(), accumulator: 0.0,
            rapier: (solver == Solver::Rapier).then(|| Box::new(crate::contacts::RapierBackend::new())) }
    }

    pub fn solver(&self) -> Solver { if self.rapier.is_some() { Solver::Rapier } else { Solver::Native } }

    pub(crate) fn environment(&self) -> Environment {
        Environment { gravity: self.gravity, air_density: self.air_density, electric_field: self.electric_field,
            magnetic_field: self.magnetic_field, settings: self.settings }
    }

    pub fn add_body(&mut self, body: RigidBody) -> BodyHandle {
        self.bodies.push(Some(body));
        BodyHandle(self.bodies.len() - 1)
    }
    /// Panics if the body was removed.
    pub fn body(&self, h: BodyHandle) -> &RigidBody { self.bodies[h.0].as_ref().expect("body was removed") }
    pub fn body_mut(&mut self, h: BodyHandle) -> &mut RigidBody { self.bodies[h.0].as_mut().expect("body was removed") }
    /// Takes the body out of the world; its handle must not be used again.
    pub fn remove_body(&mut self, h: BodyHandle) -> RigidBody { self.bodies[h.0].take().expect("body was removed") }
    pub fn bodies(&self) -> impl Iterator<Item = (BodyHandle, &RigidBody)> {
        self.bodies.iter().enumerate().filter_map(|(i, b)| b.as_ref().map(|b| (BodyHandle(i), b)))
    }
    pub fn bodies_mut(&mut self) -> impl Iterator<Item = (BodyHandle, &mut RigidBody)> {
        self.bodies.iter_mut().enumerate().filter_map(|(i, b)| b.as_mut().map(|b| (BodyHandle(i), b)))
    }

    /// One step of `dt` seconds. Native solver, in rp3d's order: forces, gravity, fields and damping
    /// change velocities, then velocities move positions (semi-implicit Euler).
    pub fn step(&mut self, dt: Decimal) {
        let env = self.environment();
        if let Some(backend) = self.rapier.as_mut() {
            backend.step(&mut self.bodies, &env, dt);
            return;
        }
        for b in self.bodies.iter_mut().flatten() {
            b.prev_transform = b.transform;
            if b.body_type == BodyType::Static || !b.settings.simulate {
                b.force = Vec3::ZERO;
                b.torque = Vec3::ZERO;
                continue;
            }
            if b.body_type == BodyType::Dynamic {
                let mut accel = (b.force + b.drag_force(&env)) * b.inv_mass;
                if b.gravity_on(&env) { accel = accel + env.gravity; }
                let em = b.em_on(&env);
                if em { accel = accel + env.electric_field * (b.charge * b.inv_mass); }
                if em && env.magnetic_field != Vec3::ZERO {
                    // Boris: half kick, rotation about B, half kick (exact speed in a pure magnetic field).
                    let half = accel * (dt / 2.0);
                    let v_minus = b.linear_velocity + half;
                    let t = env.magnetic_field * (b.charge * b.inv_mass * dt / 2.0);
                    let s = t * (2.0 / (1.0 + t.dot(t)));
                    b.linear_velocity = v_minus + (v_minus + v_minus.cross(t)).cross(s) + half;
                } else {
                    b.linear_velocity = b.linear_velocity + accel * dt;
                }
                let mut w = b.angular_velocity + b.inv_inertia_world_mul(b.torque) * dt;
                if b.settings.gyroscopic { w = b.gyroscopic(w, dt); }
                b.angular_velocity = w;
                if b.damping_on(&env) {
                    // Damping: v * e^(-c*dt), with rp3d's Pade approximation e^(-x) ~ 1 / (1 + x)
                    b.linear_velocity = b.linear_velocity * (1.0 / (1.0 + b.linear_damping * dt));
                    b.angular_velocity = b.angular_velocity * (1.0 / (1.0 + b.angular_damping * dt));
                }
            }
            if !b.settings.rotation { b.angular_velocity = Vec3::ZERO; }
            let w = b.angular_velocity;
            let q = b.transform.orientation;
            b.transform.position = b.transform.position + b.linear_velocity * dt;
            // dq/dt = 0.5 * (0, w) * q
            b.transform.orientation = (q + Quat { x: w.x, y: w.y, z: w.z, w: 0.0 } * q * (0.5 * dt)).normalized();
            b.force = Vec3::ZERO;
            b.torque = Vec3::ZERO;
        }
    }

    /// Native solver only: step by dt as two dt/2 steps and return an error estimate on position (largest
    /// body difference from a single dt step; the integrator is first order, so the difference itself).
    /// Forces applied before the call act on both halves.
    pub fn step_with_error(&mut self, dt: Decimal) -> Decimal {
        assert!(self.rapier.is_none(), "step_with_error is for the native solver");
        let forces: Vec<Option<(Vec3, Vec3)>> = self.bodies.iter().map(|b| b.as_ref().map(|b| (b.force, b.torque))).collect();
        let mut full = World { rapier: None, bodies: self.bodies.clone(), ..*self };
        full.step(dt);
        self.step(dt / 2.0);
        for (b, f) in self.bodies.iter_mut().zip(&forces) {
            if let (Some(b), Some((force, torque))) = (b.as_mut(), f) { b.force = *force; b.torque = *torque; }
        }
        let start: Vec<Option<Transform>> = self.bodies.iter().map(|b| b.as_ref().map(|b| b.prev_transform)).collect();
        self.step(dt / 2.0);
        for (b, s) in self.bodies.iter_mut().zip(start) { if let (Some(b), Some(s)) = (b.as_mut(), s) { b.prev_transform = s; } }
        self.bodies.iter().zip(&full.bodies).filter_map(|(a, b)| Some((a.as_ref()?.transform.position - b.as_ref()?.transform.position).length()))
            .fold(0.0, Decimal::max)
    }

    /// Call once per rendered frame with the frame's duration. Runs as many `fixed_dt` steps as
    /// fit (the rest carries over), calling `before_step` before each one: apply forces there.
    /// Returns how far (0..1) time is into the next step, for `interpolated_transform`.
    pub fn advance(&mut self, frame_dt: Decimal, mut before_step: impl FnMut(&mut World)) -> Decimal {
        assert!(self.fixed_dt > 0.0, "fixed_dt must be positive");
        self.accumulator = (self.accumulator + frame_dt.max(0.0)).min(MAX_CATCH_UP);
        while self.accumulator >= self.fixed_dt {
            before_step(self);
            self.step(self.fixed_dt);
            self.accumulator -= self.fixed_dt;
        }
        self.accumulator / self.fixed_dt
    }

    /// Where to draw a body: between its last two steps, so motion is smooth at any frame rate.
    pub fn interpolated_transform(&self, h: BodyHandle, alpha: Decimal) -> Transform {
        let b = self.body(h);
        let (a, c) = (b.prev_transform, b.transform);
        Transform { position: a.position + (c.position - a.position) * alpha,
            orientation: a.orientation.nlerp(c.orientation, alpha) }
    }
}

#[cfg(test)]
mod tests {
    //! Checked against known physics answers (PRD section 10).
    use super::*;
    use std::f64::consts::PI;

    const G: Decimal = 9.81;
    fn at(x: Decimal, y: Decimal, z: Decimal) -> Transform { Transform { position: Vec3::new(x, y, z), orientation: Quat::IDENTITY } }
    fn ball(world: &mut World, pos: Transform) -> BodyHandle {
        world.add_body(RigidBody::dynamic(pos, 1.0, sphere_inertia(1.0, 0.1)))
    }

    #[test]
    fn free_fall_matches_analytic() {
        let mut w = World::default();
        let h = ball(&mut w, at(0.0, 100.0, 0.0));
        let (dt, n) = (1.0 / 60.0, 60);
        for _ in 0..n { w.step(dt); }
        let b = w.body(h);
        assert!((b.linear_velocity.y + G).abs() < 1e-4, "v = -g t exactly");
        // Semi-implicit Euler: y = y0 - g dt^2 n(n+1)/2, within g*dt*t/2 of y0 - g t^2 / 2
        let nf = n as Decimal;
        assert!((b.transform.position.y - (100.0 - G * dt * dt * nf * (nf + 1.0) / 2.0)).abs() < 1e-3);
        assert!((b.transform.position.y - (100.0 - G / 2.0)).abs() < 0.5 * G * dt + 1e-3);
    }

    #[test]
    fn projectile_range_without_drag() {
        let mut w = World::default();
        let h = ball(&mut w, at(0.0, 0.0, 0.0));
        let v0: Decimal = 20.0;
        w.body_mut(h).linear_velocity = Vec3::new(v0 * (PI / 4.0).cos(), v0 * (PI / 4.0).sin(), 0.0);
        loop {
            w.step(1.0 / 240.0);
            if w.body(h).transform.position.y < 0.0 { break; }
        }
        let range = v0 * v0 / G;
        assert!((w.body(h).transform.position.x - range).abs() / range < 0.01);
    }

    #[test]
    fn drag_reaches_terminal_velocity() {
        let mut w = World::default();
        let (m, r): (Decimal, Decimal) = (0.5, 0.1);
        let drag = Drag { coefficient: 0.47, area: PI * r * r };
        let h = w.add_body(RigidBody { drag: Some(drag), ..RigidBody::dynamic(at(0.0, 0.0, 0.0), m, sphere_inertia(m, r)) });
        for _ in 0..(30 * 60) { w.step(1.0 / 60.0); }
        let terminal = (2.0 * m * G / (w.air_density * drag.coefficient * drag.area)).sqrt();
        assert!((-w.body(h).linear_velocity.y - terminal).abs() / terminal < 0.005);
    }

    /// Verification: error vs the exact solution v(t) = vt * tanh(g t / vt) must halve when dt halves
    /// (the integrator is first order). A wrong formula would break the ratio, not just the size.
    #[test]
    fn drag_fall_converges_at_first_order() {
        let (m, r): (Decimal, Decimal) = (0.5, 0.1);
        let drag = Drag { coefficient: 0.47, area: PI * r * r };
        let t_end: Decimal = 2.0;
        let error = |steps: usize| {
            let mut w = World::default();
            let h = w.add_body(RigidBody { drag: Some(drag), ..RigidBody::dynamic(at(0.0, 0.0, 0.0), m, sphere_inertia(m, r)) });
            for _ in 0..steps { w.step(t_end / steps as Decimal); }
            let vt = (2.0 * m * G / (w.air_density * drag.coefficient * drag.area)).sqrt();
            (-w.body(h).linear_velocity.y - vt * (G * t_end / vt).tanh()).abs()
        };
        let (e1, e2, e3) = (error(100), error(200), error(400));
        for ratio in [e1 / e2, e2 / e3] {
            assert!((1.9..2.1).contains(&ratio), "convergence ratio {ratio} (errors {e1:e}, {e2:e}, {e3:e})");
        }
    }

    #[test]
    fn damping_matches_rp3d_pade_formula() {
        let mut w = World { gravity: Vec3::ZERO, ..World::default() };
        let h = ball(&mut w, at(0.0, 0.0, 0.0));
        let (c, dt): (Decimal, Decimal) = (0.5, 1.0 / 60.0);
        w.body_mut(h).linear_damping = c;
        w.body_mut(h).linear_velocity = Vec3::new(10.0, 0.0, 0.0);
        for _ in 0..60 { w.step(dt); }
        let vx = w.body(h).linear_velocity.x;
        assert!((vx - 10.0 * (1.0 / (1.0 + c * dt)).powi(60)).abs() < 1e-4);
        assert!((vx - 10.0 * (-c).exp()).abs() / vx < 0.01, "close to the exact v0 e^(-ct)");
    }

    #[test]
    fn torque_spins_up_box() {
        let mut w = World::default();
        let i = box_inertia(2.0, Vec3::new(0.5, 0.5, 0.5));
        assert!((i.z - 1.0 / 3.0).abs() < 1e-6);
        let h = w.add_body(RigidBody::dynamic(at(0.0, 0.0, 0.0), 2.0, i));
        for _ in 0..60 {
            w.body_mut(h).apply_torque(Vec3::new(0.0, 0.0, 1.0));
            w.step(1.0 / 60.0);
        }
        assert!((w.body(h).angular_velocity.z - 3.0).abs() < 1e-3, "w = torque / I * t");
    }

    #[test]
    fn free_spin_turns_by_omega_t() {
        let mut w = World::default();
        let h = ball(&mut w, at(0.0, 0.0, 0.0));
        w.body_mut(h).angular_velocity = Vec3::new(0.0, PI, 0.0);
        for _ in 0..60 { w.step(1.0 / 60.0); }
        let q = w.body(h).transform.orientation;
        assert!((q.dot(q) - 1.0).abs() < 1e-5, "orientation stays a unit quaternion");
        assert!(((q * Vec3::new(1.0, 0.0, 0.0)) - Vec3::new(-1.0, 0.0, 0.0)).length() < 1e-2, "half a turn in 1 s");
    }

    #[test]
    fn off_centre_impulse_moves_and_spins() {
        let mut w = World::default();
        let h = w.add_body(RigidBody::dynamic(at(0.0, 0.0, 0.0), 1.0, sphere_inertia(1.0, 1.0)));
        w.body_mut(h).apply_impulse_at_point(Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0));
        let b = w.body(h);
        assert_eq!(b.linear_velocity, Vec3::new(0.0, 0.0, 1.0));
        assert!((b.angular_velocity - Vec3::new(0.0, -2.5, 0.0)).length() < 1e-6, "w = I^-1 (r x J)");
    }

    #[test]
    fn spring_oscillator_keeps_its_period() {
        let mut w = World { gravity: Vec3::ZERO, ..World::default() };
        let h = ball(&mut w, at(1.0, 0.0, 0.0));
        let (k, dt): (Decimal, Decimal) = (4.0, 1.0 / 240.0); // m = 1, so period = 2 pi / sqrt(k) = pi
        for _ in 0..(PI / dt).round() as usize {
            let x = w.body(h).transform.position;
            w.body_mut(h).apply_force(x * -k);
            w.step(dt);
        }
        assert!((w.body(h).transform.position.x - 1.0).abs() < 0.01, "back to the start after one period");
    }

    #[test]
    fn advance_runs_fixed_steps_and_carries_the_rest() {
        let mut w = World { fixed_dt: 1.0 / 64.0, ..World::default() };
        // A kinematic body moving 64 m/s advances exactly 1 m per step, so x counts steps.
        let h = w.add_body(RigidBody { linear_velocity: Vec3::new(64.0, 0.0, 0.0), ..RigidBody::kinematic(at(0.0, 0.0, 0.0)) });
        let mut calls = 0;
        let alpha = w.advance(3.0 / 128.0, |_| calls += 1);
        assert_eq!((w.body(h).transform.position.x, calls, alpha), (1.0, 1, 0.5));
        assert_eq!(w.interpolated_transform(h, alpha).position.x, 0.5);
        assert_eq!(w.advance(1.0 / 128.0, |_| calls += 1), 0.0);
        assert_eq!((w.body(h).transform.position.x, calls), (2.0, 2));
        w.advance(10.0, |_| {});
        assert_eq!(w.body(h).transform.position.x, 2.0 + MAX_CATCH_UP * 64.0, "long pauses are capped");
    }

    #[test]
    fn advance_callback_forces_apply_every_step() {
        let mut w = World { gravity: Vec3::ZERO, fixed_dt: 1.0 / 64.0, ..World::default() };
        let h = ball(&mut w, at(0.0, 0.0, 0.0));
        w.advance(0.125, |w| w.body_mut(h).apply_force(Vec3::new(2.0, 0.0, 0.0)));
        assert!((w.body(h).linear_velocity.x - 0.25).abs() < 1e-6, "v = F/m * t over 8 steps");
    }

    #[test]
    fn kinematic_ignores_gravity_and_static_never_moves() {
        let mut w = World::default();
        let k = w.add_body(RigidBody { linear_velocity: Vec3::new(1.0, 0.0, 0.0), ..RigidBody::kinematic(at(0.0, 0.0, 0.0)) });
        let s = w.add_body(RigidBody { linear_velocity: Vec3::new(1.0, 0.0, 0.0), ..RigidBody::fixed(at(0.0, 0.0, 0.0)) });
        w.body_mut(k).apply_force(Vec3::new(0.0, 100.0, 0.0));
        for _ in 0..60 { w.step(1.0 / 60.0); }
        assert!((w.body(k).transform.position - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-4);
        assert_eq!(w.body(s).transform.position, Vec3::ZERO);
        assert_eq!(w.body(k).mass(), Decimal::INFINITY);
    }

    #[test]
    #[should_panic(expected = "mass must be positive")]
    fn rejects_zero_mass() {
        RigidBody::dynamic(at(0.0, 0.0, 0.0), 0.0, Vec3::new(1.0, 1.0, 1.0));
    }
}

#[cfg(test)]
mod settings_tests {
    //! Every physics switch, per body and as a world master switch.
    use super::*;
    use std::f64::consts::PI;

    fn at(x: Decimal, y: Decimal) -> Transform { Transform { position: Vec3::new(x, y, 0.0), orientation: Quat::IDENTITY } }
    fn ball(w: &mut World, x: Decimal) -> BodyHandle { w.add_body(RigidBody::with_shape(at(x, 10.0), 1.0, Shape::Sphere { radius: 0.1 })) }
    fn run(w: &mut World, seconds: Decimal) { for _ in 0..(seconds * 120.0) as usize { w.step(1.0 / 120.0); } }

    #[test]
    fn gravity_switch_per_body_and_for_the_world() {
        let mut w = World::default();
        let (falls, floats) = (ball(&mut w, 0.0), ball(&mut w, 1.0));
        w.body_mut(floats).settings.gravity = false;
        run(&mut w, 1.0);
        assert!(w.body(falls).transform.position.y < 6.0);
        assert_eq!(w.body(floats).transform.position.y, 10.0);
        w.settings.gravity = false; // master switch: now nothing accelerates
        let v = w.body(falls).linear_velocity;
        run(&mut w, 1.0);
        assert_eq!(w.body(falls).linear_velocity, v);
    }

    #[test]
    fn simulate_off_freezes_the_body() {
        let mut w = World::default();
        let h = ball(&mut w, 0.0);
        w.body_mut(h).settings.simulate = false;
        w.body_mut(h).apply_impulse_at_point(Vec3::new(5.0, 0.0, 0.0), Vec3::new(0.0, 10.0, 0.0));
        run(&mut w, 1.0);
        assert_eq!(w.body(h).transform, at(0.0, 10.0));
        assert_eq!(w.body(h).linear_velocity, Vec3::ZERO);
    }

    #[test]
    fn rotation_off_stops_spin_from_off_centre_hits() {
        let mut w = World { settings: WorldSettings { gravity: false, ..WorldSettings::default() }, ..World::default() };
        let h = ball(&mut w, 0.0);
        w.body_mut(h).settings.rotation = false;
        w.body_mut(h).apply_impulse_at_point(Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.1, 10.0, 0.0));
        run(&mut w, 0.5);
        assert_eq!(w.body(h).angular_velocity, Vec3::ZERO);
        assert_eq!(w.body(h).transform.orientation, Quat::IDENTITY);
        assert!((w.body(h).linear_velocity.z - 1.0).abs() < 1e-12, "it still moves");
    }

    #[test]
    fn external_forces_off_ignores_pushes() {
        let mut w = World::default();
        let h = ball(&mut w, 0.0);
        w.body_mut(h).settings.external_forces = false;
        w.body_mut(h).apply_force(Vec3::new(100.0, 0.0, 0.0));
        w.body_mut(h).apply_impulse_at_point(Vec3::new(100.0, 0.0, 0.0), Vec3::new(0.0, 10.0, 0.0));
        run(&mut w, 0.5);
        assert_eq!(w.body(h).linear_velocity.x, 0.0);
    }

    #[test]
    fn drag_and_damping_switches() {
        let mut w = World::default();
        let h = ball(&mut w, 0.0);
        w.body_mut(h).drag = Some(Drag { coefficient: 0.47, area: PI * 0.01 });
        w.body_mut(h).linear_damping = 1.0;
        w.body_mut(h).settings.drag = false;
        w.settings.damping = false;
        run(&mut w, 1.0);
        assert!((w.body(h).linear_velocity.y + 9.81).abs() < 1e-9, "no drag, no damping: v = -g t");
        w.settings.damping = true;
        w.body_mut(h).settings.drag = true;
        let before = w.body(h).linear_velocity.y;
        run(&mut w, 1.0);
        assert!(w.body(h).linear_velocity.y > before - 9.81 + 1.0, "drag and damping now slow it");
    }

    #[test]
    fn charged_body_circles_in_a_magnetic_field_unless_switched_off() {
        let mut w = World::default();
        w.settings.gravity = false;
        w.magnetic_field = Vec3::new(0.0, 0.0, 2.0);
        let (q, m, v) = (1.0, 1.0, 3.0);
        let mut b = RigidBody::with_shape(at(0.0, 0.0), m, Shape::Sphere { radius: 0.1 });
        b.charge = q;
        b.linear_velocity = Vec3::new(v, 0.0, 0.0);
        let h = w.add_body(b.clone());
        b.settings.electromagnetism = false;
        let off = w.add_body(b);
        let period = 2.0 * PI * m / (q * 2.0);
        let steps = 2000;
        for _ in 0..steps { w.step(period / steps as Decimal); }
        let r = m * v / (q * 2.0);
        assert!(w.body(h).transform.position.length() < 1e-3 * r, "full circle back to the start");
        assert!(((w.body(h).linear_velocity.length() - v) / v).abs() < 1e-12, "magnetic force does no work");
        assert!((w.body(off).transform.position.x - v * period).abs() < 1e-9, "switched off: straight line");
    }

    /// Dzhanibekov effect: spin about the intermediate axis is unstable and flips, while angular momentum
    /// stays fixed in space. Without the gyroscopic term the body never flips (wrong).
    #[test]
    fn gyroscopic_term_conserves_angular_momentum_and_flips_the_intermediate_axis() {
        let run = |gyro: bool| {
            let mut w = World::default();
            w.settings.gravity = false;
            let mut b = RigidBody::with_shape(at(0.0, 0.0), 1.0, Shape::Cuboid { half_extents: Vec3::new(0.5, 0.25, 0.1) });
            b.angular_velocity = Vec3::new(0.01, 5.0, 0.01); // y is the intermediate axis
            b.settings.gyroscopic = gyro;
            let h = w.add_body(b);
            let l0 = w.body(h).angular_momentum();
            let mut flipped = false;
            for _ in 0..2400 {
                w.step(1.0 / 240.0);
                let wb = w.body(h).transform.orientation.inverse() * w.body(h).angular_velocity;
                if wb.y < 0.0 { flipped = true; }
            }
            ((w.body(h).angular_momentum() - l0).length() / l0.length(), flipped)
        };
        let (drift, flipped) = run(true);
        assert!(drift < 0.02, "angular momentum drifted {:.2}%", drift * 100.0);
        assert!(flipped, "spin about the intermediate axis should flip");
        assert!(!run(false).1, "without the term the flip is missed");
    }

    #[test]
    fn step_error_estimate_matches_free_fall_error() {
        let mut w = World::default();
        let h = ball(&mut w, 0.0);
        w.body_mut(h).linear_velocity = Vec3::new(0.0, 3.0, 0.0);
        let dt = 0.01;
        let est = w.step_with_error(dt);
        let exact = 10.0 + 3.0 * dt - 9.81 * dt * dt / 2.0;
        let truth = (w.body(h).transform.position.y - exact).abs();
        assert!(est > 0.5 * truth && est < 2.5 * truth, "estimate {est:e} vs true {truth:e}");
        assert_eq!(w.body(h).prev_transform.position.y, 10.0, "interpolation still spans the whole step");
    }

    #[test]
    fn capsule_inertia_reduces_to_sphere_and_grows_with_length() {
        let s = Shape::Capsule { half_height: 0.0, radius: 0.5 }.inertia(2.0);
        let sphere = sphere_inertia(2.0, 0.5);
        assert!((s - sphere).length() < 1e-12);
        let long = Shape::Capsule { half_height: 2.0, radius: 0.5 }.inertia(2.0);
        assert!(long.x > long.y, "harder to tumble end over end than to spin about its axis");
    }
}
