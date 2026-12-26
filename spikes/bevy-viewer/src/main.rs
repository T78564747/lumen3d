//! M0 spike, option A (PRD §8.2): the same lumen-sim scene as `lumen-app`, rendered by Bevy 0.20 with
//! trimmed features and a bevy_egui settings panel. Same measurement modes as lumen-app:
//! `LUMEN_BENCH=N` (N extra objects, no vsync, print frame times, quit) and `LUMEN_PAUSED=1`.
//! Spike scope: orbit camera and world switches only (no picking or drag-to-throw).

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};
use bevy::winit::WinitSettings;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use lumen_sim as sim;
use std::time::Instant;

#[derive(Resource)]
struct Physics { world: sim::World, paused: bool, alpha: f64, last_physics: f64 }

#[derive(Component)]
struct Body(sim::BodyHandle);

#[derive(Resource)]
struct Orbit { yaw: f32, pitch: f32, distance: f32 }

#[derive(Resource)]
struct Bench { objects: usize, last: Option<Instant>, frames: Vec<f64>, physics: Vec<f64> }
const WARMUP: usize = 120;
const FRAMES: usize = 600;

fn main() {
    let bench: Option<usize> = std::env::var("LUMEN_BENCH").ok().and_then(|v| v.parse().ok());
    let paused = std::env::var("LUMEN_PAUSED").is_ok_and(|v| v == "1");
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Lumen3D — Bevy spike (M0)".into(),
            resolution: WindowResolution::new(1200, 760),
            present_mode: if bench.is_some() { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync },
            ..default()
        }),
        ..default()
    }))
    .add_plugins(EguiPlugin::default())
    .insert_resource(WinitSettings::desktop_app())
    .insert_resource(Physics { world: sim::World::new(sim::Solver::Rapier), paused, alpha: 0.0, last_physics: 0.0 })
    .insert_resource(Orbit { yaw: 0.6, pitch: 0.45, distance: if bench.is_some() { 30.0 } else { 14.0 } })
    .insert_resource(GlobalAmbientLight { color: Color::WHITE, brightness: 300.0, ..default() })
    .add_systems(Startup, move |c: Commands, m: ResMut<Assets<Mesh>>, mat: ResMut<Assets<StandardMaterial>>, p: ResMut<Physics>| setup(c, m, mat, p, bench.unwrap_or(0)))
    .add_systems(Update, (power_mode, step_physics, sync_transforms, orbit_camera).chain())
    .add_systems(EguiPrimaryContextPass, panel);
    if let Some(n) = bench {
        app.insert_resource(Bench { objects: n, last: None, frames: Vec::new(), physics: Vec::new() }).add_systems(Last, bench_timing);
    }
    app.run();
}

fn at(x: f64, y: f64, z: f64) -> sim::Transform { sim::Transform { position: sim::Vec3::new(x, y, z), orientation: sim::Quat::IDENTITY } }

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut physics: ResMut<Physics>, bench: usize) {
    let w = &mut physics.world;
    let mut spawn = |commands: &mut Commands, body: sim::RigidBody, mesh: Handle<Mesh>, material: Handle<StandardMaterial>| {
        let h = w.add_body(body);
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::default(), Body(h)));
    };
    let mat = |materials: &mut Assets<StandardMaterial>, r: u8, g: u8, b: u8| materials.add(StandardMaterial { base_color: Color::srgb_u8(r, g, b), perceptual_roughness: 0.6, ..default() });

    let mut ground = sim::RigidBody::fixed(at(0.0, -0.5, 0.0));
    ground.shape = Some(sim::Shape::Cuboid { half_extents: sim::Vec3::new(8.0, 0.5, 8.0) });
    ground.friction = 0.8;
    let (gm, gmat) = (meshes.add(Cuboid::new(16.0, 1.0, 16.0)), mat(&mut materials, 70, 78, 88));
    spawn(&mut commands, ground, gm, gmat);

    let crate_mesh = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let crate_mat = mat(&mut materials, 196, 140, 80);
    for i in 0..3 {
        spawn(&mut commands, sim::RigidBody::with_shape(at(-1.5, 0.5 + i as f64, 0.0), 1.0, sim::Shape::Cuboid { half_extents: sim::Vec3::new(0.5, 0.5, 0.5) }), crate_mesh.clone(), crate_mat.clone());
    }
    let mut ball = sim::RigidBody::with_shape(at(1.5, 4.0, 0.5), 0.5, sim::Shape::Sphere { radius: 0.4 });
    ball.restitution = 0.7;
    let (bm, bmat) = (meshes.add(Sphere::new(0.4)), mat(&mut materials, 220, 70, 70));
    spawn(&mut commands, ball, bm, bmat);
    let mut heavy = sim::RigidBody::with_shape(at(3.0, 2.0, -1.5), 4.0, sim::Shape::Sphere { radius: 0.6 });
    heavy.restitution = 0.1;
    let (hm, hmat) = (meshes.add(Sphere::new(0.6)), mat(&mut materials, 70, 110, 200));
    spawn(&mut commands, heavy, hm, hmat);
    let mut charged = sim::RigidBody::with_shape(at(-3.0, 3.0, 2.0), 1.0, sim::Shape::Sphere { radius: 0.3 });
    charged.charge = 2.0;
    let (cm, cmat) = (meshes.add(Sphere::new(0.3)), mat(&mut materials, 240, 200, 60));
    spawn(&mut commands, charged, cm, cmat);
    let mut capsule = sim::RigidBody::with_shape(at(0.5, 3.0, -2.5), 1.5, sim::Shape::Capsule { half_height: 0.5, radius: 0.3 });
    capsule.transform.orientation = sim::Quat::from_axis_angle(sim::Vec3::new(0.0, 0.0, 1.0), 1.2);
    let (pm, pmat) = (meshes.add(Capsule3d::new(0.3, 1.0)), mat(&mut materials, 90, 180, 120));
    spawn(&mut commands, capsule, pm, pmat);

    // Bench objects: same grid as lumen-app, sharing meshes and 8 materials so Bevy can batch them.
    let (bsphere, bcube) = (meshes.add(Sphere::new(0.3)), meshes.add(Cuboid::new(0.6, 0.6, 0.6)));
    let palette: Vec<_> = (0..8).map(|k| mat(&mut materials, 120 + (k * 37 % 120) as u8, 140, 200 - (k * 53 % 120) as u8)).collect();
    let side = (bench as f64).cbrt().ceil() as usize;
    for k in 0..bench {
        let (x, y, z) = (k % side, k / (side * side), (k / side) % side);
        let p = at(-0.4 * side as f64 + 0.8 * x as f64, 6.0 + 0.8 * y as f64, -0.4 * side as f64 + 0.8 * z as f64);
        if k % 2 == 0 {
            spawn(&mut commands, sim::RigidBody::with_shape(p, 1.0, sim::Shape::Sphere { radius: 0.3 }), bsphere.clone(), palette[k % 8].clone());
        } else {
            spawn(&mut commands, sim::RigidBody::with_shape(p, 1.0, sim::Shape::Cuboid { half_extents: sim::Vec3::new(0.3, 0.3, 0.3) }), bcube.clone(), palette[k % 8].clone());
        }
    }

    commands.spawn((DirectionalLight { shadow_maps_enabled: true, illuminance: 8000.0, ..default() }, Transform::from_xyz(4.0, 10.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y)));
    commands.spawn((Camera3d::default(), Transform::default()));
}

/// Reactive (low-power) updates while paused, continuous while simulating.
fn power_mode(physics: Res<Physics>, mut winit: ResMut<WinitSettings>, bench: Option<Res<Bench>>) {
    let want = if physics.paused && bench.is_none() { WinitSettings::desktop_app() } else { WinitSettings::game() };
    if winit.focused_mode != want.focused_mode { *winit = want; }
}

fn step_physics(time: Res<Time>, mut physics: ResMut<Physics>) {
    if physics.paused { return; }
    let dt = time.delta_secs_f64().min(0.1);
    let started = Instant::now();
    physics.alpha = physics.world.advance(dt, |_| {});
    physics.last_physics = started.elapsed().as_secs_f64();
}

fn sync_transforms(physics: Res<Physics>, mut q: Query<(&Body, &mut Transform)>) {
    for (b, mut t) in &mut q {
        let s = physics.world.interpolated_transform(b.0, physics.alpha);
        t.translation = Vec3::new(s.position.x as f32, s.position.y as f32, s.position.z as f32);
        let o = s.orientation;
        t.rotation = Quat::from_xyzw(o.x as f32, o.y as f32, o.z as f32, o.w as f32);
    }
}

fn orbit_camera(mut orbit: ResMut<Orbit>, buttons: Res<ButtonInput<MouseButton>>, motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    scroll: Res<bevy::input::mouse::AccumulatedMouseScroll>, mut contexts: EguiContexts, mut cam: Query<&mut Transform, With<Camera3d>>) {
    let over_ui = contexts.ctx_mut().map(|c| c.egui_wants_pointer_input()).unwrap_or(false);
    if !over_ui {
        if buttons.pressed(MouseButton::Left) {
            orbit.yaw -= motion.delta.x * 0.008;
            orbit.pitch = (orbit.pitch + motion.delta.y * 0.008).clamp(0.05, 1.5);
        }
        orbit.distance = (orbit.distance * (1.0 - scroll.delta.y * 0.05)).clamp(3.0, 60.0);
    }
    let target = Vec3::new(0.0, 1.0, 0.0);
    let eye = target + Vec3::new(orbit.pitch.cos() * orbit.yaw.sin(), orbit.pitch.sin(), orbit.pitch.cos() * orbit.yaw.cos()) * orbit.distance;
    for mut t in &mut cam { *t = Transform::from_translation(eye).looking_at(target, Vec3::Y); }
}

fn panel(mut contexts: EguiContexts, mut physics: ResMut<Physics>) -> Result {
    let ctx = contexts.ctx_mut()?;
    egui::Window::new("Physics settings").anchor(egui::Align2::RIGHT_TOP, [-10.0, 10.0]).default_width(280.0).show(ctx, |ui| {
        ui.heading("Simulation");
        let label = if physics.paused { "▶ Run" } else { "⏸ Pause" };
        if ui.button(label).clicked() { physics.paused = !physics.paused; }
        ui.separator();
        ui.heading("World switches");
        let s = &mut physics.world.settings;
        ui.checkbox(&mut s.gravity, "Gravity");
        ui.checkbox(&mut s.drag, "Air drag");
        ui.checkbox(&mut s.damping, "Damping");
        ui.checkbox(&mut s.collisions, "Collisions");
        ui.checkbox(&mut s.electromagnetism, "Electromagnetism");
        ui.label("Drag: orbit · Scroll: zoom");
    });
    Ok(())
}

fn bench_timing(mut bench: ResMut<Bench>, physics: Res<Physics>, mut exit: MessageWriter<AppExit>) {
    let now = Instant::now();
    if let Some(last) = bench.last { bench.frames.push((now - last).as_secs_f64()); bench.physics.push(physics.last_physics); }
    bench.last = Some(now);
    if bench.frames.len() == WARMUP + FRAMES {
        let stats = |v: &[f64]| { let mut s = v[WARMUP..].to_vec(); s.sort_by(f64::total_cmp); (1e3 * s.iter().sum::<f64>() / s.len() as f64, 1e3 * s[s.len() * 99 / 100]) };
        let ((fm, f99), (pm, p99)) = (stats(&bench.frames), stats(&bench.physics));
        println!("BENCH renderer=bevy objects={} frame_ms_mean={fm:.2} frame_ms_p99={f99:.2} physics_ms_mean={pm:.2} physics_ms_p99={p99:.2}", bench.objects);
        exit.write(AppExit::Success);
    }
}
