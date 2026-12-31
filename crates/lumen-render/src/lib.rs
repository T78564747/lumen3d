//! lumen-render (PRD §8.3): draws a scene. The GPU path is an instanced wgpu renderer inside egui's
//! render pass (`gpu`, the M0 engine decision, PRD §8.2); without wgpu it falls back to projecting shapes
//! onto egui's 2D painter (`draw_cpu`). Callers describe the scene as a list of `Drawable`s.

pub mod gpu;
pub mod offscreen;

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumen_sim::{Quat, Shape, Transform, Vec3};

/// One thing to draw this frame.
#[derive(Clone, Copy, Debug)]
pub struct Drawable {
    pub shape: Shape,
    pub transform: Transform,
    pub color: Color32,
    /// Fixed boxes (floors, walls) get the checkerboard and cast no shadow.
    pub fixed: bool,
    pub selected: bool,
}

/// Orbit camera around `target`.
#[derive(Clone, Copy, Debug)]
pub struct Camera { pub yaw: f32, pub pitch: f32, pub distance: f32, pub target: Vec3, pub fov_y: f32 }

impl Camera {
    pub fn eye(&self) -> Vec3 {
        let (y, p) = (self.yaw as f64, self.pitch as f64);
        self.target + Vec3::new(p.cos() * y.sin(), p.sin(), p.cos() * y.cos()) * self.distance as f64
    }
    /// Right, up and forward unit vectors.
    pub fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let f = (self.target - self.eye()).normalized();
        let r = f.cross(Vec3::new(0.0, 1.0, 0.0)).normalized();
        (r, r.cross(f), f)
    }
    pub fn focal(&self, rect: Rect) -> f64 { rect.height() as f64 / (2.0 * (self.fov_y as f64 / 2.0).tan()) }

    /// Screen position and depth of a world point; None when behind the camera.
    pub fn project(&self, p: Vec3, rect: Rect) -> Option<(Pos2, f64)> {
        let (r, u, f) = self.basis();
        let d = p - self.eye();
        let z = d.dot(f);
        if z < 0.05 { return None; }
        let k = self.focal(rect) / z;
        Some((rect.center() + egui::vec2((d.dot(r) * k) as f32, (-d.dot(u) * k) as f32), z))
    }

    /// World-space ray (origin, unit direction) through a screen position.
    pub fn ray(&self, s: Pos2, rect: Rect) -> (Vec3, Vec3) {
        let (r, u, f) = self.basis();
        let focal = self.focal(rect);
        let o = s - rect.center();
        (self.eye(), (f + r * (o.x as f64 / focal) - u * (o.y as f64 / focal)).normalized())
    }
}


/// The scene as GPU instances: objects by mesh, then translucent blob shadows.
pub fn gpu_frame(cam: &Camera, rect: Rect, items: &[Drawable]) -> gpu::Frame {
    let f3 = |v: Vec3| [v.x as f32, v.y as f32, v.z as f32];
    let linear = |c: Color32| { let f = |v: u8| (v as f32 / 255.0).powf(2.2); [f(c.r()), f(c.g()), f(c.b()), 1.0] };
    let inst = |p: Vec3, q: Quat, s: [f32; 3], mode: f32, color: [f32; 4]| gpu::Instance {
        translation: [p.x as f32, p.y as f32, p.z as f32, 0.0], rotation: [q.x as f32, q.y as f32, q.z as f32, q.w as f32],
        scale_mode: [s[0], s[1], s[2], mode], color };
    let (mut cubes, mut spheres, mut cylinders, mut shadows) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for d in items {
        let t = d.transform;
        let c = linear(if d.selected { shade(d.color, 1.45) } else { d.color });
        match d.shape {
            // Fixed boxes are floors and walls: drawn with the checkerboard.
            Shape::Cuboid { half_extents: h } => cubes.push(inst(t.position, t.orientation, f3(h), if d.fixed { 1.0 } else { 0.0 }, c)),
            Shape::Sphere { radius: r } => spheres.push(inst(t.position, Quat::IDENTITY, [r as f32; 3], 0.0, c)),
            Shape::Capsule { half_height, radius } => {
                let r = radius as f32;
                cylinders.push(inst(t.position, t.orientation, [r, half_height as f32, r], 0.0, c));
                let axis = t.orientation * Vec3::new(0.0, half_height, 0.0);
                for p in [t.position + axis, t.position - axis] { spheres.push(inst(p, Quat::IDENTITY, [r; 3], 0.0, c)); }
            }
        }
        if d.fixed { continue; }
        let h = t.position.y.max(0.0) as f32;
        let k = 1.0 / (1.0 + 0.25 * h);
        let r = bounding_radius(d.shape) as f32 * 0.9 * k;
        shadows.push(inst(Vec3::new(t.position.x, 0.003, t.position.z), Quat::IDENTITY, [r, 0.001, r], 2.0, [0.0, 0.0, 0.0, 0.45 * k]));
    }
    let aspect = rect.width() / rect.height().max(1.0);
    let view_proj = gpu::mul(gpu::perspective(cam.fov_y, aspect, 0.05, 200.0), gpu::look_at(f3(cam.eye()), f3(cam.target), [0.0, 1.0, 0.0]));
    let e = cam.eye();
    gpu::Frame {
        uniforms: gpu::Uniforms { view_proj, eye: [e.x as f32, e.y as f32, e.z as f32, 1.0], light: [0.4, 1.0, 0.3, 0.0] },
        groups: vec![(gpu::Mesh::Cube, cubes), (gpu::Mesh::Sphere, spheres), (gpu::Mesh::Cylinder, cylinders), (gpu::Mesh::Cylinder, shadows)],
    }
}

/// CPU fallback: a floor grid, blob shadows, then moving objects far to near (painter's algorithm).
pub fn draw_cpu(painter: &egui::Painter, cam: &Camera, rect: Rect, items: &[Drawable]) {
    let light = Vec3::new(0.4, 1.0, 0.3).normalized();
    // Floor slabs first, at their real size, with a 1 m grid on top (the GPU draws a checkerboard); other fixed
    // items (pivots, wave strings, plots) are drawn with the objects, without shadows.
    let floor_like = |d: &Drawable| d.fixed && matches!(d.shape, Shape::Cuboid { half_extents: h } if d.transform.position.y + h.y <= 0.05);
    for d in items.iter().filter(|d| floor_like(d)) {
        let Shape::Cuboid { half_extents: h } = d.shape else { continue };
        draw_box(painter, cam, rect, d.transform, h, d.color, light, Stroke::NONE);
        let grid = Stroke::new(1.0, shade(d.color, 1.25));
        let at = |x: f64, z: f64| d.transform.position + d.transform.orientation * Vec3::new(x, h.y + 0.002, z);
        let step = (h.x.max(h.z) / 40.0).ceil().max(1.0); // at most about 80 lines a side
        let lines = |half: f64| (0..).map(move |k| -half + k as f64 * step).take_while(move |v| *v <= half + 1e-9);
        for x in lines(h.x) { if let Some(seg) = project_segment(cam, rect, at(x, -h.z), at(x, h.z)) { painter.line_segment(seg, grid); } }
        for z in lines(h.z) { if let Some(seg) = project_segment(cam, rect, at(-h.x, z), at(h.x, z)) { painter.line_segment(seg, grid); } }
    }
    let mut order: Vec<(&Drawable, f64)> = items.iter().filter(|d| !floor_like(d)).filter_map(|d| cam.project(d.transform.position, rect).map(|(_, z)| (d, z))).collect();
    for &(d, _) in order.iter().filter(|(d, _)| !d.fixed) {
        let t = d.transform;
        let r = bounding_radius(d.shape) * 0.9;
        let scale = 1.0 / (1.0 + 0.25 * t.position.y.max(0.0));
        let pts: Vec<Pos2> = (0..16).filter_map(|k| {
            let a = k as f64 / 16.0 * std::f64::consts::TAU;
            cam.project(Vec3::new(t.position.x + r * scale * a.cos(), 0.001, t.position.z + r * scale * a.sin()), rect).map(|p| p.0)
        }).collect();
        if pts.len() == 16 { painter.add(egui::Shape::convex_polygon(pts, Color32::from_black_alpha((90.0 * scale) as u8), Stroke::NONE)); }
    }
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (d, _) in order {
        let (t, base) = (d.transform, d.color);
        let outline = if d.selected { Stroke::new(2.5, Color32::YELLOW) } else { Stroke::NONE };
        match d.shape {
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

/// Distance in front of the eye where polygons and lines are cut (`project` hides points nearer than 0.05).
const NEAR: f64 = 0.06;

/// A polygon on screen, cut at the camera's near plane: a face running past the camera is clipped, not dropped
/// (a long floor under the camera would otherwise vanish).
fn project_clipped(cam: &Camera, rect: Rect, pts: &[Vec3]) -> Vec<Pos2> {
    let (_, _, f) = cam.basis();
    let eye = cam.eye();
    let z = |p: Vec3| (p - eye).dot(f);
    let mut kept = Vec::with_capacity(pts.len() + 2);
    for (i, &a) in pts.iter().enumerate() {
        let b = pts[(i + 1) % pts.len()];
        let (za, zb) = (z(a), z(b));
        if za >= NEAR { kept.push(a); }
        if (za >= NEAR) != (zb >= NEAR) { kept.push(a + (b - a) * ((NEAR - za) / (zb - za))); }
    }
    kept.into_iter().filter_map(|p| cam.project(p, rect).map(|q| q.0)).collect()
}

/// A line segment on screen, cut at the near plane; None when it is wholly behind the camera.
fn project_segment(cam: &Camera, rect: Rect, a: Vec3, b: Vec3) -> Option<[Pos2; 2]> {
    let (_, _, f) = cam.basis();
    let eye = cam.eye();
    let (za, zb) = ((a - eye).dot(f), (b - eye).dot(f));
    if za < NEAR && zb < NEAR { return None; }
    let cut = |p: Vec3, q: Vec3, zp: f64, zq: f64| if zp < NEAR { p + (q - p) * ((NEAR - zp) / (zq - zp)) } else { p };
    Some([cam.project(cut(a, b, za, zb), rect)?.0, cam.project(cut(b, a, zb, za), rect)?.0])
}

/// Radius of a sphere enclosing the shape (picking, shadows).
pub fn bounding_radius(s: Shape) -> f64 {
    match s {
        Shape::Sphere { radius } => radius,
        Shape::Cuboid { half_extents } => half_extents.length(),
        Shape::Capsule { half_height, radius } => half_height + radius,
    }
}

/// Scale a colour's brightness.
pub fn shade(c: Color32, k: f64) -> Color32 {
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
        let pts = project_clipped(cam, rect, &corners.map(|(a, b, c)| corner(a, b, c)));
        if pts.len() >= 3 {
            painter.add(egui::Shape::convex_polygon(pts, shade(base, 0.4 + 0.6 * n.dot(light).max(0.0)), if outline == Stroke::NONE { Stroke::new(1.0, shade(base, 0.35)) } else { outline }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn gpu_frame_has_one_instance_per_item_and_shadows_only_for_moving_ones() {
        let at = |y: f64| Transform { position: Vec3::new(0.0, y, 0.0), orientation: Quat::IDENTITY };
        let d = |shape, fixed| Drawable { shape, transform: at(1.0), color: Color32::WHITE, fixed, selected: false };
        let items = [
            d(Shape::Cuboid { half_extents: Vec3::new(5.0, 0.5, 5.0) }, true),
            d(Shape::Sphere { radius: 0.5 }, false),
            d(Shape::Capsule { half_height: 0.5, radius: 0.2 }, false),
        ];
        let f = gpu_frame(&cam(), screen(), &items);
        let drawn: usize = f.groups.iter().take(3).map(|g| g.1.len()).sum();
        assert_eq!(drawn, 3 + 2, "a capsule is a cylinder and two spheres");
        assert_eq!(f.groups[3].1.len(), 2, "no shadow under the fixed floor");
        assert_eq!(f.groups[0].1[0].scale_mode[3], 1.0, "fixed box uses the checkerboard");
    }
}

/// Render the scene to an RGBA8 image with no window and no GPU (PRD-3 §6 headless `capture_view`): the same
/// shapes `draw_cpu` gives egui's painter are tessellated by egui and filled by a small software rasterizer.
pub fn render_cpu_rgba(cam: &Camera, width: u32, height: u32, items: &[Drawable], background: Color32) -> Vec<u8> {
    render_cpu_rgba_with(cam, width, height, items, background, &|_, _| {})
}

/// [`render_cpu_rgba`] with `overlay` painted over the scene (text included: the font atlas is sampled), e.g. a
/// video's caption.
pub fn render_cpu_rgba_with(cam: &Camera, width: u32, height: u32, items: &[Drawable], background: Color32, overlay: &dyn Fn(&egui::Painter, Rect)) -> Vec<u8> {
    let (w, h) = (width.max(1) as usize, height.max(1) as usize);
    let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
    let ctx = egui::Context::default();
    let input = egui::RawInput { screen_rect: Some(rect), ..Default::default() };
    let mut out = ctx.run_pass(input, |ctx| {
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.rect_filled(rect, 0.0, background);
        draw_cpu(&painter, cam, rect, items);
        overlay(&painter, rect); // painted after the scene, so on top
    });
    // The font atlas (solid shapes read its white texel), assembled from the whole image and any patches.
    let mut atlas: Option<(usize, usize, Vec<Color32>)> = None;
    for d in out.textures_delta.set.remove(&egui::TextureId::default()).unwrap_or_default() {
        let egui::ImageData::Color(img) = &d.image;
        match (d.pos, atlas.as_mut()) {
            (None, _) => atlas = Some((img.width(), img.height(), img.pixels().to_vec())),
            (Some([x0, y0]), Some((aw, _, px))) => for y in 0..img.height() { for x in 0..img.width() { px[(y0 + y) * *aw + x0 + x] = img.pixels()[y * img.width() + x]; } },
            (Some(_), None) => {}
        }
    }
    let mut px = vec![0f32; w * h * 4]; // premultiplied, 0..1
    for p in ctx.tessellate(std::mem::take(&mut out.shapes), 1.0) {
        let egui::epaint::Primitive::Mesh(mesh) = p.primitive else { continue };
        let clip = p.clip_rect.intersect(rect);
        let tex = atlas.as_ref().filter(|_| mesh.texture_id == egui::TextureId::default());
        for tri in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| mesh.vertices[i as usize]);
            fill_triangle(&mut px, w, h, clip, a, b, c, tex);
        }
    }
    px.as_chunks::<4>().0.iter().flat_map(|p| {
        let a = p[3].max(1e-6);
        [p[0] / a, p[1] / a, p[2] / a, p[3]].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    }).collect()
}

/// Fill one triangle, interpolating its premultiplied vertex colours (times the texture, nearest texel, when given)
/// and blending them over what is there.
#[allow(clippy::too_many_arguments)]
fn fill_triangle(px: &mut [f32], w: usize, h: usize, clip: Rect, a: egui::epaint::Vertex, b: egui::epaint::Vertex, c: egui::epaint::Vertex, tex: Option<&(usize, usize, Vec<Color32>)>) {
    let edge = |p: Pos2, q: Pos2, x: f32, y: f32| (q.x - p.x) * (y - p.y) - (q.y - p.y) * (x - p.x);
    let area = edge(a.pos, b.pos, c.pos.x, c.pos.y);
    if area.abs() < 1e-9 { return; }
    let (x0, x1) = (a.pos.x.min(b.pos.x).min(c.pos.x).max(clip.min.x).floor().max(0.0) as usize, a.pos.x.max(b.pos.x).max(c.pos.x).min(clip.max.x).ceil().min(w as f32) as usize);
    let (y0, y1) = (a.pos.y.min(b.pos.y).min(c.pos.y).max(clip.min.y).floor().max(0.0) as usize, a.pos.y.max(b.pos.y).max(c.pos.y).min(clip.max.y).ceil().min(h as f32) as usize);
    let rgba = |v: egui::epaint::Vertex| v.color.to_array().map(|x| x as f32 / 255.0);
    let (ca, cb, cc) = (rgba(a), rgba(b), rgba(c));
    for y in y0..y1 {
        for x in x0..x1 {
            let (sx, sy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (wa, wb, wc) = (edge(b.pos, c.pos, sx, sy) / area, edge(c.pos, a.pos, sx, sy) / area, edge(a.pos, b.pos, sx, sy) / area);
            if wa < 0.0 || wb < 0.0 || wc < 0.0 { continue; }
            let i = (y * w + x) * 4;
            let mut src = [0, 1, 2, 3].map(|k| ca[k] * wa + cb[k] * wb + cc[k] * wc);
            if let Some((tw, th, texels)) = tex {
                let uv = a.uv.to_vec2() * wa + b.uv.to_vec2() * wb + c.uv.to_vec2() * wc;
                let (tx, ty) = (((uv.x * *tw as f32) as usize).min(tw - 1), ((uv.y * *th as f32) as usize).min(th - 1));
                let t = texels[ty * tw + tx].to_array();
                for k in 0..4 { src[k] *= t[k] as f32 / 255.0; }
            }
            for k in 0..4 { px[i + k] = src[k] + px[i + k] * (1.0 - src[3]); }
        }
    }
}

#[cfg(test)]
mod headless_tests {
    use super::*;

    #[test]
    fn a_sphere_renders_without_a_window_or_gpu() {
        let cam = Camera { yaw: 0.0, pitch: 0.2, distance: 6.0, target: Vec3::new(0.0, 1.0, 0.0), fov_y: 50f32.to_radians() };
        let ball = Drawable { shape: Shape::Sphere { radius: 0.8 }, transform: Transform { position: Vec3::new(0.0, 1.0, 0.0), orientation: Quat::IDENTITY }, color: Color32::from_rgb(220, 60, 60), fixed: false, selected: false };
        let bg = Color32::from_rgb(28, 32, 40);
        let img = render_cpu_rgba(&cam, 160, 120, &[ball], bg);
        assert_eq!(img.len(), 160 * 120 * 4);
        let at = |x: usize, y: usize| { let i = (y * 160 + x) * 4; [img[i], img[i + 1], img[i + 2], img[i + 3]] };
        assert_eq!(at(1, 1), [28, 32, 40, 255], "the background fills the corner");
        let c = at(80, 60);
        assert!(c[0] > 100 && c[0] > c[1] * 2, "the ball is red at the centre: {c:?}");
        assert_eq!(render_cpu_rgba(&cam, 160, 120, &[ball], bg), img, "deterministic");
    }
}

#[cfg(test)]
mod cpu_fixed_tests {
    use super::*;
    use lumen_sim::{Quat, Transform};

    /// Headless captures show fixed items (wave strings, plots, pivots) and floor slabs at their real size, as
    /// the GPU does; a floor running under the camera is clipped, not dropped; no floor means no grid.
    #[test]
    fn the_cpu_renderer_draws_fixed_items_and_floors_at_their_size() {
        let cam = Camera { yaw: 0.0, pitch: 0.2, distance: 8.0, target: Vec3::new(0.0, 1.0, 0.0), fov_y: 50f32.to_radians() };
        let bg = Color32::from_rgb(28, 32, 40);
        let red = |fixed, shape, y| Drawable { shape, transform: Transform { position: Vec3::new(0.0, y, 0.0), orientation: Quat::IDENTITY }, color: Color32::from_rgb(230, 30, 30), fixed, selected: false };
        let reds = |items: &[Drawable]| render_cpu_rgba(&cam, 200, 150, items, bg).as_chunks::<4>().0.iter().filter(|p| p[0] > 150 && p[1] < 80).count();
        assert!(reds(&[red(true, Shape::Sphere { radius: 0.5 }, 1.5)]) > 100, "a fixed sphere is drawn");
        let slab = reds(&[red(true, Shape::Cuboid { half_extents: Vec3::new(2.0, 0.05, 2.0) }, -0.05)]);
        let big = reds(&[red(true, Shape::Cuboid { half_extents: Vec3::new(60.0, 0.05, 60.0) }, -0.05)]);
        assert!(slab > 200, "a floor slab is drawn: {slab}");
        assert!(big > 3 * slab && big > 200 * 150 / 4, "a floor reaching past the camera fills the lower view: {big}");
        assert!(render_cpu_rgba(&cam, 200, 150, &[], bg).as_chunks::<4>().0.iter().all(|p| p[..3] == [28, 32, 40]), "no floor, no grid");
        // Text in an overlay is drawn from the font atlas: white glyph pixels appear, and only there.
        let text = render_cpu_rgba_with(&cam, 200, 150, &[], bg, &|p, r| { p.text(r.center(), egui::Align2::CENTER_CENTER, "Step 1", egui::FontId::proportional(24.0), Color32::WHITE); });
        let white = text.as_chunks::<4>().0.iter().filter(|p| p[0] > 200 && p[1] > 200 && p[2] > 200).count();
        assert!((40..3000).contains(&white), "glyphs, not a filled box: {white} white pixels");
    }
}
