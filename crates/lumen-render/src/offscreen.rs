//! Offscreen GPU rendering with no window (PRD-3 §6): the same wgpu renderer the app uses, drawn into a
//! colour + depth texture and read back. Used to check that headless software captures match GPU renders.

use crate::{gpu, gpu_frame, Camera, Drawable};
use eframe::egui::{self, Color32, Pos2, Rect};
use eframe::egui_wgpu::{self, wgpu, CallbackTrait};

/// Depth buffer bits, as in the app.
const DEPTH_BITS: u8 = 32;

pub struct GpuOffscreen { rs: egui_wgpu::RenderState }

impl GpuOffscreen {
    /// A device on any available adapter (GPU, or a software one such as lavapipe or WARP); an error when
    /// there is none.
    pub fn new() -> Result<Self, String> {
        let config = egui_wgpu::WgpuConfiguration::default();
        let egui_wgpu::WgpuSetup::CreateNew(setup) = &config.wgpu_setup else { return Err("unexpected wgpu setup".into()) };
        let instance = pollster::block_on(egui_wgpu::WgpuSetup::CreateNew(setup.clone()).new_instance());
        let rs = pollster::block_on(egui_wgpu::RenderState::create(&config, &instance, None, egui_wgpu::RendererOptions::default())).map_err(|e| e.to_string())?;
        gpu::init(&rs, DEPTH_BITS);
        Ok(Self { rs })
    }

    pub fn adapter_name(&self) -> String { self.rs.adapter.get_info().name }

    /// Render to RGBA8.
    pub fn render_rgba(&self, cam: &Camera, width: u32, height: u32, items: &[Drawable], background: Color32) -> Vec<u8> {
        let (device, queue) = (&self.rs.device, &self.rs.queue);
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = |label, format, usage| device.create_texture(&wgpu::TextureDescriptor { label: Some(label), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] });
        let color = texture("lumen_offscreen_color", self.rs.target_format, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let depth = texture("lumen_offscreen_depth", egui_wgpu::depth_format_from_bits(DEPTH_BITS, 0).expect("supported depth"), wgpu::TextureUsages::RENDER_ATTACHMENT);
        let (color_view, depth_view) = (color.create_view(&Default::default()), depth.create_view(&Default::default()));
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(width as f32, height as f32));
        let frame = gpu_frame(cam, rect, items);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point: 1.0 };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("lumen_offscreen") });
        let extra = {
            let mut renderer = self.rs.renderer.write();
            frame.prepare(device, queue, &screen, &mut encoder, &mut renderer.callback_resources)
        };
        {
            // The target is not sRGB, so the clear colour is given as stored (gamma-encoded), like egui's.
            let c = |v: u8| v as f64 / 255.0;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lumen_offscreen_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view, resolve_target: None, depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: c(background.r()), g: c(background.g()), b: c(background.b()), a: 1.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None,
                }),
                ..Default::default()
            }).forget_lifetime();
            let info = egui::PaintCallbackInfo { viewport: rect, clip_rect: rect, pixels_per_point: 1.0, screen_size_px: [width, height] };
            let renderer = self.rs.renderer.read();
            frame.paint(info, &mut pass, &renderer.callback_resources);
        }
        // Copy out; rows are padded to 256 bytes.
        let row = (width * 4).div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("lumen_offscreen_read"), size: (row * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &color, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(height) } },
            size,
        );
        queue.submit(extra.into_iter().chain(std::iter::once(encoder.finish())));
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("readback buffer maps"));
        device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes");
        let data = slice.get_mapped_range().expect("the mapped range is readable");
        let bgra = self.rs.target_format == wgpu::TextureFormat::Bgra8Unorm;
        let mut out = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height as usize {
            for px in data[y * row as usize..][..width as usize * 4].as_chunks::<4>().0 {
                out.extend_from_slice(&if bgra { [px[2], px[1], px[0], 255] } else { [px[0], px[1], px[2], 255] });
            }
        }
        out
    }
}

/// Silhouette agreement between two renders of the same scene: for each colour (red, green, blue
/// dominant), the IoU of the pixels of that colour and the distance between their centroids, in pixels.
pub fn silhouette_agreement(a: &[u8], b: &[u8], width: usize) -> Vec<(char, f64, f64)> {
    let class = |p: &[u8]| -> Option<usize> {
        let (r, g, bl) = (p[0] as i32, p[1] as i32, p[2] as i32);
        let m = r.max(g).max(bl);
        let others = [r, g, bl].iter().filter(|&&v| v != m).copied().max().unwrap_or(0);
        (m > 60 && m - others > 25).then(|| [r, g, bl].iter().position(|&v| v == m).expect("max is present"))
    };
    let mut out = Vec::new();
    for (k, name) in ['r', 'g', 'b'].into_iter().enumerate() {
        let (mut inter, mut union, mut ca, mut cb) = (0usize, 0usize, (0f64, 0f64, 0f64), (0f64, 0f64, 0f64));
        for (i, (pa, pb)) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).enumerate() {
            let (x, y) = ((i % width) as f64, (i / width) as f64);
            let (ia, ib) = (class(pa) == Some(k), class(pb) == Some(k));
            if ia { ca = (ca.0 + x, ca.1 + y, ca.2 + 1.0); }
            if ib { cb = (cb.0 + x, cb.1 + y, cb.2 + 1.0); }
            inter += (ia && ib) as usize;
            union += (ia || ib) as usize;
        }
        if union == 0 { continue; }
        let centroid = |c: (f64, f64, f64)| (c.0 / c.2.max(1.0), c.1 / c.2.max(1.0));
        let ((xa, ya), (xb, yb)) = (centroid(ca), centroid(cb));
        out.push((name, inter as f64 / union as f64, ((xa - xb).powi(2) + (ya - yb).powi(2)).sqrt()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_cpu_rgba;
    use lumen_sim::{Quat, Shape, Transform, Vec3};

    /// PRD-3 §6 [Proposed]: headless captures match the GPU render of a reference scene within tolerance.
    /// The two renderers shade differently by design, so the tolerance is on silhouettes: each object's
    /// pixel area overlaps by IoU >= 0.9 and its centre is within 1.5 px (measured on an Apple M4 Pro: IoU
    /// 0.97 to 0.98, centres within 0.5 px). Skipped where no adapter exists.
    #[test]
    fn headless_software_render_matches_the_gpu_render() {
        let Ok(gpu) = GpuOffscreen::new() else { eprintln!("no wgpu adapter: GPU comparison skipped"); return };
        let at = |x: f64, y: f64, z: f64| Transform { position: Vec3::new(x, y, z), orientation: Quat::IDENTITY };
        let d = |shape, t, c: Color32| Drawable { shape, transform: t, color: c, fixed: false, selected: false };
        let items = [
            d(Shape::Sphere { radius: 0.7 }, at(-1.6, 1.0, 0.0), Color32::from_rgb(220, 50, 40)),
            d(Shape::Cuboid { half_extents: Vec3::new(0.6, 0.6, 0.6) }, at(0.2, 0.9, -0.4), Color32::from_rgb(40, 90, 230)),
            d(Shape::Capsule { half_height: 0.5, radius: 0.3 }, at(1.8, 1.0, 0.3), Color32::from_rgb(40, 200, 70)),
        ];
        let cam = Camera { yaw: 0.3, pitch: 0.35, distance: 8.0, target: Vec3::new(0.0, 0.8, 0.0), fov_y: 50f32.to_radians() };
        let bg = Color32::from_rgb(28, 32, 40);
        let (w, h) = (480u32, 320u32);
        let a = render_cpu_rgba(&cam, w, h, &items, bg);
        let b = gpu.render_rgba(&cam, w, h, &items, bg);
        let agreement = silhouette_agreement(&a, &b, w as usize);
        eprintln!("adapter {}: {agreement:?}", gpu.adapter_name());
        assert_eq!(agreement.len(), 3, "all three objects are found in both renders");
        for (c, iou, dist) in agreement {
            assert!(iou >= 0.9 && dist <= 1.5, "{c}: IoU {iou:.3}, centroid distance {dist:.2} px");
        }
    }
}
