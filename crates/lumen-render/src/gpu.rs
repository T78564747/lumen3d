//! GPU renderer (M0 option B: custom wgpu inside eframe). Instanced cube, sphere and cylinder meshes are
//! drawn with depth testing into egui's own render pass through an egui-wgpu paint callback.

use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu::{self, wgpu, wgpu::util::DeviceExt};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex { position: [f32; 3], normal: [f32; 3] }

/// One drawn object. `scale_mode[3]`: 0 lit, 1 checkerboard floor, 2 unlit (shadows).
/// `color` is linear RGB with premultiplied alpha.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Instance { pub translation: [f32; 4], pub rotation: [f32; 4], pub scale_mode: [f32; 4], pub color: [f32; 4] }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Uniforms { pub view_proj: [[f32; 4]; 4], pub eye: [f32; 4], pub light: [f32; 4] }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mesh { Cube = 0, Sphere = 1, Cylinder = 2 }

struct GpuMesh { vertices: wgpu::Buffer, indices: wgpu::Buffer, count: u32 }

/// Long-lived GPU objects, stored in egui-wgpu's callback resources.
pub struct Resources {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    meshes: [GpuMesh; 3],
    instances: wgpu::Buffer,
    capacity: usize,
    /// (mesh, first instance, count) per draw, filled in `prepare`.
    draws: Vec<(usize, u32, u32)>,
}

/// Register the renderer with eframe's wgpu state. Needs a depth buffer of `depth_bits` (24 or 32).
pub fn init(rs: &egui_wgpu::RenderState, depth_bits: u8) {
    let device = &rs.device;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("lumen_scene"),
        source: wgpu::ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
    });
    let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("lumen_uniforms"), size: std::mem::size_of::<Uniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("lumen_bind_layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0, visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        }],
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("lumen_bind_group"), layout: &layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("lumen_pipeline_layout"), bind_group_layouts: &[Some(&layout)], immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("lumen_pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module, entry_point: Some("vs_main"),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64, step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4],
                }),
            ],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: egui_wgpu::depth_format_from_bits(depth_bits, 0).expect("supported depth size"),
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module, entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: rs.target_format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        multiview_mask: None,
        cache: None,
    });
    let upload = |(v, i): (Vec<Vertex>, Vec<u32>)| GpuMesh {
        vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("lumen_vertices"), contents: bytemuck::cast_slice(&v), usage: wgpu::BufferUsages::VERTEX }),
        indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("lumen_indices"), contents: bytemuck::cast_slice(&i), usage: wgpu::BufferUsages::INDEX }),
        count: i.len() as u32,
    };
    let capacity = 1024;
    let resources = Resources {
        pipeline, uniforms, bind_group,
        meshes: [upload(cube()), upload(sphere(24, 16)), upload(cylinder(24))],
        instances: instance_buffer(device, capacity), capacity, draws: Vec::new(),
    };
    rs.renderer.write().callback_resources.insert(resources);
}

fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("lumen_instances"), size: (capacity * std::mem::size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
    })
}

/// One frame's scene: instances grouped by mesh, opaque groups first, then translucent shadows.
pub struct Frame { pub uniforms: Uniforms, pub groups: Vec<(Mesh, Vec<Instance>)> }

impl egui_wgpu::CallbackTrait for Frame {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, _screen: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder, resources: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        let r: &mut Resources = resources.get_mut().expect("gpu::init was called");
        queue.write_buffer(&r.uniforms, 0, bytemuck::bytes_of(&self.uniforms));
        let all: Vec<Instance> = self.groups.iter().flat_map(|(_, v)| v.iter().copied()).collect();
        if all.len() > r.capacity {
            r.capacity = all.len().next_power_of_two();
            r.instances = instance_buffer(device, r.capacity);
        }
        queue.write_buffer(&r.instances, 0, bytemuck::cast_slice(&all));
        r.draws.clear();
        let mut first = 0u32;
        for (mesh, v) in &self.groups {
            r.draws.push((*mesh as usize, first, v.len() as u32));
            first += v.len() as u32;
        }
        Vec::new()
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, resources: &egui_wgpu::CallbackResources) {
        let r: &Resources = resources.get().expect("gpu::init was called");
        pass.set_pipeline(&r.pipeline);
        pass.set_bind_group(0, &r.bind_group, &[]);
        pass.set_vertex_buffer(1, r.instances.slice(..));
        for &(mesh, first, count) in &r.draws {
            if count == 0 { continue; }
            let m = &r.meshes[mesh];
            pass.set_vertex_buffer(0, m.vertices.slice(..));
            pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..m.count, 0, first..first + count);
        }
    }
}

use eframe::egui;

// ---- Meshes (unit size, counter-clockwise front faces) ----

fn cube() -> (Vec<Vertex>, Vec<u32>) {
    let mut v = Vec::new();
    let mut i = Vec::new();
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([1., 0., 0.], [0., 1., 0.], [0., 0., 1.]), ([-1., 0., 0.], [0., 0., 1.], [0., 1., 0.]),
        ([0., 1., 0.], [0., 0., 1.], [1., 0., 0.]), ([0., -1., 0.], [1., 0., 0.], [0., 0., 1.]),
        ([0., 0., 1.], [1., 0., 0.], [0., 1., 0.]), ([0., 0., -1.], [0., 1., 0.], [1., 0., 0.]),
    ];
    for (n, a, b) in faces {
        let base = v.len() as u32;
        for (sa, sb) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            let p = [n[0] + a[0] * sa + b[0] * sb, n[1] + a[1] * sa + b[1] * sb, n[2] + a[2] * sa + b[2] * sb];
            v.push(Vertex { position: p, normal: n });
        }
        i.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (v, i)
}

fn sphere(slices: u32, stacks: u32) -> (Vec<Vertex>, Vec<u32>) {
    let mut v = Vec::new();
    for s in 0..=stacks {
        let phi = std::f32::consts::PI * s as f32 / stacks as f32;
        for k in 0..=slices {
            let th = std::f32::consts::TAU * k as f32 / slices as f32;
            let p = [phi.sin() * th.cos(), phi.cos(), phi.sin() * th.sin()];
            v.push(Vertex { position: p, normal: p });
        }
    }
    let mut i = Vec::new();
    let row = slices + 1;
    for s in 0..stacks {
        for k in 0..slices {
            let (a, b) = (s * row + k, (s + 1) * row + k);
            i.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    (v, i)
}

/// Unit cylinder along y: radius 1, from y = -1 to 1, with caps.
fn cylinder(slices: u32) -> (Vec<Vertex>, Vec<u32>) {
    let mut v = Vec::new();
    let mut i = Vec::new();
    for k in 0..=slices {
        let th = std::f32::consts::TAU * k as f32 / slices as f32;
        let (x, z) = (th.cos(), th.sin());
        v.push(Vertex { position: [x, -1., z], normal: [x, 0., z] });
        v.push(Vertex { position: [x, 1., z], normal: [x, 0., z] });
    }
    for k in 0..slices {
        let a = 2 * k;
        i.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
    }
    for (y, ny) in [(1.0f32, 1.0f32), (-1.0, -1.0)] {
        let centre = v.len() as u32;
        v.push(Vertex { position: [0., y, 0.], normal: [0., ny, 0.] });
        for k in 0..=slices {
            let th = std::f32::consts::TAU * k as f32 / slices as f32;
            v.push(Vertex { position: [th.cos(), y, th.sin()], normal: [0., ny, 0.] });
        }
        for k in 0..slices {
            let (a, b) = (centre + 1 + k, centre + 2 + k);
            if ny > 0.0 { i.extend([centre, b, a]); } else { i.extend([centre, a, b]); }
        }
    }
    (v, i)
}

// ---- Camera matrices (column-major, wgpu clip depth 0..1, right-handed) ----

pub fn look_at(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> [[f32; 4]; 4] {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let norm = |a: [f32; 3]| { let l = dot(a, a).sqrt(); [a[0] / l, a[1] / l, a[2] / l] };
    let f = norm(sub(target, eye));
    let s = norm(cross(f, up));
    let u = cross(s, f);
    [[s[0], u[0], -f[0], 0.], [s[1], u[1], -f[1], 0.], [s[2], u[2], -f[2], 0.], [-dot(s, eye), -dot(u, eye), dot(f, eye), 1.]]
}

pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> [[f32; 4]; 4] {
    let f = 1.0 / (fov_y / 2.0).tan();
    [[f / aspect, 0., 0., 0.], [0., f, 0., 0.], [0., 0., far / (near - far), -1.], [0., 0., near * far / (near - far), 0.]]
}

pub fn mul(a: [[f32; 4]; 4], b: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut m = [[0.0; 4]; 4];
    for (c, col) in m.iter_mut().enumerate() {
        for (r, v) in col.iter_mut().enumerate() { *v = (0..4).map(|k| a[k][r] * b[c][k]).sum(); }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(m: [[f32; 4]; 4], p: [f32; 3]) -> [f32; 3] {
        let v: Vec<f32> = (0..4).map(|r| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r]).collect();
        [v[0] / v[3], v[1] / v[3], v[2] / v[3]]
    }

    #[test]
    fn camera_matrix_maps_target_to_centre_and_depth_into_0_1() {
        let vp = mul(perspective(0.9, 1.5, 0.1, 100.0), look_at([0., 2., 10.], [0., 0., 0.], [0., 1., 0.]));
        let c = apply(vp, [0., 0., 0.]);
        assert!(c[0].abs() < 1e-5 && c[1].abs() < 1e-5 && c[2] > 0.0 && c[2] < 1.0, "{c:?}");
        let near = apply(vp, [0., 1.8, 9.0]);
        assert!(near[2] < c[2], "closer points get smaller depth");
    }

    #[test]
    fn meshes_have_outward_normals_and_valid_indices() {
        for (v, i) in [cube(), sphere(12, 8), cylinder(12)] {
            assert!(i.iter().all(|&k| (k as usize) < v.len()) && i.len() % 3 == 0);
            for t in i.chunks(3) {
                let [a, b, c] = [v[t[0] as usize].position, v[t[1] as usize].position, v[t[2] as usize].position];
                let (e1, e2) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
                let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
                let centre = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0, (a[2] + b[2] + c[2]) / 3.0];
                let area2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
                if area2 < 1e-10 { continue; } // degenerate sphere-pole triangles
                assert!(n[0] * centre[0] + n[1] * centre[1] + n[2] * centre[2] > 0.0, "triangle faces inward (would be culled)");
            }
        }
    }
}
