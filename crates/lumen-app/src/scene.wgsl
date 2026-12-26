// Lumen3D viewer: instanced lit meshes drawn inside egui's render pass.

struct Uniforms {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    light: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Instance: translation, rotation quaternion (xyzw), scale + mode, colour (premultiplied alpha).
    @location(2) translation: vec4<f32>,
    @location(3) rotation: vec4<f32>,
    @location(4) scale_mode: vec4<f32>,
    @location(5) color: vec4<f32>,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) mode: f32,
};

fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    let scale = in.scale_mode.xyz;
    let world = in.translation.xyz + rotate(in.rotation, in.position * scale);
    out.clip = u.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = rotate(in.rotation, in.normal / scale); // inverse-transpose for non-uniform scale
    out.color = in.color;
    out.mode = in.scale_mode.w;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // mode 0: lit, 1: lit checkerboard floor, 2: unlit (shadows)
    if (in.mode > 1.5) {
        return in.color;
    }
    var base = in.color.rgb;
    if (in.mode > 0.5) {
        let c = (i32(floor(in.world.x)) + i32(floor(in.world.z))) & 1;
        base = base * select(1.0, 0.82, c == 1);
    }
    let n = normalize(in.normal);
    let l = normalize(u.light.xyz);
    let v = normalize(u.eye.xyz - in.world);
    let diffuse = max(dot(n, l), 0.0);
    let spec = pow(max(dot(n, normalize(l + v)), 0.0), 48.0) * 0.25;
    let linear = base * (0.28 + 0.72 * diffuse) + vec3<f32>(spec);
    // The egui framebuffer is not sRGB, so encode gamma here.
    return vec4<f32>(pow(linear, vec3<f32>(1.0 / 2.2)), in.color.a);
}
