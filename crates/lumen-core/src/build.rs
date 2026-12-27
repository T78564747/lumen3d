//! Spec -> simulation: turns a validated Session into a `lumen-sim` space (mechanics archetype).
//!
//! Rule meanings: `Gravity(g)` pulls down at g m/s^2 (no rule = no gravity); `Drag { coeff }` gives every
//! movable body quadratic drag with an area from its shape; `Spring` and `Coulomb` are forces applied
//! every physics step; `Collision` selects the rapier solver and supplies default restitution and friction.
//! Param values reach the scene through `bindings`, converted to SI with the slider's unit; launch speeds
//! are applied before launch angles, so the result does not depend on param names.

use crate::spec::*;
use crate::units;
use crate::validate::{self, BodyProp, Issue, Target, WorldProp};
use lumen_sim::report::Grade;
use lumen_sim::{BodyHandle, BodySettings, Drag, Quat, RigidBody, Shape, Solver, Transform, Vec3, World, WorldSettings};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamValue { Number(f64), Switch(bool), Choice(usize) }

/// Each param's default value.
pub fn defaults(s: &Session) -> BTreeMap<String, ParamValue> {
    s.params.iter().map(|p| (p.name().to_string(), match p {
        Param::Slider { default, .. } => ParamValue::Number(*default),
        Param::Toggle { default, .. } => ParamValue::Switch(*default),
        Param::Choice { default, .. } => ParamValue::Choice(*default),
    })).collect()
}

#[derive(Debug, PartialEq)]
pub enum BuildError {
    Invalid(Vec<Issue>),
    /// Valid Spec features this builder cannot simulate yet.
    Unsupported(Vec<String>),
    BadParam(String),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildError::Invalid(issues) => { for i in issues { writeln!(f, "{}: {}", i.path, i.message)?; } Ok(()) }
            BuildError::Unsupported(what) => write!(f, "not supported yet: {}", what.join(", ")),
            BuildError::BadParam(m) => write!(f, "{m}"),
        }
    }
}

#[derive(Clone, Debug)]
struct Spring { a: BodyHandle, b: BodyHandle, k: f64, rest: f64 }

/// A rigid rod between two bodies, enforced by projection before every fixed step.
#[derive(Clone, Debug)]
struct Rod { a: BodyHandle, b: BodyHandle, length: f64 }

/// A particle cloud (PRD §6.3.4 P0): point masses under world gravity that bounce off the floor (y = 0).
#[derive(Clone, Debug)]
pub struct ParticleRun {
    pub id: String,
    pub positions: Vec<Vec3>,
    pub velocities: Vec<Vec3>,
}

impl ParticleRun {
    const RESTITUTION: f64 = 0.6;

    /// Point emitters spray upward in a 35-degree cone at 2-5 m/s; box emitters fill the box at rest.
    fn new(id: String, count: u32, emitter: &Emitter, seed: u64) -> Self {
        let mut rng = lumen_sim::Rng::new(seed ^ id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)));
        let (mut positions, mut velocities) = (Vec::new(), Vec::new());
        for _ in 0..count {
            match emitter {
                Emitter::Point(c) => {
                    let (phi, tilt, speed) = (rng.uniform() * std::f64::consts::TAU, rng.uniform() * 35f64.to_radians(), 2.0 + 3.0 * rng.uniform());
                    positions.push(v3(*c));
                    velocities.push(Vec3::new(tilt.sin() * phi.cos(), tilt.cos(), tilt.sin() * phi.sin()) * speed);
                }
                Emitter::Box { min, max } => {
                    let mut p = [0.0; 3];
                    for k in 0..3 { p[k] = min[k] + (max[k] - min[k]) * rng.uniform(); }
                    positions.push(v3(p));
                    velocities.push(Vec3::ZERO);
                }
            }
        }
        Self { id, positions, velocities }
    }

    fn step(&mut self, dt: f64, gravity: Vec3, floor: bool) {
        for (p, v) in self.positions.iter_mut().zip(&mut self.velocities) {
            *v = *v + gravity * dt;
            *p = *p + *v * dt;
            if floor && p.y < 0.0 { p.y = -p.y * Self::RESTITUTION; v.y = -v.y * Self::RESTITUTION; }
        }
    }
}

/// A running wave demonstration: its setup (with bound params applied) and, for a string, the solver.
#[derive(Clone, Debug)]
pub struct WaveRun {
    pub id: String,
    pub setup: WaveSetup,
    /// The leapfrog solver for `WaveSetup::String` (199 interior points).
    pub string: Option<lumen_sim::waves::WaveString>,
    pub time: f64,
}

impl WaveRun {
    fn new(id: String, setup: WaveSetup) -> Self {
        let string = match &setup {
            WaveSetup::String { length, mode, speed } => {
                let mut w = lumen_sim::waves::WaveString::new(*length, 199, *speed);
                let (l, m) = (*length, *mode);
                w.pluck(|x| (m * std::f64::consts::PI * x / l).sin());
                Some(w)
            }
            _ => None,
        };
        Self { id, setup, string, time: 0.0 }
    }

    /// Advance by dt, sub-stepping the string to stay within its stability limit (c dt / dx <= 0.9).
    pub fn advance(&mut self, dt: f64) {
        self.time += dt;
        if let (Some(w), WaveSetup::String { length, speed, .. }) = (self.string.as_mut(), &self.setup) {
            let dx = length / 200.0;
            let n = (dt * speed / (0.9 * dx)).ceil().max(1.0) as usize;
            for _ in 0..n { w.step(dt / n as f64).expect("sub-steps keep the Courant number below 1"); }
        }
    }
}

/// A running scene built from a Spec.
pub struct Scene {
    pub world: World,
    /// Body id -> handle, in Spec order.
    pub bodies: Vec<(String, BodyHandle)>,
    pub solver: SolverChoice,
    pub grade: Grade,
    /// Wave demonstrations (PRD §6.2.3), in Spec order.
    pub waves: Vec<WaveRun>,
    /// Particle clouds, in Spec order.
    pub particles: Vec<ParticleRun>,
    /// Equations from documents (equation-to-simulation), in Spec order.
    pub equations: Vec<crate::equation::EquationRun>,
    /// Models on lumen-sim's verified solvers (gas, circuit, reactions, wave packet), in Spec order.
    pub models: Vec<crate::model::ModelRun>,
    springs: Vec<Spring>,
    rods: Vec<Rod>,
    coulomb: Option<f64>,
}

impl Scene {
    pub fn handle(&self, id: &str) -> Option<BodyHandle> { self.bodies.iter().find(|(i, _)| i == id).map(|(_, h)| *h) }

    /// Advance by one rendered frame (fixed steps inside); returns the interpolation fraction.
    pub fn advance(&mut self, frame_dt: f64) -> f64 {
        for w in &mut self.waves { w.advance(frame_dt.clamp(0.0, 0.1)); }
        for e in &mut self.equations { e.advance(frame_dt); }
        for m in &mut self.models { m.advance(frame_dt); }
        let (springs, rods, coulomb, handles, particles) = (&self.springs, &self.rods, self.coulomb, &self.bodies, &mut self.particles);
        self.world.advance(frame_dt, |w| {
            apply_forces(w, springs, coulomb, handles);
            enforce_rods(w, rods);
            let (g, floor) = (if w.settings.gravity { w.gravity } else { Vec3::ZERO }, w.settings.collisions);
            for p in particles.iter_mut() { p.step(w.fixed_dt, g, floor); }
        })
    }

    /// A stable hash of the simulation state (PRD §6.2.5, `get_state.state_hash`): FNV-1a over the exact
    /// bits of every body's position, orientation and velocities, in Spec order. Equal hashes mean
    /// bit-identical states; it is stable across Rust versions (unlike `std`'s hasher).
    pub fn state_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |x: f64| for b in x.to_bits().to_le_bytes() { h ^= b as u64; h = h.wrapping_mul(0x0000_0100_0000_01b3); };
        for (_, handle) in &self.bodies {
            let b = self.world.body(*handle);
            let (t, v, w) = (b.transform, b.linear_velocity, b.angular_velocity);
            for x in [t.position.x, t.position.y, t.position.z, t.orientation.x, t.orientation.y, t.orientation.z, t.orientation.w, v.x, v.y, v.z, w.x, w.y, w.z] { eat(x); }
        }
        for p in &self.particles { for (a, b) in p.positions.iter().zip(&p.velocities) { for x in [a.x, a.y, a.z, b.x, b.y, b.z] { eat(x); } } }
        for e in &self.equations { eat(e.time()); for x in e.state() { eat(x); } }
        for m in &self.models { for x in m.state() { eat(x); } }
        for w in &self.waves {
            eat(w.time);
            if let Some(s) = &w.string { for &u in s.displacement() { eat(u); } }
        }
        h
    }

    /// One fixed step of `dt`.
    pub fn step(&mut self, dt: f64) {
        apply_forces(&mut self.world, &self.springs, self.coulomb, &self.bodies);
        enforce_rods(&mut self.world, &self.rods);
        let (g, floor) = (if self.world.settings.gravity { self.world.gravity } else { Vec3::ZERO }, self.world.settings.collisions);
        for p in &mut self.particles { p.step(dt, g, floor); }
        self.world.step(dt);
        for w in &mut self.waves { w.advance(dt); }
    }
}

/// Put each rod's ends back at its length and remove their relative velocity along it, sharing the
/// correction by inverse mass (a fixed end does not move). Done before each step, so the drift a step
/// adds (order v² dt² / L) never accumulates.
fn enforce_rods(w: &mut World, rods: &[Rod]) {
    for r in rods {
        let inv = |b: &RigidBody| if b.body_type == lumen_sim::BodyType::Dynamic { 1.0 / b.mass() } else { 0.0 };
        let (wa, wb) = (inv(w.body(r.a)), inv(w.body(r.b)));
        if wa + wb == 0.0 { continue; }
        let (pa, pb) = (w.body(r.a).transform.position, w.body(r.b).transform.position);
        let d = pb - pa;
        let len = d.length();
        if len < 1e-12 { continue; }
        let n = d * (1.0 / len);
        let (fa, fb) = (wa / (wa + wb), wb / (wa + wb));
        let fix = n * (len - r.length);
        let rel = (w.body(r.b).linear_velocity - w.body(r.a).linear_velocity).dot(n);
        { let a = w.body_mut(r.a); a.transform.position = a.transform.position + fix * fa; a.linear_velocity = a.linear_velocity + n * (rel * fa); }
        { let b = w.body_mut(r.b); b.transform.position = b.transform.position - fix * fb; b.linear_velocity = b.linear_velocity - n * (rel * fb); }
    }
}

fn apply_forces(w: &mut World, springs: &[Spring], coulomb: Option<f64>, handles: &[(String, BodyHandle)]) {
    for s in springs {
        let (pa, pb) = (w.body(s.a).transform.position, w.body(s.b).transform.position);
        let d = pb - pa;
        let len = d.length();
        if len < 1e-12 { continue; }
        let f = d * (s.k * (len - s.rest) / len); // pulls the ends together when stretched
        w.body_mut(s.a).apply_force(f);
        w.body_mut(s.b).apply_force(-f);
    }
    if let Some(k) = coulomb {
        let charged: Vec<(BodyHandle, Vec3, f64)> = handles.iter().map(|(_, h)| (*h, w.body(*h).transform.position, w.body(*h).charge)).filter(|c| c.2 != 0.0).collect();
        for i in 0..charged.len() {
            for j in i + 1..charged.len() {
                let (a, b) = (charged[i], charged[j]);
                let r = b.1 - a.1;
                let d = r.length();
                if d < 1e-9 { continue; }
                let f = r * (k * a.2 * b.2 / (d * d * d)); // like charges repel
                w.body_mut(a.0).apply_force(-f);
                w.body_mut(b.0).apply_force(f);
            }
        }
    }
}

fn shape(s: &ShapeSpec) -> Option<Shape> {
    Some(match s {
        ShapeSpec::Sphere(r) => Shape::Sphere { radius: *r },
        ShapeSpec::Box(size) => Shape::Cuboid { half_extents: Vec3::new(size[0] / 2.0, size[1] / 2.0, size[2] / 2.0) },
        ShapeSpec::Capsule { radius, length } => Shape::Capsule { half_height: length / 2.0, radius: *radius },
        ShapeSpec::Mesh(_) => return None,
    })
}

/// Frontal area used by the Drag rule.
fn drag_area(s: Shape) -> f64 {
    match s {
        Shape::Sphere { radius } => std::f64::consts::PI * radius * radius,
        Shape::Cuboid { half_extents: h } => 4.0 * (h.x * h.y).max(h.y * h.z).max(h.x * h.z),
        Shape::Capsule { half_height, radius } => 2.0 * radius * (2.0 * half_height + 2.0 * radius),
    }
}

fn v3(a: [f64; 3]) -> Vec3 { Vec3::new(a[0], a[1], a[2]) }

pub fn build(s: &Session, params: &BTreeMap<String, ParamValue>) -> Result<Scene, BuildError> {
    let v = validate::validate(s);
    if !v.is_ok() { return Err(BuildError::Invalid(v.errors)); }

    let mut unsupported = Vec::new();
    for e in &s.entities {
        match e {
            Entity::Body(b) if matches!(b.shape, ShapeSpec::Mesh(_)) => unsupported.push(format!("mesh body {:?}", b.id)),
            Entity::Body(_) | Entity::Label { .. } | Entity::Graph { .. } | Entity::Wave { .. } | Entity::Equation { .. } | Entity::Model { .. } | Entity::Surface { .. } | Entity::Particles { .. } => {} // Graph, Label and Surface are drawn by the viewer; Wave runs below
            other => unsupported.push(format!("{} entity {:?}", entity_kind(other), other.id())),
        }
    }
    for r in &s.rules {
        if matches!(r, Rule::Ode { .. } | Rule::Wave { .. } | Rule::Diffusion { .. }) { unsupported.push(format!("{} rule", r.kind())); }
    }
    if let SolverChoice::Backend(name) = &v.solver { unsupported.push(format!("backend {name:?}")); }
    if !unsupported.is_empty() { return Err(BuildError::Unsupported(unsupported)); }

    let mut world = World::new(if v.solver == SolverChoice::Rapier { Solver::Rapier } else { Solver::Native });
    if let Some(sw) = s.physics.settings {
        world.settings = WorldSettings { gravity: sw.gravity, drag: sw.drag, damping: sw.damping, collisions: sw.collisions, electromagnetism: sw.electromagnetism };
    }
    if let Some(f) = s.physics.fields { world.electric_field = v3(f.electric); world.magnetic_field = v3(f.magnetic); }
    world.gravity = Vec3::ZERO;
    let (mut drag, mut collision, mut coulomb) = (None, None, None);
    for r in &s.rules {
        match r {
            Rule::Gravity(g) => world.gravity = Vec3::new(0.0, -g, 0.0),
            Rule::Drag { coeff } => drag = Some(*coeff),
            Rule::Collision { restitution, friction } => collision = Some((*restitution, *friction)),
            Rule::Coulomb { k } => coulomb = Some(*k),
            _ => {}
        }
    }

    let mut bodies = Vec::new();
    for e in &s.entities {
        let Entity::Body(b) = e else { continue };
        let sh = shape(&b.shape).expect("meshes rejected above");
        let t = Transform { position: v3(b.position), orientation: Quat::IDENTITY };
        let mut body = if b.fixed { let mut f = RigidBody::fixed(t); f.shape = Some(sh); f } else { RigidBody::with_shape(t, b.mass, sh) };
        body.linear_velocity = v3(b.velocity);
        body.restitution = b.restitution.or(collision.map(|c| c.0)).unwrap_or(0.0);
        body.friction = b.friction.or(collision.map(|c| c.1)).unwrap_or(0.5);
        body.charge = b.charge;
        if let Some(sw) = b.settings {
            body.settings = BodySettings { simulate: sw.simulate, gravity: sw.gravity, drag: sw.drag, damping: sw.damping, rotation: sw.rotation,
                gyroscopic: sw.gyroscopic, external_forces: sw.external_forces, collisions: sw.collisions, electromagnetism: sw.electromagnetism };
        }
        if let Some(c) = drag && !b.fixed { body.drag = Some(Drag { coefficient: c, area: drag_area(sh) }); }
        bodies.push((b.id.clone(), world.add_body(body)));
    }

    // Bindings, speeds before angles.
    let mut bound: Vec<(&String, Target)> = s.bindings.iter().map(|(name, path)| (name, validate::parse_target(path, s).expect("validated"))).collect();
    bound.sort_by_key(|(_, t)| matches!(t, Target::Body { prop: BodyProp::LaunchAngle | BodyProp::RodAngle, .. }));
    let mut rods: Vec<Rod> = s.rules.iter().filter_map(|r| match r {
        Rule::Rod { a, b, length } => Some(Rod { a: find(&bodies, a), b: find(&bodies, b), length: *length }),
        _ => None,
    }).collect();
    for (name, target) in bound {
        if matches!(target, Target::Wave { .. } | Target::Equation { .. } | Target::Model { .. }) { continue; } // applied to the wave and equation setups below
        let prm = s.params.iter().find(|p| p.name() == name.as_str()).expect("validated");
        let value = params.get(name.as_str()).copied().unwrap_or_else(|| defaults(s)[name.as_str()]);
        let si = match (prm, value) {
            (Param::Slider { unit, range: (lo, hi), .. }, ParamValue::Number(x)) => {
                if !(lo..=hi).contains(&&x) { return Err(BuildError::BadParam(format!("{name} = {x} is outside ({lo}, {hi})"))); }
                ParamValue::Number(x * units::parse(unit).expect("validated").1)
            }
            (Param::Toggle { .. }, ParamValue::Switch(on)) => ParamValue::Switch(on),
            _ => return Err(BuildError::BadParam(format!("wrong kind of value for {name}"))),
        };
        match (&target, si) {
            (Target::Body { id, prop: prop @ (BodyProp::RodLength | BodyProp::RodAngle) }, ParamValue::Number(x)) => {
                let h = find(&bodies, id);
                let rod = rods.iter_mut().find(|r| r.b == h).expect("validated");
                let pa = world.body(rod.a).transform.position;
                let rel = world.body(h).transform.position - pa;
                let mut angle = rel.x.atan2(-rel.y);
                if *prop == BodyProp::RodLength { rod.length = x } else { angle = x }
                let b = world.body_mut(h);
                b.teleport(Transform { position: pa + Vec3::new(angle.sin(), -angle.cos(), 0.0) * rod.length, orientation: b.transform.orientation });
                b.linear_velocity = Vec3::ZERO;
            }
            _ => apply(&mut world, &bodies, &target, si),
        }
    }

    let mut waves: Vec<WaveRun> = Vec::new();
    for e in &s.entities {
        let Entity::Wave { id, setup } = e else { continue };
        let mut setup = setup.clone();
        for (name, path) in &s.bindings {
            let Ok(Target::Wave { id: tid, field }) = validate::parse_target(path, s) else { continue };
            if &tid != id { continue; }
            let prm = s.params.iter().find(|p| p.name() == name.as_str()).expect("validated");
            let Param::Slider { unit, range: (lo, hi), .. } = prm else { return Err(BuildError::BadParam(format!("{name} must be a slider"))) };
            let Some(ParamValue::Number(x)) = params.get(name.as_str()).copied().or_else(|| defaults(s).get(name.as_str()).copied()) else { continue };
            if !(lo..=hi).contains(&&x) { return Err(BuildError::BadParam(format!("{name} = {x} is outside ({lo}, {hi})"))); }
            let v = x * units::parse(unit).expect("validated").1;
            match (&mut setup, field.as_str()) {
                (WaveSetup::String { length, .. }, "length") => *length = v,
                (WaveSetup::String { mode, .. }, "mode") => *mode = v.round().max(1.0),
                (WaveSetup::String { speed, .. }, "speed") => *speed = v,
                (WaveSetup::TwoSource { wavelength, .. }, "wavelength") => *wavelength = v,
                (WaveSetup::TwoSource { separation, .. }, "separation") => *separation = v,
                (WaveSetup::TwoSource { screen, .. }, "screen") => *screen = v,
                (WaveSetup::Refraction { n1, .. }, "n1") => *n1 = v,
                (WaveSetup::Refraction { n2, .. }, "n2") => *n2 = v,
                (WaveSetup::Refraction { angle_deg, .. }, "angle") => *angle_deg = v.to_degrees(),
                _ => unreachable!("validated"),
            }
        }
        waves.push(WaveRun::new(id.clone(), setup));
    }
    let springs = s.rules.iter().filter_map(|r| match r {
        Rule::Spring { a, b, k, rest } => Some(Spring { a: find(&bodies, a), b: find(&bodies, b), k: *k, rest: *rest }),
        _ => None,
    }).collect();
    let particles = s.entities.iter().filter_map(|e| match e {
        Entity::Particles { id, count, emitter } => Some(ParticleRun::new(id.clone(), *count, emitter, s.seed)),
        _ => None,
    }).collect();
    let mut equations = Vec::new();
    for e in &s.entities {
        let Entity::Equation { id, system } = e else { continue };
        let mut overrides = BTreeMap::new();
        for (name, path) in &s.bindings {
            let Ok(Target::Equation { id: tid, field }) = validate::parse_target(path, s) else { continue };
            if &tid != id { continue; }
            let Some(Param::Slider { unit, range: (lo, hi), .. }) = s.params.iter().find(|p| p.name() == name.as_str()) else { return Err(BuildError::BadParam(format!("{name} must be a slider"))) };
            let Some(ParamValue::Number(x)) = params.get(name.as_str()).copied().or_else(|| defaults(s).get(name.as_str()).copied()) else { continue };
            if !(lo..=hi).contains(&&x) { return Err(BuildError::BadParam(format!("{name} = {x} is outside ({lo}, {hi})"))); }
            overrides.insert(field, x * units::parse(unit).expect("validated").1);
        }
        equations.push(crate::equation::EquationRun::new(id.clone(), system, &overrides).map_err(|e| BuildError::BadParam(format!("{id}: {e}")))?);
    }
    let mut models = Vec::new();
    for e in &s.entities {
        let Entity::Model { id, setup } = e else { continue };
        let mut overrides = BTreeMap::new();
        for (name, path) in &s.bindings {
            let Ok(Target::Model { id: tid, field }) = validate::parse_target(path, s) else { continue };
            if &tid != id { continue; }
            let Some(Param::Slider { unit, range: (lo, hi), .. }) = s.params.iter().find(|p| p.name() == name.as_str()) else { return Err(BuildError::BadParam(format!("{name} must be a slider"))) };
            let Some(ParamValue::Number(x)) = params.get(name.as_str()).copied().or_else(|| defaults(s).get(name.as_str()).copied()) else { continue };
            if !(lo..=hi).contains(&&x) { return Err(BuildError::BadParam(format!("{name} = {x} is outside ({lo}, {hi})"))); }
            overrides.insert(field, x * units::parse(unit).expect("validated").1);
        }
        models.push(crate::model::ModelRun::new(id.clone(), setup, &overrides, s.seed).map_err(|e| BuildError::BadParam(format!("{id}: {e}")))?);
    }
    Ok(Scene { world, bodies, solver: v.solver, grade: v.grade, waves, particles, equations, models, springs, rods, coulomb })
}

fn find(bodies: &[(String, BodyHandle)], id: &str) -> BodyHandle { bodies.iter().find(|(i, _)| i == id).expect("validated").1 }

fn entity_kind(e: &Entity) -> &'static str {
    match e {
        Entity::Body(_) => "Body", Entity::Particles { .. } => "Particles", Entity::Field { .. } => "Field", Entity::Surface { .. } => "Surface",
        Entity::Graph { .. } => "Graph", Entity::Molecule { .. } => "Molecule", Entity::Label { .. } => "Label", Entity::Wave { .. } => "Wave", Entity::Equation { .. } => "Equation", Entity::Model { .. } => "Model",
    }
}

fn set_switch(s: &mut BodySettings, name: &str, on: bool) {
    match name {
        "simulate" => s.simulate = on, "gravity" => s.gravity = on, "drag" => s.drag = on, "damping" => s.damping = on,
        "rotation" => s.rotation = on, "gyroscopic" => s.gyroscopic = on, "external_forces" => s.external_forces = on,
        "collisions" => s.collisions = on, "electromagnetism" => s.electromagnetism = on, _ => unreachable!("validated"),
    }
}

fn apply(world: &mut World, bodies: &[(String, BodyHandle)], target: &Target, v: ParamValue) {
    match (target, v) {
        (Target::World(w), ParamValue::Number(x)) => match w {
            WorldProp::Gravity => world.gravity = Vec3::new(0.0, -x, 0.0),
            WorldProp::Electric(a) => set_axis(&mut world.electric_field, *a, x),
            WorldProp::Magnetic(a) => set_axis(&mut world.magnetic_field, *a, x),
            WorldProp::Switch(_) => unreachable!("validated"),
        },
        (Target::World(WorldProp::Switch(name)), ParamValue::Switch(on)) => {
            let s = &mut world.settings;
            match name.as_str() {
                "gravity" => s.gravity = on, "drag" => s.drag = on, "damping" => s.damping = on,
                "collisions" => s.collisions = on, "electromagnetism" => s.electromagnetism = on, _ => unreachable!("validated"),
            }
        }
        (Target::Body { id, prop }, value) => {
            let b = world.body_mut(find(bodies, id));
            match (prop, value) {
                (BodyProp::Mass, ParamValue::Number(x)) => {
                    if b.body_type != lumen_sim::BodyType::Dynamic { return; } // fixed bodies have no mass to set
                    // Rebuild mass properties from the shape so inertia stays consistent.
                    let mut nb = RigidBody::with_shape(b.transform, x, b.shape.expect("built from a Spec"));
                    nb.linear_velocity = b.linear_velocity;
                    nb.restitution = b.restitution;
                    nb.friction = b.friction;
                    nb.charge = b.charge;
                    nb.settings = b.settings;
                    nb.drag = b.drag;
                    *b = nb;
                }
                (BodyProp::Restitution, ParamValue::Number(x)) => b.restitution = x,
                (BodyProp::Friction, ParamValue::Number(x)) => b.friction = x,
                (BodyProp::Charge, ParamValue::Number(x)) => b.charge = x,
                (BodyProp::Position(a), ParamValue::Number(x)) => set_axis(&mut b.transform.position, *a, x),
                (BodyProp::Velocity(a), ParamValue::Number(x)) => set_axis(&mut b.linear_velocity, *a, x),
                (BodyProp::LaunchSpeed, ParamValue::Number(x)) => {
                    let v = b.linear_velocity;
                    let dir = if v.length() > 0.0 { v.normalized() } else { Vec3::new(1.0, 0.0, 0.0) };
                    b.linear_velocity = dir * x;
                }
                (BodyProp::LaunchAngle, ParamValue::Number(x)) => {
                    // Angle above horizontal in the x-y plane, keeping the horizontal-plane speed.
                    let v = b.linear_velocity;
                    let speed = (v.x * v.x + v.y * v.y).sqrt();
                    b.linear_velocity = Vec3::new(speed * x.cos(), speed * x.sin(), v.z);
                }
                (BodyProp::Switch(name), ParamValue::Switch(on)) => set_switch(&mut b.settings, name, on),
                _ => unreachable!("validated"),
            }
        }
        _ => unreachable!("validated"),
    }
}

fn set_axis(v: &mut Vec3, a: usize, x: f64) {
    match a { 0 => v.x = x, 1 => v.y = x, _ => v.z = x }
}
