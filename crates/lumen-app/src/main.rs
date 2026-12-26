//! Lumen3D viewer: loads a Session Spec (`lumen-app [file.ron | file.json]`, default
//! `examples/sandbox.ron`), builds it with lumen-core, and shows it with an orbit camera, click-to-select,
//! drag-to-throw, the Spec's params and guided steps, and the physics settings panel (PRD §6.3, §6.8).
//!
//! The 3D view is drawn on the GPU (`gpu`: instanced meshes in egui's wgpu render pass, M0 option B).
//! Without a wgpu backend it falls back to projecting shapes onto egui's 2D painter.
//!
//! Measurement modes for the M0 comparison (PRD §8.2):
//! - `LUMEN_BENCH=N`: add N objects, run without vsync, print frame and physics times, then quit.
//! - `LUMEN_PAUSED=1`: start paused (for idle CPU / RAM measurement).

mod gpu;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};
use std::time::Instant;
use lumen_core::build::{build, defaults, ParamValue, Scene};
use lumen_core::spec::{Param, Session, SolverChoice};
use lumen_sim::report::Grade;
use lumen_sim::{BodyHandle, BodyType, Quat, RigidBody, Shape, Transform, Vec3};
use std::collections::BTreeMap;

const DEFAULT_SPEC: &str = include_str!("../../../examples/sandbox.ron");

/// Read a Spec from a file (RON or JSON by extension), or the built-in sandbox.
fn load_spec(path: Option<&str>) -> Result<Session, String> {
    let Some(path) = path else { return Session::from_ron(DEFAULT_SPEC).map_err(|e| e.to_string()) };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let parsed = if path.ends_with(".json") { Session::from_json(&text) } else { Session::from_ron(&text) };
    parsed.map_err(|e| format!("{path}: {e}"))
}

const DEPTH_BITS: u8 = 32;

fn main() -> eframe::Result {
    let spec = match load_spec(std::env::args().nth(1).as_deref()) {
        Ok(s) => s,
        Err(e) => { eprintln!("lumen-app: {e}"); std::process::exit(2) }
    };
    if let Err(e) = build(&spec, &defaults(&spec)) { eprintln!("lumen-app: cannot build the Spec:\n{e}"); std::process::exit(2) }
    let bench: Option<usize> = std::env::var("LUMEN_BENCH").ok().and_then(|v| v.parse().ok());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 760.0]).with_title("Lumen3D — physics viewer (M0)"),
        depth_buffer: DEPTH_BITS,
        wgpu_options: eframe::WgpuConfiguration {
            surface: eframe::SurfaceConfig {
                // Benchmarks measure uncapped frame time; normal runs wait for vsync.
                present_mode: if bench.is_some() { eframe::wgpu::PresentMode::AutoNoVsync } else { eframe::wgpu::PresentMode::AutoVsync },
                ..eframe::SurfaceConfig::HIGH_THROUGHPUT // 3D scene: smoothness over latency
            },
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native("Lumen3D", options, Box::new(move |cc| {
        let gpu = cc.wgpu_render_state.as_ref().map(|rs| gpu::init(rs, DEPTH_BITS)).is_some();
        let mut v = Viewer::new(spec, gpu);
        v.paused = std::env::var("LUMEN_PAUSED").is_ok_and(|x| x == "1");
        if let Some(n) = bench { v.start_bench(n); }
        Ok(Box::new(v))
    }))
}

/// Frame-time measurement for `LUMEN_BENCH`.
struct Bench { objects: usize, last: Option<Instant>, frames: Vec<f64>, physics: Vec<f64> }
const BENCH_WARMUP: usize = 120;
const BENCH_FRAMES: usize = 600;

/// Orbit camera around `target`.
#[derive(Clone, Copy, Debug)]
struct Camera { yaw: f32, pitch: f32, distance: f32, target: Vec3, fov_y: f32 }

impl Camera {
    fn eye(&self) -> Vec3 {
        let (y, p) = (self.yaw as f64, self.pitch as f64);
        self.target + Vec3::new(p.cos() * y.sin(), p.sin(), p.cos() * y.cos()) * self.distance as f64
    }
    /// Right, up and forward unit vectors.
    fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let f = (self.target - self.eye()).normalized();
        let r = f.cross(Vec3::new(0.0, 1.0, 0.0)).normalized();
        (r, r.cross(f), f)
    }
    fn focal(&self, rect: Rect) -> f64 { rect.height() as f64 / (2.0 * (self.fov_y as f64 / 2.0).tan()) }

    /// Screen position and depth of a world point; None when behind the camera.
    fn project(&self, p: Vec3, rect: Rect) -> Option<(Pos2, f64)> {
        let (r, u, f) = self.basis();
        let d = p - self.eye();
        let z = d.dot(f);
        if z < 0.05 { return None; }
        let k = self.focal(rect) / z;
        Some((rect.center() + egui::vec2((d.dot(r) * k) as f32, (-d.dot(u) * k) as f32), z))
    }

    /// World-space ray (origin, unit direction) through a screen position.
    fn ray(&self, s: Pos2, rect: Rect) -> (Vec3, Vec3) {
        let (r, u, f) = self.basis();
        let focal = self.focal(rect);
        let o = s - rect.center();
        (self.eye(), (f + r * (o.x as f64 / focal) - u * (o.y as f64 / focal)).normalized())
    }
}

/// One object in the scene, as the viewer knows it.
struct Object { handle: BodyHandle, name: String, color: Color32 }

struct Viewer {
    spec: Session,
    params: BTreeMap<String, ParamValue>,
    /// Current guided step (PRD §6.3.3).
    step: usize,
    scene: Scene,
    objects: Vec<Object>,
    camera: Camera,
    selected: Option<usize>,
    paused: bool,
    /// Screen drag that started on the selected object, for drag-to-throw.
    throw_drag: Option<egui::Vec2>,
    alpha: f64,
    gpu: bool,
    bench: Option<Bench>,
}

fn at(x: f64, y: f64, z: f64) -> Transform { Transform { position: Vec3::new(x, y, z), orientation: Quat::IDENTITY } }

impl Viewer {
    fn new(spec: Session, gpu: bool) -> Self {
        let params = defaults(&spec);
        let scene = build(&spec, &params).expect("main checks the Spec builds");
        let mut v = Self { spec, params, step: 0, scene, objects: Vec::new(), selected: None, paused: false, throw_drag: None, alpha: 0.0, gpu, bench: None,
            camera: Camera { yaw: 0.6, pitch: 0.45, distance: 14.0, target: Vec3::new(0.0, 1.0, 0.0), fov_y: 50f32.to_radians() } };
        if v.spec.steps.is_empty() { v.reset(); } else { v.go_to_step(0); }
        v
    }

    fn add(&mut self, body: RigidBody, name: &str, color: Color32) -> usize {
        let handle = self.scene.world.add_body(body);
        self.objects.push(Object { handle, name: name.into(), color });
        self.objects.len() - 1
    }

    /// Rebuild the scene from the Spec with the current param values.
    fn reset(&mut self) {
        match build(&self.spec, &self.params) {
            Ok(scene) => self.scene = scene,
            Err(e) => { eprintln!("lumen-app: {e}"); return; } // keep the old scene; params are range-checked by the sliders
        }
        let materials: BTreeMap<&str, &str> = self.spec.entities.iter().filter_map(|e| match e {
            lumen_core::spec::Entity::Body(b) => Some((b.id.as_str(), b.material.as_deref().unwrap_or(""))),
            _ => None,
        }).collect();
        self.objects = self.scene.bodies.iter().map(|(id, h)| Object { handle: *h, name: id.clone(), color: material_color(id, materials.get(id.as_str()).copied().unwrap_or("")) }).collect();
        self.selected = None;
        self.alpha = 0.0;
    }

    /// Show a guided step: apply its param values, rebuild, and select what it highlights.
    fn go_to_step(&mut self, k: usize) {
        self.step = k;
        let st = self.spec.steps[k].clone();
        for (name, v) in st.set_params { self.params.insert(name, ParamValue::Number(v)); }
        if let Some(c) = st.camera {
            self.camera = Camera { yaw: c.yaw_deg.to_radians() as f32, pitch: (c.pitch_deg.to_radians() as f32).clamp(0.05, 1.5),
                distance: (c.distance as f32).clamp(3.0, 60.0), target: Vec3::new(c.target[0], c.target[1], c.target[2]), fov_y: self.camera.fov_y };
        }
        self.reset();
        self.selected = st.highlight.and_then(|h| self.objects.iter().position(|o| o.name == h));
    }

    /// Add `n` objects in a grid above the floor and start timing frames.
    fn start_bench(&mut self, n: usize) {
        let side = (n as f64).cbrt().ceil() as usize;
        for k in 0..n {
            let (x, y, z) = (k % side, k / (side * side), (k / side) % side);
            let p = at(-0.4 * side as f64 + 0.8 * x as f64, 6.0 + 0.8 * y as f64, -0.4 * side as f64 + 0.8 * z as f64);
            let body = if k % 2 == 0 { RigidBody::with_shape(p, 1.0, Shape::Sphere { radius: 0.3 }) }
                else { RigidBody::with_shape(p, 1.0, Shape::Cuboid { half_extents: Vec3::new(0.3, 0.3, 0.3) }) };
            self.add(body, &format!("Bench {k}"), Color32::from_rgb(120 + (k * 37 % 120) as u8, 140, 200 - (k * 53 % 120) as u8));
        }
        self.camera.distance = 30.0;
        self.bench = Some(Bench { objects: n, last: None, frames: Vec::new(), physics: Vec::new() });
    }

    /// Nearest object hit by a screen ray (bounding-sphere test).
    fn pick(&self, s: Pos2, rect: Rect) -> Option<usize> {
        let (o, d) = self.camera.ray(s, rect);
        self.objects.iter().enumerate().filter(|(_, ob)| self.scene.world.body(ob.handle).body_type == BodyType::Dynamic).filter_map(|(i, ob)| {
            let b = self.scene.world.body(ob.handle);
            let radius = bounding_radius(b.shape?);
            let c = b.transform.position - o;
            let t = c.dot(d);
            let miss2 = c.dot(c) - t * t;
            (t > 0.0 && miss2 <= radius * radius).then_some((i, t))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    fn view(&mut self, ui: &mut egui::Ui) {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        painter.rect_filled(rect, 0.0, Color32::from_rgb(28, 32, 40));

        // Camera: drag on empty space (or right-drag anywhere) orbits; scroll zooms.
        let on_object = response.interact_pointer_pos().and_then(|p| self.pick(p, rect));
        if response.drag_started_by(egui::PointerButton::Primary) {
            if on_object.is_some() { self.selected = on_object; }
            self.throw_drag = on_object.map(|_| egui::Vec2::ZERO);
        }
        if let Some(acc) = self.throw_drag.as_mut() { *acc += response.drag_delta(); }
        else if response.dragged() {
            let d = response.drag_delta();
            self.camera.yaw -= d.x * 0.008;
            self.camera.pitch = (self.camera.pitch + d.y * 0.008).clamp(0.05, 1.5);
        }
        if response.drag_stopped() && let (Some(drag), Some(i)) = (self.throw_drag.take(), self.selected) {
            // Drag-to-throw (PRD DragToThrow): impulse along the drag in the camera plane, plus a little lift.
            let (r, u, _) = self.camera.basis();
            let b = self.scene.world.body_mut(self.objects[i].handle);
            let dir = r * drag.x as f64 - u * drag.y as f64 + Vec3::new(0.0, 0.3 * drag.length() as f64, 0.0);
            let p = b.transform.position;
            let m = b.mass();
            b.apply_impulse_at_point(dir * (0.02 * m), p);
        }
        if response.clicked() { self.selected = response.interact_pointer_pos().and_then(|p| self.pick(p, rect)); }
        if response.hovered() {
            let scroll = ui.ctx().input(|i| i.smooth_scroll_delta().y);
            self.camera.distance = (self.camera.distance * (1.0 - scroll * 0.002)).clamp(3.0, 60.0);
        }

        if self.gpu {
            painter.add(egui::Shape::Callback(eframe::egui_wgpu::Callback::new_paint_callback(rect, self.gpu_frame(rect))));
        } else {
            self.draw(&painter, rect);
        }
        if let Some(drag) = self.throw_drag && let Some(start) = response.interact_pointer_pos() {
            painter.arrow(start - drag, drag, Stroke::new(2.0, Color32::YELLOW));
        }
    }

    /// The scene as GPU instances: floor, objects by mesh, then translucent blob shadows.
    fn gpu_frame(&self, rect: Rect) -> gpu::Frame {
        let cam = &self.camera;
        let f3 = |v: Vec3| [v.x as f32, v.y as f32, v.z as f32];
        let linear = |c: Color32| { let f = |v: u8| (v as f32 / 255.0).powf(2.2); [f(c.r()), f(c.g()), f(c.b()), 1.0] };
        let inst = |p: Vec3, q: Quat, s: [f32; 3], mode: f32, color: [f32; 4]| gpu::Instance {
            translation: [p.x as f32, p.y as f32, p.z as f32, 0.0], rotation: [q.x as f32, q.y as f32, q.z as f32, q.w as f32],
            scale_mode: [s[0], s[1], s[2], mode], color };
        let (mut cubes, mut spheres, mut cylinders, mut shadows) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (i, o) in self.objects.iter().enumerate() {
            let t = self.scene.world.interpolated_transform(o.handle, self.alpha);
            let body = self.scene.world.body(o.handle);
            let mut color = if body.settings.simulate { o.color } else { Color32::from_gray(150) };
            if self.selected == Some(i) { color = shade(color, 1.45); }
            let c = linear(color);
            let shape = body.shape.unwrap();
            let fixed = body.body_type == BodyType::Static;
            match shape {
                // Fixed boxes are floors and walls: drawn with the checkerboard.
                Shape::Cuboid { half_extents: h } => cubes.push(inst(t.position, t.orientation, f3(h), if fixed { 1.0 } else { 0.0 }, c)),
                Shape::Sphere { radius: r } => spheres.push(inst(t.position, Quat::IDENTITY, [r as f32; 3], 0.0, c)),
                Shape::Capsule { half_height, radius } => {
                    let r = radius as f32;
                    cylinders.push(inst(t.position, t.orientation, [r, half_height as f32, r], 0.0, c));
                    let axis = t.orientation * Vec3::new(0.0, half_height, 0.0);
                    for p in [t.position + axis, t.position - axis] { spheres.push(inst(p, Quat::IDENTITY, [r; 3], 0.0, c)); }
                }
            }
            if fixed { continue; }
            let h = t.position.y.max(0.0) as f32;
            let k = 1.0 / (1.0 + 0.25 * h);
            let r = bounding_radius(shape) as f32 * 0.9 * k;
            let a = 0.45 * k;
            shadows.push(inst(Vec3::new(t.position.x, 0.003, t.position.z), Quat::IDENTITY, [r, 0.001, r], 2.0, [0.0, 0.0, 0.0, a]));
        }
        let aspect = rect.width() / rect.height().max(1.0);
        let view_proj = gpu::mul(gpu::perspective(cam.fov_y, aspect, 0.05, 200.0), gpu::look_at(f3(cam.eye()), f3(cam.target), [0.0, 1.0, 0.0]));
        let e = cam.eye();
        gpu::Frame {
            uniforms: gpu::Uniforms { view_proj, eye: [e.x as f32, e.y as f32, e.z as f32, 1.0], light: [0.4, 1.0, 0.3, 0.0] },
            groups: vec![(gpu::Mesh::Cube, cubes), (gpu::Mesh::Sphere, spheres), (gpu::Mesh::Cylinder, cylinders), (gpu::Mesh::Cylinder, shadows)],
        }
    }

    fn draw(&self, painter: &egui::Painter, rect: Rect) {
        let cam = &self.camera;
        let light = Vec3::new(0.4, 1.0, 0.3).normalized();
        // Floor top face, then a grid on it.
        let floor: Vec<Pos2> = [(-8.0, -8.0), (8.0, -8.0), (8.0, 8.0), (-8.0, 8.0)].iter()
            .filter_map(|&(x, z)| cam.project(Vec3::new(x, 0.0, z), rect).map(|p| p.0)).collect();
        if floor.len() == 4 { painter.add(egui::Shape::convex_polygon(floor, Color32::from_rgb(52, 58, 66), Stroke::NONE)); }
        for k in -8..=8 {
            let k = k as f64;
            for (a, b) in [(Vec3::new(k, 0.0, -8.0), Vec3::new(k, 0.0, 8.0)), (Vec3::new(-8.0, 0.0, k), Vec3::new(8.0, 0.0, k))] {
                if let (Some(pa), Some(pb)) = (cam.project(a, rect), cam.project(b, rect)) {
                    painter.line_segment([pa.0, pb.0], Stroke::new(1.0, Color32::from_rgb(66, 73, 82)));
                }
            }
        }
        // Dynamic objects, far to near (painter's algorithm per object).
        let mut order: Vec<(usize, f64, Transform)> = self.objects.iter().enumerate().filter(|(_, o)| self.scene.world.body(o.handle).body_type != BodyType::Static).filter_map(|(i, o)| {
            let t = self.scene.world.interpolated_transform(o.handle, self.alpha);
            cam.project(t.position, rect).map(|(_, z)| (i, z, t))
        }).collect();
        // Blob shadows first, on the floor.
        for &(i, _, t) in &order {
            let r = bounding_radius(self.scene.world.body(self.objects[i].handle).shape.unwrap()) * 0.9;
            let h = t.position.y.max(0.0);
            let scale = 1.0 / (1.0 + 0.25 * h);
            let pts: Vec<Pos2> = (0..16).filter_map(|k| {
                let a = k as f64 / 16.0 * std::f64::consts::TAU;
                cam.project(Vec3::new(t.position.x + r * scale * a.cos(), 0.001, t.position.z + r * scale * a.sin()), rect).map(|p| p.0)
            }).collect();
            if pts.len() == 16 { painter.add(egui::Shape::convex_polygon(pts, Color32::from_black_alpha((90.0 * scale) as u8), Stroke::NONE)); }
        }
        order.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (i, _, t) in order {
            let o = &self.objects[i];
            let body = self.scene.world.body(o.handle);
            let outline = if self.selected == Some(i) { Stroke::new(2.5, Color32::YELLOW) } else { Stroke::NONE };
            let frozen = !body.settings.simulate;
            let base = if frozen { Color32::from_gray(150) } else { o.color };
            match body.shape.unwrap() {
                Shape::Cuboid { half_extents: h } => draw_box(painter, cam, rect, t, h, base, light, outline),
                Shape::Sphere { radius } => draw_sphere(painter, cam, rect, t.position, radius, base, light, outline),
                Shape::Capsule { half_height, radius } => {
                    let axis = t.orientation * Vec3::new(0.0, half_height, 0.0);
                    let (a, b) = (t.position - axis, t.position + axis);
                    if let (Some(pa), Some(pb)) = (cam.project(a, rect), cam.project(b, rect)) {
                        let w = (2.0 * radius * cam.focal(rect) / ((pa.1 + pb.1) / 2.0)) as f32;
                        painter.line_segment([pa.0, pb.0], Stroke::new(w, shade(base, 0.75)));
                    }
                    for p in [a, b] { draw_sphere(painter, cam, rect, p, radius, base, light, Stroke::NONE); }
                    if outline != Stroke::NONE && let Some((c, _)) = cam.project(t.position, rect) { painter.circle_stroke(c, 6.0, outline); }
                }
            }
        }
    }

    fn panel(&mut self, ui: &mut egui::Ui) {
        ui.heading(&self.spec.title);
        if !self.spec.steps.is_empty() {
            let n = self.spec.steps.len();
            ui.label(egui::RichText::new(format!("Step {} of {n}", self.step + 1)).small());
            ui.label(&self.spec.steps[self.step].text);
            ui.horizontal(|ui| {
                if ui.add_enabled(self.step > 0, egui::Button::new("◀ Previous")).clicked() { self.go_to_step(self.step - 1); }
                if ui.add_enabled(self.step + 1 < n, egui::Button::new("Next ▶")).clicked() { self.go_to_step(self.step + 1); }
            });
        }
        if !self.spec.params.is_empty() {
            ui.separator();
            ui.heading("Parameters");
            let mut changed = false;
            for p in self.spec.params.clone() {
                let value = self.params.get_mut(p.name()).expect("defaults cover every param");
                match (&p, value) {
                    (Param::Slider { name, unit, range: (lo, hi), step, .. }, ParamValue::Number(x)) => {
                        let mut slider = egui::Slider::new(x, *lo..=*hi).text(format!("{name} ({unit})"));
                        if *step > 0.0 { slider = slider.step_by(*step); }
                        changed |= ui.add(slider).changed();
                    }
                    (Param::Toggle { name, .. }, ParamValue::Switch(on)) => changed |= ui.checkbox(on, name.as_str()).changed(),
                    _ => {}
                }
            }
            if changed { self.reset(); } // params set starting conditions, so the scene restarts
        }
        ui.separator();
        ui.heading("Simulation");
        ui.horizontal(|ui| {
            if ui.button(if self.paused { "▶ Run" } else { "⏸ Pause" }).clicked() { self.paused = !self.paused; }
            if ui.button("Step").clicked() { { let dt = self.scene.world.fixed_dt; self.scene.step(dt) }; self.alpha = 1.0; }
            if ui.button("Reset").clicked() { self.reset(); }
        });
        ui.horizontal(|ui| {
            if ui.button("+ Ball").clicked() {
                let mut b = RigidBody::with_shape(at(0.0, 6.0, 0.0), 1.0, Shape::Sphere { radius: 0.35 });
                b.restitution = 0.5;
                let n = self.objects.len();
                self.selected = Some(self.add(b, &format!("Ball {n}"), Color32::from_rgb(200, 90, 200)));
            }
            if ui.button("+ Crate").clicked() {
                let b = RigidBody::with_shape(at(0.0, 6.0, 0.0), 1.0, Shape::Cuboid { half_extents: Vec3::new(0.4, 0.4, 0.4) });
                let n = self.objects.len();
                self.selected = Some(self.add(b, &format!("Crate {n}"), Color32::from_rgb(170, 120, 70)));
            }
        });
        let grade = match self.scene.grade { Grade::VerifiedEngineering => "Verified engineering", Grade::SimplifiedPreview => "Simplified preview" };
        let solver = match &self.scene.solver { SolverChoice::Native => "native".to_string(), SolverChoice::Rapier => "rapier".to_string(), SolverChoice::Backend(b) => b.clone() };
        ui.label(format!("Physics grade: {grade} · solver: {solver}"));
        ui.separator();

        ui.heading("World switches");
        let s = &mut self.scene.world.settings;
        ui.checkbox(&mut s.gravity, "Gravity");
        ui.checkbox(&mut s.drag, "Air drag");
        ui.checkbox(&mut s.damping, "Damping");
        ui.checkbox(&mut s.collisions, "Collisions");
        ui.checkbox(&mut s.electromagnetism, "Electromagnetism");
        let mut g = -self.scene.world.gravity.y;
        ui.add(egui::Slider::new(&mut g, 0.0..=25.0).text("gravity m/s²"));
        self.scene.world.gravity.y = -g;
        ui.add(egui::Slider::new(&mut self.scene.world.magnetic_field.y, -20.0..=20.0).text("magnetic field By (T)"));
        ui.add(egui::Slider::new(&mut self.scene.world.electric_field.x, -50.0..=50.0).text("electric field Ex (V/m)"));
        ui.separator();

        ui.heading("Selected object");
        let Some(i) = self.selected else { ui.label("Click an object to select it."); return; };
        ui.label(egui::RichText::new(&self.objects[i].name).strong());
        let b = self.scene.world.body_mut(self.objects[i].handle);
        let st = &mut b.settings;
        ui.checkbox(&mut st.simulate, "Simulate (off = frozen)");
        ui.checkbox(&mut st.gravity, "Gravity");
        ui.checkbox(&mut st.drag, "Air drag");
        ui.checkbox(&mut st.damping, "Damping");
        ui.checkbox(&mut st.rotation, "Rotation");
        ui.checkbox(&mut st.gyroscopic, "Gyroscopic torque");
        ui.checkbox(&mut st.external_forces, "External forces (throws)");
        ui.checkbox(&mut st.collisions, "Collisions");
        ui.checkbox(&mut st.electromagnetism, "Electromagnetism");
        ui.add(egui::Slider::new(&mut b.restitution, 0.0..=1.0).text("bounciness"));
        ui.add(egui::Slider::new(&mut b.friction, 0.0..=1.5).text("friction"));
        ui.add(egui::Slider::new(&mut b.charge, -5.0..=5.0).text("charge (C)"));
        ui.add(egui::Slider::new(&mut b.linear_damping, 0.0..=5.0).text("linear damping"));
        let (p, v) = (b.transform.position, b.linear_velocity);
        ui.label(format!("mass {:.2} kg", b.mass()));
        ui.label(format!("position ({:.2}, {:.2}, {:.2}) m", p.x, p.y, p.z));
        ui.label(format!("speed {:.2} m/s", v.length()));
    }
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.paused {
            let dt = ui.ctx().input(|i| i.stable_dt).min(0.1) as f64;
            let started = Instant::now();
            self.alpha = self.scene.advance(dt);
            let physics = started.elapsed().as_secs_f64();
            ui.ctx().request_repaint(); // render on demand: no repaint while paused (PRD §7.4)
            if let Some(b) = self.bench.as_mut() {
                let now = Instant::now();
                if let Some(last) = b.last { b.frames.push((now - last).as_secs_f64()); b.physics.push(physics); }
                b.last = Some(now);
                if b.frames.len() == BENCH_WARMUP + BENCH_FRAMES {
                    let stats = |v: &[f64]| {
                        let mut s = v[BENCH_WARMUP..].to_vec();
                        s.sort_by(f64::total_cmp);
                        (1e3 * s.iter().sum::<f64>() / s.len() as f64, 1e3 * s[s.len() * 99 / 100])
                    };
                    let ((fm, f99), (pm, p99)) = (stats(&b.frames), stats(&b.physics));
                    println!("BENCH renderer={} objects={} frame_ms_mean={fm:.2} frame_ms_p99={f99:.2} physics_ms_mean={pm:.2} physics_ms_p99={p99:.2}",
                        if self.gpu { "wgpu" } else { "cpu" }, b.objects);
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        egui::Panel::right("settings").resizable(true).default_size(300.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.panel(ui);
                ui.separator();
                ui.label("Drag empty space: orbit · Scroll: zoom\nClick: select · Drag an object: throw it");
            });
        });
        egui::CentralPanel::default().show(ui, |ui| self.view(ui));
    }
}

/// Display colour for a body, from its Spec material name (or its id when unnamed).
fn material_color(id: &str, material: &str) -> Color32 {
    match material {
        "ground" => Color32::from_rgb(70, 78, 88),
        "wood" => Color32::from_rgb(196, 140, 80),
        "red" => Color32::from_rgb(220, 70, 70),
        "blue" => Color32::from_rgb(70, 110, 200),
        "yellow" => Color32::from_rgb(240, 200, 60),
        "green" => Color32::from_rgb(90, 180, 120),
        "steel" => Color32::from_rgb(170, 175, 185),
        _ => {
            let h = id.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
            Color32::from_rgb(90 + (h % 140) as u8, 90 + (h / 140 % 140) as u8, 90 + (h / 19600 % 140) as u8)
        }
    }
}

fn bounding_radius(s: Shape) -> f64 {
    match s {
        Shape::Sphere { radius } => radius,
        Shape::Cuboid { half_extents } => half_extents.length(),
        Shape::Capsule { half_height, radius } => half_height + radius,
    }
}

fn shade(c: Color32, k: f64) -> Color32 {
    let f = |v: u8| (v as f64 * k).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

#[allow(clippy::too_many_arguments)]
fn draw_sphere(painter: &egui::Painter, cam: &Camera, rect: Rect, c: Vec3, r: f64, base: Color32, light: Vec3, outline: Stroke) {
    let Some((p, z)) = cam.project(c, rect) else { return };
    let pr = (r * cam.focal(rect) / z) as f32;
    painter.circle_filled(p, pr, shade(base, 0.55));
    // Lit side: a smaller, brighter disc nudged toward the light, then a highlight.
    let (rr, u, _) = cam.basis();
    let off = egui::vec2(light.dot(rr) as f32, -light.dot(u) as f32) * pr;
    painter.circle_filled(p + off * 0.25, pr * 0.78, shade(base, 0.85));
    painter.circle_filled(p + off * 0.45, pr * 0.28, shade(base, 1.25));
    if outline != Stroke::NONE { painter.circle_stroke(p, pr + 1.5, outline); }
}

#[allow(clippy::too_many_arguments)]
fn draw_box(painter: &egui::Painter, cam: &Camera, rect: Rect, t: Transform, h: Vec3, base: Color32, light: Vec3, outline: Stroke) {
    let corner = |sx: f64, sy: f64, sz: f64| t.position + t.orientation * Vec3::new(sx * h.x, sy * h.y, sz * h.z);
    // Each face: local normal and its four corners (sign triples).
    type Face = (Vec3, [(f64, f64, f64); 4]);
    let faces: [Face; 6] = [
        (Vec3::new(1.0, 0.0, 0.0), [(1., -1., -1.), (1., 1., -1.), (1., 1., 1.), (1., -1., 1.)]),
        (Vec3::new(-1.0, 0.0, 0.0), [(-1., -1., 1.), (-1., 1., 1.), (-1., 1., -1.), (-1., -1., -1.)]),
        (Vec3::new(0.0, 1.0, 0.0), [(-1., 1., -1.), (-1., 1., 1.), (1., 1., 1.), (1., 1., -1.)]),
        (Vec3::new(0.0, -1.0, 0.0), [(-1., -1., 1.), (-1., -1., -1.), (1., -1., -1.), (1., -1., 1.)]),
        (Vec3::new(0.0, 0.0, 1.0), [(-1., -1., 1.), (1., -1., 1.), (1., 1., 1.), (-1., 1., 1.)]),
        (Vec3::new(0.0, 0.0, -1.0), [(1., -1., -1.), (-1., -1., -1.), (-1., 1., -1.), (1., 1., -1.)]),
    ];
    let eye = cam.eye();
    for (n_local, corners) in faces {
        let n = t.orientation * n_local;
        let centre = t.position + n * (n_local.x.abs() * h.x + n_local.y.abs() * h.y + n_local.z.abs() * h.z);
        if n.dot(eye - centre) <= 0.0 { continue; } // faces turned away are hidden (the box is convex)
        let pts: Vec<Pos2> = corners.iter().filter_map(|&(a, b, c)| cam.project(corner(a, b, c), rect).map(|p| p.0)).collect();
        if pts.len() == 4 {
            painter.add(egui::Shape::convex_polygon(pts, shade(base, 0.4 + 0.6 * n.dot(light).max(0.0)), if outline == Stroke::NONE { Stroke::new(1.0, shade(base, 0.35)) } else { outline }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox() -> Session { load_spec(None).unwrap() }
    fn cam() -> Camera { Camera { yaw: 0.6, pitch: 0.45, distance: 14.0, target: Vec3::new(0.0, 1.0, 0.0), fov_y: 50f32.to_radians() } }
    fn screen() -> Rect { Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0)) }

    #[test]
    fn ray_through_a_projected_point_passes_through_it() {
        let (c, rect) = (cam(), screen());
        for p in [Vec3::new(1.0, 2.0, -3.0), Vec3::new(-4.0, 0.0, 2.0), Vec3::ZERO] {
            let (s, _) = c.project(p, rect).unwrap();
            let (o, d) = c.ray(s, rect);
            let along = (p - o).dot(d);
            assert!(((o + d * along) - p).length() < 1e-3 * along, "ray misses {p:?}");
        }
    }

    #[test]
    fn target_projects_to_screen_centre_and_points_behind_are_hidden() {
        let (c, rect) = (cam(), screen());
        let (s, z) = c.project(c.target, rect).unwrap();
        assert!((s - rect.center()).length() < 1e-3 && (z - 14.0).abs() < 1e-6);
        let behind = c.eye() + (c.eye() - c.target);
        assert!(c.project(behind, rect).is_none());
    }

    #[test]
    fn picking_finds_the_nearest_object_under_the_cursor() {
        let v = Viewer::new(sandbox(), false);
        let rect = screen();
        let heavy = v.objects.iter().position(|o| o.name == "heavy_ball").unwrap();
        let (s, _) = v.camera.project(v.scene.world.body(v.objects[heavy].handle).transform.position, rect).unwrap();
        assert_eq!(v.pick(s, rect), Some(heavy));
        assert_eq!(v.pick(Pos2::new(2.0, 2.0), rect), None, "empty corner");
    }

    #[test]
    fn bench_mode_adds_objects_and_gpu_frame_has_every_object() {
        let mut v = Viewer::new(sandbox(), false);
        let before = v.objects.len();
        v.start_bench(50);
        assert_eq!(v.objects.len(), before + 50);
        let f = v.gpu_frame(screen());
        let drawn: usize = f.groups.iter().take(3).map(|g| g.1.len()).sum();
        // one instance per object (the floor is an object), capsules use three (a cylinder and two spheres)
        assert_eq!(drawn, v.objects.len() + 2);
        assert_eq!(f.groups[3].1.len(), v.objects.len() - 1, "one shadow per moving object, none for the floor");
    }

    #[test]
    fn guided_steps_set_params_and_rebuild() {
        let lesson = load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap();
        let mut v = Viewer::new(lesson, false);
        assert_eq!(v.step, 0);
        assert_eq!(v.selected.map(|i| v.objects[i].name.as_str()), Some("ball"), "step 1 highlights the ball");
        v.go_to_step(1);
        assert_eq!(v.params["angle"], ParamValue::Number(30.0));
        let vel = v.scene.world.body(v.scene.handle("ball").unwrap()).linear_velocity;
        assert!((vel.y.atan2(vel.x).to_degrees() - 30.0).abs() < 1e-9, "the scene was rebuilt at 30 degrees");
    }

    #[test]
    fn missing_files_are_reported() {
        assert!(load_spec(Some("/no/such/spec.ron")).unwrap_err().contains("/no/such/spec.ron"));
    }

    #[test]
    fn panel_switches_reach_the_physics() {
        let mut v = Viewer::new(sandbox(), false);
        let ball = v.objects.iter().position(|o| o.name == "bouncy_ball").unwrap();
        let h = v.objects[ball].handle;
        v.scene.world.body_mut(h).settings.gravity = false;
        let y0 = v.scene.world.body(h).transform.position.y;
        for _ in 0..60 { v.scene.world.step(1.0 / 120.0); }
        assert!((v.scene.world.body(h).transform.position.y - y0).abs() < 1e-9, "the switched-off ball floats");
    }
}
