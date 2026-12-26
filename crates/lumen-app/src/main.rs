//! Lumen3D desktop app: `lumen-app [file.ron | file.json]` opens a Session Spec (default: the sandbox)
//! in the lumen-ui viewer, drawn by lumen-render's wgpu renderer.
//!
//! Measurement modes for the M0 comparison (PRD §8.2):
//! - `LUMEN_BENCH=N`: add N objects, run without vsync, print frame and physics times, then quit.
//! - `LUMEN_PAUSED=1`: start paused (for idle CPU / RAM measurement).

use eframe::egui;
use lumen_core::build::{build, defaults};
use lumen_ui::{load_spec, Viewer};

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
        let gpu = cc.wgpu_render_state.as_ref().map(|rs| lumen_render::gpu::init(rs, DEPTH_BITS)).is_some();
        let mut v = Viewer::new(spec, gpu);
        v.paused = std::env::var("LUMEN_PAUSED").is_ok_and(|x| x == "1");
        if let Some(n) = bench { v.start_bench(n); }
        Ok(Box::new(v))
    }))
}
