//! lumen-ingest (PRD §6.1): documents and data in, a provenance-linked Concept Graph out.
//! Markdown, CSV and PDF with a text layer (P0, M1).

mod csvdoc;
mod markdown;
mod pdf;

pub use csvdoc::ingest_csv;
pub use lumen_core::graph::ConceptGraph;
pub use markdown::ingest_markdown;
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
    match ext.as_str() {
        "md" | "markdown" => ingest_markdown(&name, &text()?),
        "csv" => ingest_csv(&name, &text()?),
        "pdf" => ingest_pdf(&name, &std::fs::read(path).map_err(|e| IngestError::Unreadable(format!("{}: {e}", path.display())))?),
        other => Err(IngestError::UnsupportedFormat(format!("{name}: .{other} files are not supported yet"))),
    }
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
