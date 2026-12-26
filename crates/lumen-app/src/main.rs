//! Lumen3D desktop app. `lumen-app [file]` opens:
//! - a Session Spec (`.ron`, `.json`), or
//! - a document or dataset (`.md`, `.markdown`, `.csv`, `.pdf`): ingested into a Concept Graph, an archetype is
//!   selected and a Spec generated (PRD §6.1-§6.2), with no LLM;
//!
//! in the lumen-ui viewer, drawn by lumen-render's wgpu renderer. With no file: the built-in sandbox.
//!
//! Measurement modes for the M0 comparison (PRD §8.2):
//! - `LUMEN_BENCH=N`: add N objects, run without vsync, print frame and physics times, then quit.
//! - `LUMEN_PAUSED=1`: start paused (for idle CPU / RAM measurement).

use eframe::egui;
use lumen_core::build::{build, defaults};
use lumen_core::spec::Session;
use lumen_ui::{load_spec, Viewer};

/// Spec files load directly; documents go through ingest and generation, reporting what was chosen and why.
fn open(path: Option<&str>) -> Result<Session, String> {
    let is_document = path.is_some_and(|p| [".md", ".markdown", ".csv", ".pdf"].iter().any(|e| p.to_lowercase().ends_with(e)));
    if !is_document { return load_spec(path); }
    let path = path.expect("checked");
    let ingested = lumen_ingest::ingest_path(std::path::Path::new(path)).map_err(|e| e.to_string())?;
    for w in &ingested.warnings { eprintln!("lumen-app: warning: {w}"); }
    eprintln!("lumen-app: {} nodes, {} edges extracted from {path}", ingested.graph.nodes.len(), ingested.graph.edges.len());
    for s in lumen_gen::suggest(&ingested.graph) {
        eprintln!("lumen-app:   {:<15} score {:.2}  {}", s.archetype, s.score, s.reasons.join("; "));
    }
    let (spec, choice) = lumen_gen::generate_auto(&ingested.graph).map_err(|e| e.to_string())?;
    if let lumen_gen::Choice::Offer(_) = choice { eprintln!("lumen-app: no archetype scored {:.2}; using the best match", lumen_gen::CHOOSE_AT); }
    Ok(spec)
}

const DEPTH_BITS: u8 = 32;

fn main() -> eframe::Result {
    let spec = match open(std::env::args().nth(1).as_deref()) {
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
