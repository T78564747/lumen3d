//! lumen-ui (PRD §8.3): the session viewer. Loads a Session Spec, builds it with lumen-core, and shows it
//! through lumen-render with an orbit camera, click-to-select, drag-to-throw, the Spec's params and guided
//! steps, and the physics settings panel (PRD §6.3, §6.8).

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};
use lumen_render::{bounding_radius, Camera, Drawable};
use std::time::Instant;
use lumen_core::build::{build, defaults, ParamValue, Scene};
use lumen_core::spec::{Label, Locator, Param, Session, SolverChoice, Trust, WaveSetup};

mod landscape;
mod map;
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
    /// Concept Map nodes and links (PRD §6.2.2), laid out once per Spec.
    map: map::Map,
    selected_node: Option<usize>,
    /// Data landscape or equation surface (PRD §6.2.3), if the Spec has one.
    landscape: Option<landscape::Landscape>,
    /// Simulation paused (no repaints while paused, PRD §7.4).
    pub paused: bool,
    /// Screen drag that started on the selected object, for drag-to-throw.
    throw_drag: Option<egui::Vec2>,
    /// Throw being aimed with the keyboard (T, arrows, Enter), in screen pixels like a drag.
    key_throw: Option<egui::Vec2>,
    /// Parameter that `[` and `]` change (P cycles it).
    focused_param: usize,
    /// Guided mode shows the Spec's steps; Free Explore hides them (PRD §6.3.3).
    pub guided: bool,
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
        let map = map::layout(&spec);
        let mut v = Self { spec, params, step: 0, scene, objects: Vec::new(), selected: None, map, selected_node: None, landscape: None, paused: false, throw_drag: None, key_throw: None, focused_param: 0, guided: true, alpha: 0.0, gpu, bench: None, view_rect: Rect::NOTHING,
            camera: Camera { yaw: 0.6, pitch: 0.45, distance: 14.0, target: Vec3::new(0.0, 1.0, 0.0), fov_y: 50f32.to_radians() } };
        if v.spec.steps.is_empty() { v.reset(); } else { v.go_to_step(0); }
        v.landscape = v.spec.entities.iter().find_map(|e| match e {
            lumen_core::spec::Entity::Surface { source: lumen_core::spec::SurfaceSource::Expr(l), .. } =>
                landscape::from_expr(l).map_err(|e| eprintln!("lumen-app: surface: {e}")).ok(),
            _ => None,
        });
        v
    }

    /// Give a `Surface(source: Dataset(..))` its table (the Spec references the file; the app reads it).
    pub fn set_table(&mut self, source: &str, columns: &[String], rows: &[Vec<String>]) -> Result<(), String> {
        self.landscape = Some(landscape::from_table(source, columns, rows)?);
        Ok(())
    }

    /// The landscape point under a screen position, within 10 px.
    fn pick_point(&self, s: Pos2, rect: Rect) -> Option<&landscape::Point> {
        self.landscape.as_ref()?.points.iter().filter_map(|p| self.camera.project(p.pos, rect).map(|(at, _)| (p, at.distance(s))))
            .filter(|(_, d)| *d <= 10.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(p, _)| p)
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
        if !self.map.nodes.is_empty() && self.objects.is_empty() {
            // Frame the whole map, however large it grew.
            self.camera.target = Vec3::ZERO;
            self.camera.distance = (self.map.radius * 3.0).clamp(8.0, 60.0) as f32;
        }
        self.reset();
        self.selected = st.highlight.as_ref().and_then(|h| self.objects.iter().position(|o| &o.name == h));
        self.selected_node = st.highlight.as_ref().and_then(|h| self.map.nodes.iter().position(|n| &n.id == h));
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

    /// Nearest Concept Map node under a screen position.
    fn pick_node(&self, s: Pos2, rect: Rect) -> Option<usize> {
        let (o, d) = self.camera.ray(s, rect);
        self.map.nodes.iter().enumerate().filter_map(|(i, n)| {
            let c = n.pos - o;
            let t = c.dot(d);
            (t > 0.0 && c.dot(c) - t * t <= node_radius(&n.kind).powi(2) * 1.5).then_some((i, t))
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
        if response.drag_stopped() && let (Some(drag), Some(i)) = (self.throw_drag.take(), self.selected) { self.throw(i, drag); }
        if response.clicked() {
            let at = response.interact_pointer_pos();
            self.selected = at.and_then(|p| self.pick(p, rect));
            self.selected_node = if self.selected.is_some() { None } else { at.and_then(|p| self.pick_node(p, rect)) };
        }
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
        // Map labels over the 3D view: all of them for small maps; otherwise the best-connected concepts,
        // plus the selected and hovered nodes.
        let hovered = response.hover_pos().and_then(|p| self.pick_node(p, rect));
        let mut shown: Vec<usize> = (0..self.map.nodes.len()).collect();
        if shown.len() > 30 {
            shown.retain(|&i| self.map.nodes[i].kind == "Concept");
            shown.sort_by_key(|&i| std::cmp::Reverse(self.map.nodes[i].degree));
            shown.truncate(25);
        }
        shown.extend(self.selected_node.into_iter().chain(hovered).filter(|i| !shown.contains(i)).collect::<Vec<_>>());
        for i in shown {
            let n = &self.map.nodes[i];
            let chosen = self.selected_node == Some(i) || hovered == Some(i);
            if let Some((at, _)) = self.camera.project(n.pos, rect) {
                let color = if chosen { Color32::YELLOW } else { Color32::from_gray(225) };
                painter.text(at + egui::vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, &n.label, egui::FontId::proportional(if chosen { 15.0 } else { 12.0 }), color);
            }
        }
        for w in &self.scene.waves {
            if let WaveSetup::Refraction { n1, n2, angle_deg } = w.setup {
                let (inc, out) = refraction_rays(n1, n2, angle_deg);
                let font = egui::FontId::proportional(14.0);
                if let Some((at, _)) = self.camera.project(-inc * 2.0, rect) { painter.text(at, egui::Align2::RIGHT_CENTER, format!("θ1 = {angle_deg:.0}°  (n = {n1:.2})"), font.clone(), Color32::WHITE); }
                if let Some((at, _)) = self.camera.project(out.0 * 2.0, rect) {
                    let t = if out.1 { "total internal reflection".to_string() } else { format!("θ2 = {:.1}°  (n = {n2:.2})", (-out.0.y).acos().to_degrees()) };
                    painter.text(at, egui::Align2::LEFT_CENTER, t, font, Color32::WHITE);
                }
            }
        }
        if let Some(l) = &self.landscape {
            let font = egui::FontId::proportional(13.0);
            let (lo, hi) = if l.surface { (Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, 4.0, 4.0)) } else { (Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, 6.0, 4.0)) };
            for (k, end) in [Vec3::new(hi.x, lo.y, lo.z), Vec3::new(lo.x, hi.y, lo.z), Vec3::new(lo.x, lo.y, hi.z)].into_iter().enumerate() {
                if let Some((at, _)) = self.camera.project(end, rect) { painter.text(at, egui::Align2::LEFT_CENTER, &l.axes[k], font.clone(), Color32::from_gray(220)); }
            }
            if let Some(p) = response.hover_pos() && let Some(pt) = self.pick_point(p, rect) {
                painter.text(p + egui::vec2(14.0, -14.0), egui::Align2::LEFT_BOTTOM, &pt.info, font, Color32::YELLOW);
            }
        }
        if let Some(drag) = self.throw_drag && let Some(start) = response.interact_pointer_pos() {
            painter.arrow(start - drag, drag, Stroke::new(2.0, Color32::YELLOW));
        }
        if let (Some(aim), Some(i)) = (self.key_throw, self.selected)
            && let Some((at, _)) = self.camera.project(self.scene.world.body(self.objects[i].handle).transform.position, rect) {
            painter.arrow(at, aim, Stroke::new(2.0, Color32::YELLOW));
        }
    }

    /// Throw (PRD DragToThrow): impulse along a screen-space vector in the camera plane, plus a little lift.
    fn throw(&mut self, i: usize, drag: egui::Vec2) {
        let (r, u, _) = self.camera.basis();
        let b = self.scene.world.body_mut(self.objects[i].handle);
        let dir = r * drag.x as f64 - u * drag.y as f64 + Vec3::new(0.0, 0.3 * drag.length() as f64, 0.0);
        let p = b.transform.position;
        let m = b.mass();
        b.apply_impulse_at_point(dir * (0.02 * m), p);
    }

    /// Keyboard equivalents for every mouse action (PRD §6.6). Handled keys are consumed before the
    /// panels are drawn, so they don't also move egui's widget focus or press a focused button.
    fn keyboard(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() { return; } // typing into a field (e.g. a slider's number)
        // The viewer owns Tab and the arrows (PRD §6.6); drop egui's widget focus so they don't also hop
        // between widgets. Screen readers still reach every widget through AccessKit actions.
        ctx.memory_mut(|m| if let Some(id) = m.focused() { m.surrender_focus(id) });
        use egui::{Key, Modifiers};
        let shift = ctx.input(|i| i.modifiers.shift);
        let pressed = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let (tab, esc, enter, t, space, r) = (pressed(Key::Tab), pressed(Key::Escape), pressed(Key::Enter), pressed(Key::T), pressed(Key::Space), pressed(Key::R));
        let (left, right, up, down) = (pressed(Key::ArrowLeft), pressed(Key::ArrowRight), pressed(Key::ArrowUp), pressed(Key::ArrowDown));
        let (pgup, pgdn, open, close, p, n, b) = (pressed(Key::PageUp), pressed(Key::PageDown), pressed(Key::OpenBracket), pressed(Key::CloseBracket), pressed(Key::P), pressed(Key::N), pressed(Key::B));
        let (plus, minus) = (pressed(Key::Plus) || pressed(Key::Equals), pressed(Key::Minus));

        if space { self.paused = !self.paused; }
        if r { self.reset(); }
        if esc { self.selected = None; self.selected_node = None; self.key_throw = None; }
        if plus { self.camera.distance = (self.camera.distance * 0.9).max(3.0); }
        if minus { self.camera.distance = (self.camera.distance * 1.1).min(60.0); }
        if self.guided && !self.spec.steps.is_empty() {
            if n && self.step + 1 < self.spec.steps.len() { self.go_to_step(self.step + 1); }
            if b && self.step > 0 { self.go_to_step(self.step - 1); }
        }
        if tab {
            // Cycle movable objects, or map nodes when there are none.
            let movable: Vec<usize> = (0..self.objects.len()).filter(|&i| self.scene.world.body(self.objects[i].handle).body_type == BodyType::Dynamic).collect();
            let step = |cur: Option<usize>, list: &[usize]| -> Option<usize> {
                if list.is_empty() { return None; }
                let pos = cur.and_then(|c| list.iter().position(|&x| x == c));
                Some(list[match (pos, shift) { (None, false) => 0, (None, true) => list.len() - 1, (Some(k), false) => (k + 1) % list.len(), (Some(k), true) => (k + list.len() - 1) % list.len() }])
            };
            if !movable.is_empty() { self.selected = step(self.selected, &movable); self.selected_node = None; }
            else { let all: Vec<usize> = (0..self.map.nodes.len()).collect(); self.selected_node = step(self.selected_node, &all); }
            self.key_throw = None;
        }
        if t && self.selected.is_some() { self.key_throw = if self.key_throw.is_some() { None } else { Some(egui::Vec2::ZERO) }; }
        let (dx, dy) = ((right as i32 - left as i32) as f32, (down as i32 - up as i32) as f32);
        match (self.selected, self.key_throw.as_mut()) {
            (Some(_), Some(aim)) => *aim += egui::vec2(dx, dy) * 20.0, // aim the throw
            (Some(i), None) => {
                // Move the selected object (world x/z with arrows, y with PageUp/PageDown).
                let d = Vec3::new(dx as f64, (pgup as i32 - pgdn as i32) as f64, dy as f64) * 0.25;
                if d.length() > 0.0 {
                    let body = self.scene.world.body_mut(self.objects[i].handle);
                    body.transform.position = body.transform.position + d;
                    body.linear_velocity = Vec3::ZERO;
                    body.angular_velocity = Vec3::ZERO;
                }
            }
            (None, _) => {
                self.camera.yaw -= dx * 0.1;
                self.camera.pitch = (self.camera.pitch - dy * 0.08).clamp(0.05, 1.5);
                if pgup { self.camera.distance = (self.camera.distance * 0.9).max(3.0); }
                if pgdn { self.camera.distance = (self.camera.distance * 1.1).min(60.0); }
            }
        }
        if enter && let (Some(aim), Some(i)) = (self.key_throw.take(), self.selected) { self.throw(i, aim); }
        // Parameters: P picks one, [ and ] change it by a step.
        let sliders: Vec<usize> = (0..self.spec.params.len()).filter(|&k| matches!(self.spec.params[k], Param::Slider { .. })).collect();
        if !sliders.is_empty() {
            if p { self.focused_param = sliders[(sliders.iter().position(|&k| k == self.focused_param).map_or(0, |x| x + 1)) % sliders.len()]; }
            if !sliders.contains(&self.focused_param) { self.focused_param = sliders[0]; }
            if open || close {
                if let Param::Slider { name, range: (lo, hi), step, .. } = &self.spec.params[self.focused_param] {
                    let inc = if *step > 0.0 { *step } else { (hi - lo) / 50.0 };
                    if let Some(ParamValue::Number(x)) = self.params.get_mut(name) {
                        *x = (*x + if close { inc } else { -inc }).clamp(*lo, *hi);
                    }
                }
                self.reset();
            }
        }
    }

    /// What lumen-render should draw this frame.
    pub fn drawables(&self) -> Vec<Drawable> {
        let mut out: Vec<Drawable> = self.map.edges.iter().map(|&(a, b)| {
            let (pa, pb) = (self.map.nodes[a].pos, self.map.nodes[b].pos);
            let d = pb - pa;
            Drawable { shape: Shape::Capsule { half_height: d.length() / 2.0, radius: 0.025 },
                transform: Transform { position: (pa + pb) * 0.5, orientation: rotation_from_y(d) }, color: Color32::from_gray(120), fixed: true, selected: false }
        }).collect();
        out.extend(self.map.nodes.iter().enumerate().map(|(i, n)| Drawable {
            shape: Shape::Sphere { radius: node_radius(&n.kind) }, transform: at(n.pos.x, n.pos.y, n.pos.z),
            color: map::color(&n.kind), fixed: true, selected: self.selected_node == Some(i),
        }));
        for w in &self.scene.waves { out.extend(wave_drawables(w)); }
        if let Some(l) = &self.landscape {
            let (lo, hi) = (Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, if l.surface { 4.0 } else { 6.0 }, 4.0));
            for end in [Vec3::new(hi.x, lo.y, lo.z), Vec3::new(lo.x, hi.y, lo.z), Vec3::new(lo.x, lo.y, hi.z)] { out.push(segment(lo, end, 0.02, Color32::from_gray(170))); }
            let r = if l.points.len() < 200 { 0.15 } else { 0.08 }; // few rows: bigger points, easier to hover
            out.extend(l.points.iter().map(|p| if l.surface { slab(p.pos, Vec3::new(0.1, 0.04, 0.1), p.color) } else { ball(p.pos, r, p.color) }));
        }
        out.extend(self.objects.iter().enumerate().map(|(i, o)| {
            let b = self.scene.world.body(o.handle);
            Drawable {
                shape: b.shape.expect("Spec bodies always have shapes"),
                transform: self.scene.world.interpolated_transform(o.handle, self.alpha),
                color: if b.settings.simulate { o.color } else { Color32::from_gray(150) },
                fixed: b.body_type == BodyType::Static,
                selected: self.selected == Some(i),
            }
        }));
        out
    }

    fn panel(&mut self, ui: &mut egui::Ui) {
        ui.heading(&self.spec.title);
        if !self.spec.steps.is_empty() { ui.checkbox(&mut self.guided, "Guided steps (off = free explore)"); }
        if self.guided && !self.spec.steps.is_empty() {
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
            for (k, p) in self.spec.params.clone().into_iter().enumerate() {
                let focused = k == self.focused_param && matches!(p, Param::Slider { .. });
                let value = self.params.get_mut(p.name()).expect("defaults cover every param");
                match (&p, value) {
                    (Param::Slider { name, unit, range: (lo, hi), step, .. }, ParamValue::Number(x)) => {
                        let mut slider = egui::Slider::new(x, *lo..=*hi).text(format!("{name} ({unit})"));
                        if *step > 0.0 { slider = slider.step_by(*step); }
                        ui.horizontal(|ui| {
                            changed |= ui.add(slider).changed();
                            trust_badge(ui, self.spec.labels.get(name));
                            if focused { ui.label(egui::RichText::new("[ ]").small().weak()).on_hover_text("Keys [ and ] change this; P picks another"); }
                        });
                    }
                    (Param::Toggle { name, .. }, ParamValue::Switch(on)) => { ui.horizontal(|ui| { changed |= ui.checkbox(on, name.as_str()).changed(); trust_badge(ui, self.spec.labels.get(name)); }); }
                    _ => {}
                }
            }
            if changed { self.reset(); } // params set starting conditions, so the scene restarts
        }
        if !self.map.nodes.is_empty() {
            ui.separator();
            ui.heading("Selected idea");
            match self.selected_node {
                None => { ui.label("Click a node to see where it came from."); }
                Some(i) => {
                    let n = &self.map.nodes[i];
                    ui.label(egui::RichText::new(&n.label).strong());
                    ui.label(egui::RichText::new(&n.kind).small());
                    ui.label(egui::RichText::new("Why?").strong());
                    for line in why_lines(self.spec.labels.get(&n.id)) { ui.label(line); }
                }
            }
        }
        if !self.scene.waves.is_empty() {
            ui.separator();
            ui.heading("Waves");
            ui.horizontal(|ui| {
                if ui.button(if self.paused { "Run" } else { "Pause" }).clicked() { self.paused = !self.paused; }
                if ui.button("Reset").clicked() { self.reset(); }
            });
            for w in &self.scene.waves { ui.label(wave_readout(&w.setup)); }
            let grade = match self.scene.grade { Grade::VerifiedEngineering => "Verified engineering", Grade::SimplifiedPreview => "Simplified preview" };
            ui.label(format!("Physics grade: {grade}"));
        }
        if let Some(l) = &self.landscape {
            ui.separator();
            ui.heading(if l.surface { "Surface" } else { "Data landscape" });
            ui.label(&l.summary);
            ui.label(egui::RichText::new("Hover a point to see its values.").small().weak());
        }
        if self.objects.is_empty() { return; } // nothing more to show (a Concept Map or a wave demo)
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
        let rule_labels: Vec<(&String, &Label)> = self.spec.labels.iter().filter(|(k, _)| self.spec.rules.iter().any(|r| r.kind() == k.as_str())).collect();
        if !rule_labels.is_empty() {
            ui.label(egui::RichText::new("Where the numbers come from").strong());
            for (k, l) in rule_labels {
                let first = why_lines(Some(l));
                ui.label(format!("{k}: {}", first.join(" ")));
            }
        }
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
        let name = self.objects[i].name.clone();
        ui.label(egui::RichText::new("Why?").strong());
        for line in why_lines(self.spec.labels.get(&name)) { ui.label(line); }
    }
}

/// The numbers a learner should see for a wave setup.
fn wave_readout(setup: &WaveSetup) -> String {
    match *setup {
        WaveSetup::String { length, mode, speed } => format!("Mode {mode:.0}: wavelength 2L/n = {:.3} m, frequency n·c/(2L) = {:.3} Hz, {:.0} node(s) between the ends",
            2.0 * length / mode, mode * speed / (2.0 * length), mode - 1.0),
        WaveSetup::TwoSource { wavelength, separation, screen } => format!("Fringe spacing λL/d = {:.3} mm (λ = {:.0} nm, d = {:.3} mm, L = {screen:.2} m)",
            wavelength * screen / separation * 1e3, wavelength * 1e9, separation * 1e3),
        WaveSetup::Refraction { n1, n2, angle_deg } => {
            let s = n1 / n2 * angle_deg.to_radians().sin();
            if s > 1.0 { format!("θ1 = {angle_deg:.0}° is past the critical angle {:.1}°: total internal reflection", (n2 / n1).asin().to_degrees()) }
            else { format!("Snell: {n1:.2} sin {angle_deg:.0}° = {n2:.2} sin θ2, so θ2 = {:.1}°", s.asin().to_degrees()) }
        }
    }
}

/// Unit direction of the incident ray (travelling down onto the y = 0 interface) and of the outgoing ray
/// (refracted, or reflected when the flag is true), from lumen-sim's optics.
fn refraction_rays(n1: f64, n2: f64, angle_deg: f64) -> (Vec3, (Vec3, bool)) {
    let a = angle_deg.to_radians();
    let inc = Vec3::new(a.sin(), -a.cos(), 0.0);
    let normal = Vec3::new(0.0, 1.0, 0.0);
    let out = match lumen_sim::optics::refract(inc, normal, n1, n2) { Some(t) => (t, false), None => (lumen_sim::optics::reflect(inc, normal), true) };
    (inc, out)
}

fn segment(a: Vec3, b: Vec3, radius: f64, color: Color32) -> Drawable {
    let d = b - a;
    Drawable { shape: Shape::Capsule { half_height: d.length() / 2.0, radius }, transform: Transform { position: (a + b) * 0.5, orientation: rotation_from_y(d) }, color, fixed: true, selected: false }
}

fn ball(p: Vec3, radius: f64, color: Color32) -> Drawable {
    Drawable { shape: Shape::Sphere { radius }, transform: at(p.x, p.y, p.z), color, fixed: true, selected: false }
}

fn slab(centre: Vec3, half: Vec3, color: Color32) -> Drawable {
    Drawable { shape: Shape::Cuboid { half_extents: half }, transform: at(centre.x, centre.y, centre.z), color, fixed: true, selected: false }
}

/// Wave demonstrations as drawables.
fn wave_drawables(w: &lumen_core::build::WaveRun) -> Vec<Drawable> {
    let mut out = Vec::new();
    match w.setup {
        WaveSetup::String { length, .. } => {
            let s = w.string.as_ref().expect("string setups carry a solver");
            let scale = if length > 12.0 { 12.0 / length } else { 1.0 }; // keep long strings on screen
            let half = length * scale / 2.0;
            let mut pts = vec![Vec3::new(-half, 1.5, 0.0)];
            pts.extend(s.displacement().iter().enumerate().map(|(i, u)| Vec3::new(s.x(i) * scale - half, 1.5 + u * 0.8, 0.0)));
            pts.push(Vec3::new(half, 1.5, 0.0));
            for pair in pts.windows(2) { out.push(segment(pair[0], pair[1], 0.02, Color32::from_rgb(240, 200, 90))); }
            for p in [pts[0], pts[pts.len() - 1]] { out.push(slab(p - Vec3::new(0.0, 0.75, 0.0), Vec3::new(0.08, 0.75, 0.08), Color32::from_rgb(170, 175, 185))); }
        }
        WaveSetup::TwoSource { wavelength, separation, screen } => {
            let spacing = wavelength * screen / separation;
            for z in [-0.6, 0.6] { out.push(ball(Vec3::new(-4.0, 1.25, z), 0.2, Color32::from_rgb(240, 160, 60))); }
            // Screen strip k shows the physical screen position y = (k / n - 0.5) * 6 fringe spacings.
            let n = 160;
            let at_screen = |y: f64| lumen_sim::waves::two_source_intensity(lumen_sim::Vec3::new(screen, y, 0.0),
                lumen_sim::Vec3::new(0.0, separation / 2.0, 0.0), lumen_sim::Vec3::new(0.0, -separation / 2.0, 0.0), wavelength);
            let peak = at_screen(0.0);
            for k in 0..n {
                let y = (k as f64 / (n - 1) as f64 - 0.5) * 6.0 * spacing;
                let b = (at_screen(y) / peak).clamp(0.0, 1.0);
                let c = Color32::from_rgb((40.0 + 215.0 * b) as u8, (40.0 + 200.0 * b) as u8, (50.0 + 90.0 * b) as u8);
                let z = (k as f64 / (n - 1) as f64 - 0.5) * 8.0;
                out.push(slab(Vec3::new(4.0, 1.25, z), Vec3::new(0.05, 1.25, 8.0 / n as f64 / 2.0), c));
            }
        }
        WaveSetup::Refraction { n1, n2, angle_deg } => {
            let (inc, (outd, _)) = refraction_rays(n1, n2, angle_deg);
            let shade = (60.0 + 60.0 * (n2 - 1.0).clamp(0.0, 1.5)) as u8;
            out.push(slab(Vec3::new(0.0, -1.5, 0.0), Vec3::new(4.0, 1.5, 1.5), Color32::from_rgb(50, shade, shade + 40)));
            out.push(segment(Vec3::new(0.0, -3.0, 0.0), Vec3::new(0.0, 3.0, 0.0), 0.01, Color32::from_gray(150)));
            out.push(segment(-inc * 4.0, Vec3::ZERO, 0.04, Color32::from_rgb(255, 230, 90)));
            out.push(segment(Vec3::ZERO, outd * 4.0, 0.04, Color32::from_rgb(255, 150, 60)));
        }
    }
    out
}

fn node_radius(kind: &str) -> f64 { if kind == "Concept" { 0.45 } else { 0.3 } }

/// Rotation taking the +y axis onto direction `d` (for drawing links as capsules).
fn rotation_from_y(d: Vec3) -> Quat {
    let len = d.length();
    if len < 1e-12 { return Quat::IDENTITY; }
    let (y, u) = (Vec3::new(0.0, 1.0, 0.0), d * (1.0 / len));
    let c = y.dot(u);
    if c < -0.999_999 { return Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), std::f64::consts::PI); }
    let axis = y.cross(u);
    if axis.length() < 1e-12 { return Quat::IDENTITY; }
    Quat::from_axis_angle(axis, c.clamp(-1.0, 1.0).acos())
}

fn trust_name(t: Trust) -> &'static str {
    match t { Trust::Sourced => "Sourced", Trust::Template => "Template", Trust::Assumed => "Assumed", Trust::AiGenerated => "AI-generated, verify" }
}

fn trust_badge(ui: &mut egui::Ui, label: Option<&Label>) {
    if let Some(l) = label {
        let r = ui.label(egui::RichText::new(trust_name(l.trust)).small().weak());
        if let Some(p) = l.provenance.first() { r.on_hover_text(format!("\u{201c}{}\u{201d}\n{} · {}", p.quote, p.doc, locator_text(&p.locator))); }
    }
}

/// Where in the document a passage is.
fn locator_text(l: &Locator) -> String {
    match l {
        Locator::Heading { path, line } => if path.is_empty() { format!("line {line}") } else { format!("line {line} ({})", path.join(" › ")) },
        Locator::Page { n, .. } => format!("page {n}"),
        Locator::Line { file, line } => format!("{file}, line {line}"),
        Locator::Cell { idx, line } => format!("cell {idx}, line {line}"),
        Locator::Row { row, col } => if col.is_empty() { format!("row {row}") } else { format!("row {row}, column {col}") },
        Locator::Dom { path } => path.clone(),
        Locator::Pointer { json_pointer } => json_pointer.clone(),
    }
}

/// "Why?" for an element (PRD US6, offline retrieval): its trust label and the source passages behind it.
fn why_lines(label: Option<&Label>) -> Vec<String> {
    let Some(l) = label else { return vec!["No source recorded for this element.".into()] };
    let mut out = vec![trust_name(l.trust).to_string()];
    if l.provenance.is_empty() {
        out.push(match l.trust {
            Trust::Template => "A default from the template, not from the document.".into(),
            Trust::Assumed => "Assumed by the generator; the document does not state it.".into(),
            _ => "No passage recorded.".into(),
        });
    }
    for p in &l.provenance {
        if !p.quote.is_empty() { out.push(format!("\u{201c}{}\u{201d}", p.quote)); }
        out.push(format!("{} · {}", p.doc, locator_text(&p.locator)));
    }
    out
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.keyboard(ui.ctx());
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
                ui.label(egui::RichText::new("Keys: Tab select · arrows/PgUp/PgDn move (or orbit) · T aim, Enter throw · P, [ ] parameter · Space pause · R reset · N/B step · +/- zoom · Esc deselect").small().weak());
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

#[cfg(test)]
mod why_tests {
    use super::*;
    use egui_kittest::Harness;

    fn generated(doc: &str, text: &str) -> Session {
        let g = lumen_ingest::ingest_markdown(doc, text).unwrap().graph;
        lumen_gen::generate_auto(&g).unwrap().0
    }

    #[test]
    fn why_shows_sources_for_document_values_and_says_so_for_defaults() {
        let spec = generated("notes.md", include_str!("../../../examples/projectile-notes.md"));
        let g = why_lines(spec.labels.get("Gravity"));
        assert_eq!(g[0], "Sourced");
        assert!(g.iter().any(|l| l.contains("9.81")), "{g:?}");
        assert!(g.iter().any(|l| l.contains("notes.md · line 11")), "{g:?}");
        let ball = why_lines(spec.labels.get("ball"));
        assert_eq!(ball, ["Template", "A default from the template, not from the document."]);
        assert_eq!(why_lines(None), ["No source recorded for this element."]);
    }

    /// PRD §15.1: an unmatched document opens as a Concept Map, and clicking a node shows its source.
    #[test]
    fn clicking_a_concept_map_node_selects_it_and_its_source_is_shown() {
        let spec = generated("poem.md", "# Poetry\n\nRoses are **red**.\n\n## Form\n\nA sonnet has fourteen lines.\n");
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 760.0)).build_eframe(move |_| { let mut v = Viewer::new(spec, false); v.paused = true; v });
        h.step();
        let (i, at) = {
            let v = h.state();
            assert!(v.objects.is_empty() && v.map.nodes.len() == 3, "a map (Poetry, red, Form), nothing to simulate");
            let i = v.map.nodes.iter().position(|n| n.label == "Form").unwrap();
            (i, v.camera.project(v.map.nodes[i].pos, v.view_rect).unwrap().0)
        };
        h.hover_at(at); h.step(); h.drag_at(at); h.step(); h.drop_at(at); h.step(); h.step();
        let v = h.state();
        assert_eq!(v.selected_node, Some(i));
        let why = why_lines(v.spec.labels.get(&v.map.nodes[i].id));
        assert!(why.iter().any(|l| l.contains("poem.md · line 5")), "{why:?}");
    }

    #[test]
    fn links_point_from_node_to_node() {
        let d = Vec3::new(1.0, 2.0, -0.5);
        let q = rotation_from_y(d);
        assert!(((q * Vec3::new(0.0, 1.0, 0.0)) - d.normalized()).length() < 1e-12);
        assert!(((rotation_from_y(Vec3::new(0.0, -3.0, 0.0)) * Vec3::new(0.0, 1.0, 0.0)) - Vec3::new(0.0, -1.0, 0.0)).length() < 1e-12);
    }
}

#[cfg(test)]
mod keyboard_tests {
    //! Every mouse action has a keyboard path (PRD §6.6), driven through the real UI with egui_kittest.
    use super::*;
    use egui::Key;
    use egui_kittest::Harness;

    fn harness(spec: Session) -> Harness<'static, Viewer> {
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 760.0)).build_eframe(move |_| { let mut v = Viewer::new(spec, false); v.paused = true; v });
        h.step();
        h
    }
    fn key(h: &mut Harness<'_, Viewer>, k: Key) { h.key_press(k); h.step(); }

    #[test]
    fn tab_selects_arrows_move_and_t_enter_throws() {
        let mut h = harness(load_spec(None).unwrap());
        key(&mut h, Key::Tab);
        let i = h.state().selected.expect("Tab selects the first movable object");
        let start = h.state().scene.world.body(h.state().objects[i].handle).transform.position;
        key(&mut h, Key::ArrowRight);
        key(&mut h, Key::PageUp);
        let moved = h.state().scene.world.body(h.state().objects[i].handle).transform.position;
        assert!(((moved - start) - Vec3::new(0.25, 0.25, 0.0)).length() < 1e-12, "moved {:?}", moved - start);
        key(&mut h, Key::T);
        for _ in 0..4 { key(&mut h, Key::ArrowRight); }
        key(&mut h, Key::Enter);
        let v = h.state().scene.world.body(h.state().objects[i].handle).linear_velocity;
        assert!(v.length() > 0.5 && h.state().key_throw.is_none(), "thrown: {v:?}");
        key(&mut h, Key::Tab);
        assert_ne!(h.state().selected, Some(i), "Tab moves on");
        key(&mut h, Key::Escape);
        assert_eq!(h.state().selected, None);
    }

    #[test]
    fn space_pauses_brackets_change_the_focused_param_and_n_steps() {
        let lesson = load_spec(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/projectile.ron"))).unwrap();
        let mut h = harness(lesson);
        key(&mut h, Key::Space);
        assert!(!h.state().paused);
        key(&mut h, Key::Space);
        assert!(h.state().paused);
        assert_eq!(h.state().params["angle"], ParamValue::Number(45.0));
        key(&mut h, Key::CloseBracket);
        assert_eq!(h.state().params["angle"], ParamValue::Number(46.0), "] adds one slider step");
        key(&mut h, Key::P);
        key(&mut h, Key::OpenBracket);
        assert_eq!(h.state().params["speed"], ParamValue::Number(11.5), "P moved focus to speed; [ takes a step off");
        key(&mut h, Key::N);
        assert_eq!(h.state().step, 1);
        key(&mut h, Key::B);
        assert_eq!(h.state().step, 0);
    }

    #[test]
    fn with_nothing_selected_arrows_orbit_and_plus_minus_zoom() {
        let mut h = harness(load_spec(None).unwrap());
        let (yaw, dist) = (h.state().camera.yaw, h.state().camera.distance);
        key(&mut h, Key::ArrowLeft);
        key(&mut h, Key::Minus);
        assert!(h.state().camera.yaw > yaw && h.state().camera.distance > dist);
    }
}

#[cfg(test)]
mod wave_view_tests {
    use super::*;

    fn spec(setup: &str) -> Session {
        Session::from_ron(&format!(r#"Session(version: 1, seed: 0, title: "W", archetype: "waves", level: Intro, entities: [Wave(id: "w", setup: {setup})])"#)).unwrap()
    }

    #[test]
    fn hovering_a_data_point_names_its_row() {
        let spec = Session::from_ron(r#"Session(version: 1, seed: 0, title: "D", archetype: "data_landscape", level: Intro, entities: [Surface(id: "data", source: Dataset("m.csv"))])"#).unwrap();
        let mut v = Viewer::new(spec, false);
        let cols: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let rows: Vec<Vec<String>> = [["1", "2", "3"], ["4", "5", "6"]].iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect();
        v.set_table("m.csv", &cols, &rows).unwrap();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let target = v.landscape.as_ref().unwrap().points[1].pos;
        let (at, _) = v.camera.project(target, rect).unwrap();
        assert!(v.pick_point(at + egui::vec2(3.0, 0.0), rect).unwrap().info.starts_with("m.csv row 2 (line 3)"));
        assert!(v.drawables().len() >= 2 + 3, "points and axes are drawn");
    }

    #[test]
    fn readouts_match_the_physics() {
        assert!(wave_readout(&WaveSetup::String { length: 2.0, mode: 3.0, speed: 4.0 }).contains("wavelength 2L/n = 1.333 m, frequency n·c/(2L) = 3.000 Hz, 2 node(s)"));
        assert!(wave_readout(&WaveSetup::TwoSource { wavelength: 6e-7, separation: 2e-4, screen: 1.0 }).contains("3.000 mm"));
        assert!(wave_readout(&WaveSetup::Refraction { n1: 1.0, n2: 1.5, angle_deg: 30.0 }).contains("θ2 = 19.5°"));
        assert!(wave_readout(&WaveSetup::Refraction { n1: 1.5, n2: 1.0, angle_deg: 60.0 }).contains("total internal reflection"));
        let (inc, (out, reflected)) = refraction_rays(1.0, 1.5, 30.0);
        assert!(!reflected && (inc.x - 1.5 * out.x).abs() < 1e-12, "n1 sin θ1 = n2 sin θ2");
    }

    #[test]
    fn each_wave_setup_draws_and_the_string_moves() {
        for (setup, at_least) in [("String(length: 2.0, mode: 2, speed: 4.0)", 200), ("TwoSource(wavelength: 5e-7, separation: 1e-4, screen: 1.0)", 160), ("Refraction(n1: 1.0, n2: 1.5, angle_deg: 40)", 4)] {
            let mut v = Viewer::new(spec(setup), false);
            let first = v.drawables();
            assert!(first.len() >= at_least, "{setup}: {} drawables", first.len());
            if setup.starts_with("String") {
                v.scene.advance(0.1);
                let moved = v.drawables().iter().zip(&first).any(|(a, b)| (a.transform.position - b.transform.position).length() > 1e-6);
                assert!(moved, "the string animates");
            }
        }
    }
}

