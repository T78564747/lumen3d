//! lumen-ingest (PRD §6.1): documents and data in, a provenance-linked Concept Graph out.
//! Markdown, CSV and PDF with a text layer (P0, M1); LaTeX, HTML, JSON, Jupyter, and OCR for scanned PDFs (M3);
//! Word (.docx), PowerPoint (.pptx) and Parquet (M4).

mod convert;
mod csvdoc;
mod markdown;
mod office;
mod pdf;

pub use convert::{html_to_markdown, ingest_html, ingest_json, ingest_jupyter, ingest_latex, ingest_parquet, ingest_scanned_pdf, latex_to_markdown};
pub use csvdoc::ingest_csv;
pub use lumen_core::graph::ConceptGraph;
pub use markdown::ingest_markdown;
pub use office::{ingest_docx, ingest_pptx};
pub use pdf::ingest_pdf;

/// PRD §6.1 default limits.
pub const MAX_DOCUMENT_BYTES: usize = 200 * 1024 * 1024;
pub const MAX_DATASET_ROWS: usize = 1_000_000;

/// A table found in the source, kept whole for data views (the graph keeps only its shape).
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// The Dataset node it belongs to.
    pub node_id: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// 1-based line of the header in the source, so row k sits on line `header_line + k`.
    pub header_line: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ingested {
    pub graph: ConceptGraph,
    pub tables: Vec<Table>,
    /// Partial-extraction notes (PRD §6.1: surfaced, not silently dropped).
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IngestError {
    UnsupportedFormat(String),
    /// A PDF with no extractable text (e.g. scanned); PRD §6.1 wording.
    NoTextLayer(String),
    LimitExceeded(String),
    Unreadable(String),
}

impl std::fmt::Display for IngestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IngestError::UnsupportedFormat(m) => write!(f, "unsupported format: {m}"),
            IngestError::NoTextLayer(m) => write!(f, "{m}"),
            IngestError::LimitExceeded(m) => write!(f, "limit exceeded: {m}"),
            IngestError::Unreadable(m) => write!(f, "unreadable: {m}"),
        }
    }
}

/// Ingest a file, choosing the reader by extension.
pub fn ingest_path(path: &std::path::Path) -> Result<Ingested, IngestError> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let meta = std::fs::metadata(path).map_err(|e| IngestError::Unreadable(format!("{}: {e}", path.display())))?;
    if meta.len() as usize > MAX_DOCUMENT_BYTES { return Err(IngestError::LimitExceeded(format!("{name} is {} bytes (limit {MAX_DOCUMENT_BYTES})", meta.len()))); }
    let text = || std::fs::read_to_string(path).map_err(|e| IngestError::Unreadable(format!("{}: {e}", path.display())));
    let bytes = || std::fs::read(path).map_err(|e| IngestError::Unreadable(format!("{}: {e}", path.display())));
    let mut ingested = match ext.as_str() {
        "md" | "markdown" => ingest_markdown(&name, &text()?),
        "csv" => ingest_csv(&name, &text()?),
        "pdf" => match ingest_pdf(&name, &bytes()?) {
            Err(IngestError::NoTextLayer(_)) => ingest_scanned_pdf(&name, path),
            other => other,
        },
        "tex" | "latex" => ingest_latex(&name, &text()?),
        "html" | "htm" => ingest_html(&name, &text()?),
        "json" => ingest_json(&name, &text()?),
        "ipynb" => ingest_jupyter(&name, &text()?),
        "docx" => ingest_docx(&name, &bytes()?),
        "pptx" => ingest_pptx(&name, &bytes()?),
        "parquet" => ingest_parquet(&name, path),
        other => Err(IngestError::UnsupportedFormat(format!("{name}: .{other} files are not supported yet"))),
    }?;
    // The user's corrections to this document, re-applied on every ingest (PRD-2 §6.1).
    match load_corrections(path) {
        Ok(c) if !c.is_empty() => {
            let notes = lumen_core::correct::apply(&mut ingested.graph, &c);
            ingested.warnings.extend(notes);
        }
        Ok(_) => {}
        Err(e) => ingested.warnings.push(e),
    }
    Ok(ingested)
}

/// Where the corrections to `source` are kept: `notes.md` -> `notes.md.corrections.json`, beside it.
pub fn corrections_path(source: &std::path::Path) -> std::path::PathBuf {
    let mut name = source.file_name().unwrap_or_default().to_os_string();
    name.push(".corrections.json");
    source.with_file_name(name)
}

/// The corrections saved for `source`; none when there is no file. A symlink is ignored, so a link cannot pull
/// in a file from outside the document's folder.
pub fn load_corrections(source: &std::path::Path) -> Result<Vec<lumen_core::correct::Correction>, String> {
    let path = corrections_path(source);
    match std::fs::symlink_metadata(&path) {
        Ok(m) if m.file_type().is_file() => {}
        Ok(_) => return Err(format!("{} is not a regular file; ignored", path.display())),
        Err(_) => return Ok(Vec::new()),
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: not valid corrections ({e}); ignored", path.display()))
}

pub fn save_corrections(source: &std::path::Path, corrections: &[lumen_core::correct::Correction]) -> std::io::Result<()> {
    std::fs::write(corrections_path(source), serde_json::to_string_pretty(corrections).expect("corrections serialise") + "\n")
}

/// "speed (m/s)" or "speed [m/s]" -> ("speed", Some unit) when the unit is known.
pub(crate) fn split_unit(header: &str) -> (String, Option<lumen_core::units::Dimension>) {
    let h = header.trim();
    for (open, close) in [('(', ')'), ('[', ']')] {
        if let (Some(a), true) = (h.rfind(open), h.ends_with(close))
            && let Some((dim, _)) = lumen_core::units::parse(&h[a + 1..h.len() - 1]) {
            return (h[..a].trim().to_string(), Some(dim));
        }
    }
    (h.to_string(), None)
}

#[cfg(test)]
mod correction_tests {
    use super::*;
    use lumen_core::correct::{Correction, Fix};
    use lumen_core::graph::NodeKind;

    fn copy_of_notes(dir: &std::path::Path) -> std::path::PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let p = dir.join("notes.md");
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/pendulum-notes.md"), &p).unwrap();
        p
    }

    /// PRD-2 §6.1: corrections are stored beside the source and re-used on re-ingest.
    #[test]
    fn corrections_are_kept_beside_the_document_and_reapplied() {
        let dir = std::env::temp_dir().join(format!("lumen-corrections-{}", std::process::id()));
        let doc = copy_of_notes(&dir);
        let g = ingest_path(&doc).unwrap().graph;
        let eq = g.nodes.iter().find(|n| n.kind == NodeKind::Equation).expect("an equation").clone();
        let var = g.nodes.iter().find(|n| n.variable.is_some()).expect("a variable").clone();
        let corrections = vec![
            Correction { node: eq.id.clone(), was: eq.label.clone(), fix: Fix::Equation("T = 2\\pi\\sqrt{L/g}".into()) },
            Correction { node: var.id.clone(), was: var.label.clone(), fix: Fix::Variable { symbol: None, unit: Some("cm".into()), value: Some(150.0) } },
            Correction { node: var.id.clone(), was: var.label.clone(), fix: Fix::Source { index: 0, quote: "corrected quote".into(), locator: None } },
        ];
        save_corrections(&doc, &corrections).unwrap();
        assert!(corrections_path(&doc).ends_with("notes.md.corrections.json"));

        let again = ingest_path(&doc).unwrap();
        assert!(again.warnings.is_empty(), "{:?}", again.warnings);
        let n = |id: &str| again.graph.nodes.iter().find(|n| n.id == id).unwrap().clone();
        let e = n(&eq.id).equation.unwrap();
        assert_eq!(e.latex, "T = 2\\pi\\sqrt{L/g}");
        assert!(e.ast.is_some(), "the corrected LaTeX is parsed");
        let v = n(&var.id);
        assert!((v.variable.as_ref().unwrap().value.unwrap() - 1.5).abs() < 1e-12, "150 cm is 1.5 m in SI");
        assert_eq!(v.provenance[0].quote, "corrected quote");
        assert_eq!(v.confidence, 1.0);
        assert!(again.graph.check().is_empty(), "the corrected graph still checks: {:?}", again.graph.check());

        // A bad unit is reported, not applied.
        save_corrections(&doc, &[Correction { node: var.id.clone(), was: var.label.clone(), fix: Fix::Variable { symbol: None, unit: Some("furlongs".into()), value: None } }]).unwrap();
        assert!(ingest_path(&doc).unwrap().warnings.iter().any(|w| w.contains("unknown unit")));

        // The document changed under a correction: it is skipped with a note, never applied to another node.
        save_corrections(&doc, &[Correction { node: eq.id.clone(), was: "something else".into(), fix: Fix::Remove }]).unwrap();
        let changed = ingest_path(&doc).unwrap();
        assert!(changed.graph.nodes.iter().any(|n| n.id == eq.id), "not removed");
        assert!(changed.warnings.iter().any(|w| w.contains("document changed")));

        // Removing a wrongly extracted node also removes its edges.
        save_corrections(&doc, &[Correction { node: eq.id.clone(), was: eq.label.clone(), fix: Fix::Remove }]).unwrap();
        let removed = ingest_path(&doc).unwrap().graph;
        assert!(!removed.nodes.iter().any(|n| n.id == eq.id) && !removed.edges.iter().any(|e| e.from == eq.id || e.to == eq.id));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_corrections_file_is_ignored() {
        let dir = std::env::temp_dir().join(format!("lumen-corrections-link-{}", std::process::id()));
        let doc = copy_of_notes(&dir);
        let outside = dir.join("elsewhere.json");
        std::fs::write(&outside, "[]").unwrap();
        std::os::unix::fs::symlink(&outside, corrections_path(&doc)).unwrap();
        let i = ingest_path(&doc).unwrap();
        assert!(i.warnings.iter().any(|w| w.contains("not a regular file")), "{:?}", i.warnings);
        std::fs::remove_dir_all(&dir).ok();
    }
}
