//! Lumen3D desktop app. `lumen-app [file]` opens:
//! - a Session Spec (`.ron`, `.json`), or a `.lumen` bundle (a session and its data, signed by its author;
//!   restricted unless the author is trusted), or
//! - a document or dataset (`.md`, `.markdown`, `.csv`, `.pdf`): ingested into a Concept Graph, an archetype is
//!   selected and a Spec generated (PRD §6.1-§6.2), with no LLM;
//!
//! in the lumen-ui viewer, drawn by lumen-render's wgpu renderer. With no file: the built-in sandbox. Inside the app,
//! Open… (Cmd+O) or dropping a file on the window opens another document.
//!
//! `lumen-app [file] --serve-http PORT [--token-file F] [GRANTS]` also runs the MCP server inside the app, so an
//! agent's sessions can be shown in the window (`show_session`) and the user's changes reach the agent as
//! notifications. GRANTS are the `lumen` CLI's: --allow-read DIR, --allow-write DIR, --tools a,b,c.
//!
//! `lumen-app [file] --export-video OUT.mp4` writes the guided lesson as a narrated, captioned MP4 (with ffmpeg)
//! and exits.
//!
//! The interface is in English or Spanish: `LUMEN_LANG=es` (or the system language) chooses; Display switches it.
//!
//! Measurement modes for the M0 comparison (PRD §8.2):
//! - `LUMEN_BENCH=N`: add N objects, run without vsync, print frame and physics times, then quit.
//! - `LUMEN_PAUSED=1`: start paused (for idle CPU / RAM measurement).
//! - `LUMEN_STARTUP_TIME=1`: print the time from launch (including loading the file) to the first drawn frame, then
//!   quit (cold start). `bench/run.sh` runs all of them.

// A Windows release build is a window app: no console opens next to it (messages from --export-video and the
// agent server are then not shown; run a debug build from a terminal to see them).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui;
use lumen_core::build::{build, defaults};
use lumen_core::spec::{Entity, SurfaceSource};
use lumen_ui::{load_spec, Loaded, LoadedTable, Viewer};
use std::path::Path;

mod hosted;

/// `~/.lumen`: the library, author key, trusted authors and agent token. HOME on macOS and Linux, USERPROFILE on
/// Windows (where HOME is usually unset).
fn lumen_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).filter(|h| !h.is_empty()).map(|h| std::path::PathBuf::from(h).join(".lumen"))
}

/// The user's author key and trusted authors, beside the library in their home folder.
fn bundle_keys() -> Option<lumen_ui::bundles::BundleKeys> {
    let dir = lumen_dir()?;
    Some(lumen_ui::bundles::BundleKeys { author_file: dir.join("author.json"), trusted_file: dir.join("trusted.json") })
}

/// Load a file for the viewer. Spec files load directly; documents go through ingest and generation
/// (as `archetype` when given, else the selector's choice), reporting what was chosen and why. When the
/// selector is unsure, its top archetypes come back as an offer. A `Surface(source: Dataset(..))` gets its
/// table: from the ingested file, or for a Spec file, from the dataset path next to the Spec.
fn load(path: Option<&Path>, archetype: Option<&str>) -> Result<Loaded, String> {
    let ext = path.and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // A .json file may be a Spec (tried first) or a document.
    let json_spec = ext == "json" && path.and_then(|p| std::fs::read_to_string(p).ok()).is_some_and(|t| lumen_core::spec::Session::from_json(&t).is_ok());
    let is_document = !json_spec && ["md", "markdown", "csv", "pdf", "tex", "latex", "html", "htm", "json", "ipynb", "docx", "pptx", "parquet"].contains(&ext.as_str());
    let wants_table = |spec: &lumen_core::spec::Session| spec.entities.iter().find_map(|e| match e {
        Entity::Surface { source: SurfaceSource::Dataset(d), .. } => Some(d.clone()),
        _ => None,
    });
    let to_table = |t: lumen_ingest::Table, source: String| LoadedTable { source, columns: t.columns, rows: t.rows, header_line: t.header_line };
    if ext == "lumen" {
        // A bundle's data comes only from inside it, never from beside it on disk.
        let path = path.expect("an extension implies a path");
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let b = lumen_core::bundle::read(&bytes, &bundle_keys().map(|k| k.trusted()).unwrap_or_default()).map_err(|e| e.to_string())?;
        let table = match wants_table(&b.session) {
            Some(d) => {
                let csv = b.files.get(&d).ok_or_else(|| format!("dataset {d:?} is not in the bundle"))?;
                let text = std::str::from_utf8(csv).map_err(|_| format!("dataset {d:?} is not UTF-8 text"))?;
                lumen_ingest::ingest_csv(&d, text).map_err(|e| format!("dataset {d:?}: {e}"))?.tables.into_iter().next().map(|t| to_table(t, d))
            }
            None => None,
        };
        return Ok(Loaded { spec: b.session, table, offer: Vec::new(), archetype: String::new(), graph: None, bundle: Some(b.trust) });
    }
    if !is_document {
        let spec = load_spec(path.map(|p| p.to_string_lossy()).as_deref())?;
        let table = match wants_table(&spec) {
            Some(d) => {
                let file = path.and_then(Path::parent).unwrap_or(Path::new(".")).join(&d);
                lumen_ingest::ingest_path(&file).map_err(|e| format!("dataset {d:?}: {e}"))?.tables.into_iter().next().map(|t| to_table(t, d))
            }
            None => None,
        };
        return Ok(Loaded { spec, table, offer: Vec::new(), archetype: String::new(), graph: None, bundle: None });
    }
    let path = path.expect("checked");
    let ingested = lumen_ingest::ingest_path(path).map_err(|e| e.to_string())?;
    for w in &ingested.warnings { eprintln!("lumen-app: warning: {w}"); }
    eprintln!("lumen-app: {} nodes, {} edges extracted from {}", ingested.graph.nodes.len(), ingested.graph.edges.len(), path.display());
    let suggestions = lumen_gen::suggest(&ingested.graph);
    for s in &suggestions { eprintln!("lumen-app:   {:<15} score {:.2}  {}", s.archetype, s.score, s.reasons.join("; ")); }
    let choice = lumen_gen::select(&ingested.graph);
    let offer = match &choice {
        lumen_gen::Choice::Offer(list) => list.iter().map(|s| (s.archetype.clone(), s.score)).collect(),
        _ => Vec::new(),
    };
    let (spec, archetype) = match archetype {
        Some(a) => (lumen_gen::generate(&ingested.graph, a).map_err(|e| e.to_string())?, a.to_string()),
        None => {
            let (spec, used) = lumen_gen::generate_auto(&ingested.graph).map_err(|e| e.to_string())?;
            if let lumen_gen::Choice::Offer(_) = choice { eprintln!("lumen-app: no archetype scored {:.2}; offering the top matches", lumen_gen::CHOOSE_AT); }
            let a = match used { lumen_gen::Choice::Chosen(s) => s.archetype, lumen_gen::Choice::Offer(l) => l[0].archetype.clone(), lumen_gen::Choice::ConceptMap => "concept_map".into() };
            (spec, a)
        }
    };
    let source = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let table = wants_table(&spec).and(ingested.tables.into_iter().next()).map(|t| to_table(t, source));
    Ok(Loaded { spec, table, offer, archetype, graph: Some(ingested.graph), bundle: None })
}

const DEPTH_BITS: u8 = 32;

fn main() -> eframe::Result {
    let started = std::time::Instant::now();
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let (grants, mut rest) = lumen_agent::cli::parse_grants(&raw).unwrap_or_else(|e| { eprintln!("lumen-app: {e}"); std::process::exit(2) });
    let flag_value = |rest: &mut Vec<String>, flag: &str| -> Option<String> {
        let i = rest.iter().position(|a| a == flag)?;
        rest.remove(i);
        (i < rest.len()).then(|| rest.remove(i))
    };
    let serve_port: Option<u16> = flag_value(&mut rest, "--serve-http").map(|p| p.parse().unwrap_or_else(|_| { eprintln!("lumen-app: --serve-http needs a port"); std::process::exit(2) }));
    let token_file = flag_value(&mut rest, "--token-file").map(std::path::PathBuf::from)
        .unwrap_or_else(|| lumen_dir().unwrap_or_else(|| ".lumen".into()).join("agent-token"));
    let export_video = flag_value(&mut rest, "--export-video").map(std::path::PathBuf::from);
    let arg = rest.first().map(std::path::PathBuf::from);
    let loaded = match load(arg.as_deref(), None) {
        Ok(l) => l,
        Err(e) => { eprintln!("lumen-app: {e}"); std::process::exit(2) }
    };
    if let Err(e) = build(&loaded.spec, &defaults(&loaded.spec)) { eprintln!("lumen-app: cannot build the Spec:\n{e}"); std::process::exit(2) }
    // `--export-video OUT.mp4`: the narrated walkthrough, with no window, then exit.
    if let Some(out) = export_video {
        lumen_ui::set_language(&std::env::var("LUMEN_LANG").ok().or_else(sys_locale::get_locale).unwrap_or_default());
        match lumen_ui::video::export(loaded.spec, loaded.table, &out, &lumen_ui::video::VideoOptions::default(), &|i, n| if i % 30 == 0 || i == n { eprintln!("lumen-app: frame {i} of {n}"); }) {
            Ok(r) => { println!("{} ({:.1} s, {} steps{}); captions: {}", r.video.display(), r.seconds, r.steps, if r.narrated { ", narrated" } else { ", silent: no system voice" }, r.captions.display()); std::process::exit(0) }
            Err(e) => { eprintln!("lumen-app: {e}"); std::process::exit(1) }
        }
    }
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
        // Interface language: LUMEN_LANG (e.g. es, en), else the system's; English when neither is offered.
        lumen_ui::set_language(&std::env::var("LUMEN_LANG").ok().or_else(sys_locale::get_locale).unwrap_or_default());
        let mut v = Viewer::new(lumen_core::spec::Session::from_ron(lumen_ui::DEFAULT_SPEC).expect("built-in sandbox"), gpu);
        v.loader = Some(Box::new(|p, a| load(Some(p), a)));
        // The library lives in the user's home folder; nothing in it leaves the machine.
        if let Some(dir) = lumen_dir() { v.library = Some(lumen_ui::library::Library::load(&dir.join("library.json"))); }
        v.bundle_keys = bundle_keys();
        v.battery = lumen_ui::library::on_battery();
        v.picker = Some(Box::new(|| rfd::FileDialog::new().add_filter("Documents and Specs", &["lumen", "pdf", "docx", "pptx", "md", "markdown", "csv", "parquet", "tex", "html", "htm", "ipynb", "json", "ron"]).pick_file()));
        match arg.as_deref() {
            Some(path) => v.show(path, loaded),
            None => v.save_path = "lumen-session.ron".into(), // the sandbox, already shown
        }
        v.paused = std::env::var("LUMEN_PAUSED").is_ok_and(|x| x == "1");
        if let Some(n) = bench { v.start_bench(n); }
        if std::env::var("LUMEN_STARTUP_TIME").is_ok_and(|x| x == "1") { v.startup_from = Some(started); }
        match serve_port {
            Some(port) => Ok(Box::new(hosted::Hosted::start(v, grants, port, &token_file, cc.egui_ctx.clone(), gpu).unwrap_or_else(|e| { eprintln!("lumen-app: {e}"); std::process::exit(1) }))),
            None => Ok(Box::new(v)),
        }
    }))
}
