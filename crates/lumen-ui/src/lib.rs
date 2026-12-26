//! lumen-ui (PRD §8.3): the session viewer. Loads a Session Spec, builds it with lumen-core, and shows it
//! through lumen-render with an orbit camera, click-to-select, drag-to-throw, the Spec's params and guided
//! steps, and the physics settings panel (PRD §6.3, §6.8).

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};
use lumen_render::{bounding_radius, Camera, Drawable};
use std::time::Instant;
use lumen_core::build::{build, defaults, ParamValue, Scene};
use lumen_core::spec::{Param, Session, SolverChoice};
use lumen_sim::report::Grade;
use lumen_sim::{BodyHandle, BodyType, Quat, RigidBody, Shape, Transform, Vec3};
use std::collections::BTreeMap;

/// The built-in sandbox Spec (`examples/sandbox.ron`).
pub const DEFAULT_SPEC: &str = include_str!("../../../examples/sandbox.ron");

/// Read a Spec from a file (RON or JSON by extension), or the built-in sandbox.
pub fn load_spec(path: Option<&str>) -> Result<Session, String> {
    let Some(path) = path else { return Session::from_ron(DEFAULT_SPEC).map_err(|e| e.to_string()) };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let parsed = if path.ends_with(".json") { Session::from_json(&text) } else { Session::from_ron(&text) };
    parsed.map_err(|e| format!("{path}: {e}"))
}

/// Frame-time measurement for `LUMEN_BENCH`.
struct Bench { objects: usize, last: Option<Instant>, frames: Vec<f64>, physics: Vec<f64> }
const BENCH_WARMUP: usize = 120;
const BENCH_FRAMES: usize = 600;

/// One object in the scene, as the viewer knows it.
struct Object { handle: BodyHandle, name: String, color: Color32 }

/// The interactive session viewer (an eframe app).
pub struct Viewer {
    spec: Session,
    params: BTreeMap<String, ParamValue>,
    /// Current guided step (PRD §6.3.3).
    step: usize,
    scene: Scene,
    objects: Vec<Object>,
    camera: Camera,
    selected: Option<usize>,
    /// Simulation paused (no repaints while paused, PRD §7.4).
    pub paused: bool,
    /// Screen drag that started on the selected object, for drag-to-throw.
    throw_drag: Option<egui::Vec2>,
    alpha: f64,
    gpu: bool,
    /// Where the 3D view was drawn last frame (used by interaction tests to aim at objects).
    view_rect: Rect,
    bench: Option<Bench>,
}

fn at(x: f64, y: f64, z: f64) -> Transform { Transform { position: Vec3::new(x, y, z), orientation: Quat::IDENTITY } }

impl Viewer {
    /// `gpu`: draw with lumen-render's wgpu renderer (call `lumen_render::gpu::init` first) instead of the CPU fallback.
    pub fn new(spec: Session, gpu: bool) -> Self {
        let params = defaults(&spec);
        let scene = build(&spec, &params).expect("callers check the Spec builds");
        let mut v = Self { spec, params, step: 0, scene, objects: Vec::new(), selected: None, paused: false, throw_drag: None, alpha: 0.0, gpu, bench: None, view_rect: Rect::NOTHING,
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
    pub fn start_bench(&mut self, n: usize) {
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
        self.view_rect = rect;
        painter.rect_filled(rect, 0.0, Color32::from_rgb(28, 32, 40));

        // Camera: drag on empty space (or right-drag anywhere) orbits; scroll zooms.
        // A drag is only recognised after the pointer has moved a little, so pick where the press began.
        let pressed_at = ui.ctx().input(|i| i.pointer.press_origin());
        let on_object = pressed_at.and_then(|p| self.pick(p, rect));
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

        let items = self.drawables();
        if self.gpu {
            painter.add(egui::Shape::Callback(eframe::egui_wgpu::Callback::new_paint_callback(rect, lumen_render::gpu_frame(&self.camera, rect, &items))));
        } else {
            lumen_render::draw_cpu(&painter, &self.camera, rect, &items);
        }
        if let Some(drag) = self.throw_drag && let Some(start) = response.interact_pointer_pos() {
            painter.arrow(start - drag, drag, Stroke::new(2.0, Color32::YELLOW));
        }
    }

    /// What lumen-render should draw this frame.
    pub fn drawables(&self) -> Vec<Drawable> {
        self.objects.iter().enumerate().map(|(i, o)| {
            let b = self.scene.world.body(o.handle);
            Drawable {
                shape: b.shape.expect("Spec bodies always have shapes"),
                transform: self.scene.world.interpolated_transform(o.handle, self.alpha),
                color: if b.settings.simulate { o.color } else { Color32::from_gray(150) },
                fixed: b.body_type == BodyType::Static,
                selected: self.selected == Some(i),
            }
        }).collect()
    }

    fn panel(&mut self, ui: &mut egui::Ui) {
        ui.heading(&self.spec.title);
        if !self.spec.steps.is_empty() {
            let n = self.spec.steps.len();
            ui.label(egui::RichText::new(format!("Step {} of {n}", self.step + 1)).small());
            ui.label(&self.spec.steps[self.step].text);
            ui.horizontal(|ui| {
                if ui.add_enabled(self.step > 0, egui::Button::new("Previous")).clicked() { self.go_to_step(self.step - 1); }
                if ui.add_enabled(self.step + 1 < n, egui::Button::new("Next")).clicked() { self.go_to_step(self.step + 1); }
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
            if ui.button(if self.paused { "Run" } else { "Pause" }).clicked() { self.paused = !self.paused; }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox() -> Session { load_spec(None).unwrap() }
    fn screen() -> Rect { Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0)) }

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
        let f = lumen_render::gpu_frame(&v.camera, screen(), &v.drawables());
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

#[cfg(test)]
mod interaction_tests {
    //! Real UI interaction through egui_kittest: pointer and button events go through the viewer's own
    //! `eframe::App::ui`, the same path as mouse input in the window (no OS-level mouse is used).
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    fn harness(spec: Session) -> Harness<'static, Viewer> {
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 760.0)).build_eframe(move |_| {
            let mut v = Viewer::new(spec, false);
            v.paused = true; // a running viewer repaints every frame; step frames by hand instead
            v
        });
        h.step();
        h
    }
    fn sandbox() -> Session { load_spec(None).unwrap() }
    /// Click a widget, then run two frames: one to handle the click, one to lay out the result.
    fn click(h: &mut Harness<'_, Viewer>, label: &str) {
        h.get_by_label(label).click();
        h.step();
        h.step();
    }
    fn index(h: &Harness<'_, Viewer>, name: &str) -> usize { h.state().objects.iter().position(|o| o.name == name).unwrap() }
    fn screen_pos(h: &Harness<'_, Viewer>, name: &str) -> Pos2 {
        let v = h.state();
        let b = v.scene.world.body(v.objects[index(h, name)].handle);
        v.camera.project(b.transform.position, v.view_rect).expect("object in view").0
    }
    /// Press at `from`, move to `to`, release: a drag (or a click when from == to).
    fn drag(h: &mut Harness<'_, Viewer>, from: Pos2, to: Pos2) {
        h.hover_at(from);
        h.step();
        h.drag_at(from);
        h.step();
        if from != to {
            for k in 1..=5 { h.hover_at(from + (to - from) * (k as f32 / 5.0)); h.step(); }
        }
        h.drop_at(to);
        h.step();
    }

    #[test]
    fn clicking_an_object_selects_it_and_clicking_empty_space_clears_it() {
        let mut h = harness(sandbox());
        assert!(h.state().view_rect.width() > 500.0, "the 3D view was laid out: {:?}", h.state().view_rect);
        let p = screen_pos(&h, "heavy_ball");
        drag(&mut h, p, p);
        assert_eq!(h.state().selected, Some(index(&h, "heavy_ball")));
        let empty = h.state().view_rect.left_top() + egui::vec2(10.0, 10.0);
        drag(&mut h, empty, empty);
        assert_eq!(h.state().selected, None);
    }

    #[test]
    fn dragging_empty_space_orbits_the_camera() {
        let mut h = harness(sandbox());
        let (yaw, pitch) = (h.state().camera.yaw, h.state().camera.pitch);
        let start = h.state().view_rect.left_top() + egui::vec2(40.0, 40.0);
        drag(&mut h, start, start + egui::vec2(120.0, 30.0));
        assert!(h.state().camera.yaw < yaw - 0.5, "dragging right turns the camera: {yaw} -> {}", h.state().camera.yaw);
        assert!(h.state().camera.pitch > pitch, "dragging down tilts it");
    }

    #[test]
    fn dragging_an_object_throws_it_along_the_drag() {
        let mut h = harness(sandbox());
        let i = index(&h, "bouncy_ball");
        let p = screen_pos(&h, "bouncy_ball");
        drag(&mut h, p, p + egui::vec2(150.0, 0.0));
        let v = h.state();
        let vel = v.scene.world.body(v.objects[i].handle).linear_velocity;
        let (right, _, _) = v.camera.basis();
        assert_eq!(v.selected, Some(i));
        assert!(vel.length() > 1.0, "the ball was thrown: {vel:?}");
        assert!(vel.dot(right) > 0.9 * vel.length() * 0.7, "mostly toward screen-right (plus some lift): {vel:?}");
    }

    #[test]
    fn panel_buttons_and_switches_work() {
        let mut h = harness(sandbox());
        click(&mut h, "Run");
        assert!(!h.state().paused, "Run starts the simulation");
        click(&mut h, "Pause");
        assert!(h.state().paused);
        click(&mut h, "Gravity"); // the world switch (no object is selected, so it is the only one)
        assert!(!h.state().scene.world.settings.gravity);
        let before = h.state().objects.len();
        click(&mut h, "+ Ball");
        assert_eq!(h.state().objects.len(), before + 1);
    }

    #[test]
    fn lesson_steps_and_params_are_driven_from_the_panel() {
        let lesson = load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap();
        let mut h = harness(lesson);
        click(&mut h, "Next");
        assert_eq!(h.state().step, 1);
        assert_eq!(h.state().params["angle"], ParamValue::Number(30.0));
        click(&mut h, "air_drag");
        assert_eq!(h.state().params["air_drag"], ParamValue::Switch(false));
        assert!(!h.state().scene.world.settings.drag, "toggling the param rebuilt the scene with drag off");
        click(&mut h, "Previous");
        assert_eq!(h.state().step, 0);
    }
}

