//! PDF (text layer) -> Concept Graph. Provenance unit: page + bounding box in PDF points (PRD §6.1).
//!
//! Text is collected per character with its position (pdf-extract), grouped into lines with bounding boxes,
//! and turned into Markdown by layout: lines in noticeably larger type become headings (level by size),
//! short lines with `=` become equations (plain notation normalised: `v0` -> `v_0`, `theta` -> `\theta`,
//! `²` -> `^2`), `Figure N:` lines become figures, and lines under a References heading become citations.
//! The Markdown extractor then builds the graph, and every provenance is mapped back to its page and box.
//!
//! Limits: no OCR (scanned pages fail with NoTextLayer), no table detection, no MathML; multi-column
//! layouts are read in drawing order; equations survive only when written in plain linear notation.

use crate::{ingest_markdown, IngestError, Ingested};
use lumen_core::spec::Locator;
use pdf_extract::{Document, MediaBox, OutputDev, OutputError, Transform};

/// PRD §6.1 default limit.
pub const MAX_PAGES: usize = 500;

#[derive(Clone, Debug, PartialEq)]
struct Line { page: u32, text: String, bbox: [f64; 4], size: f64 }

#[derive(Default)]
struct Collector { page: u32, lines: Vec<Line>, current: Option<Line>, last_end: f64 }

impl Collector {
    fn flush(&mut self) {
        if let Some(l) = self.current.take() && !l.text.trim().is_empty() {
            self.lines.push(Line { text: l.text.trim().to_string(), ..l });
        }
    }
}

impl OutputDev for Collector {
    fn begin_page(&mut self, page_num: u32, _media: &MediaBox, _art: Option<(f64, f64, f64, f64)>) -> Result<(), OutputError> {
        self.page = page_num;
        Ok(())
    }
    fn end_page(&mut self) -> Result<(), OutputError> { self.flush(); Ok(()) }
    fn output_character(&mut self, trm: &Transform, width: f64, _spacing: f64, font_size: f64, ch: &str) -> Result<(), OutputError> {
        // Scale of the text matrix applied to the font size (as pdf-extract's own text output does).
        let size = ((font_size * (trm.m11 + trm.m21)).abs() * (font_size * (trm.m12 + trm.m22)).abs()).sqrt().max(1e-6);
        let (x, y) = (trm.m31, trm.m32);
        let new_line = match &self.current { Some(l) => (y - l.bbox[1]).abs() > size * 0.5 || x < self.last_end - size * 2.0, None => true };
        if new_line {
            self.flush();
            self.current = Some(Line { page: self.page, text: String::new(), bbox: [x, y, x, y + size], size });
        } else if x > self.last_end + size * 0.15 {
            self.current.as_mut().expect("open").text.push(' ');
        }
        let advance = width * size;
        let l = self.current.as_mut().expect("open");
        l.text.push_str(ch);
        l.bbox = [l.bbox[0].min(x), l.bbox[1].min(y), l.bbox[2].max(x + advance), l.bbox[3].max(y + size)];
        l.size = l.size.max(size);
        self.last_end = x + advance;
        Ok(())
    }
    fn begin_word(&mut self) -> Result<(), OutputError> { Ok(()) }
    fn end_word(&mut self) -> Result<(), OutputError> { Ok(()) }
    fn end_line(&mut self) -> Result<(), OutputError> { Ok(()) }
}

const GREEK: &[&str] = &["alpha", "beta", "gamma", "delta", "epsilon", "theta", "lambda", "mu", "nu", "pi", "rho", "sigma", "tau", "phi", "omega", "Delta", "Omega"];
const FUNCS: &[&str] = &["sin", "cos", "tan", "exp", "ln", "log", "sqrt"];

/// Plain linear notation -> the LaTeX subset `lumen_core::expr` reads.
fn to_latex(s: &str) -> String {
    let mut s = s.to_string();
    // Symbols become plain words; the word pass below adds the backslash to Greek and function names.
    for (from, to) in [("θ", " theta "), ("ω", " omega "), ("λ", " lambda "), ("α", " alpha "), ("π", " pi "), ("Δ", " Delta "),
        ("²", "^2"), ("³", "^3"), ("×", " \\times "), ("·", " \\cdot "), ("−", "-"), ("√", " sqrt ")] { s = s.replace(from, to); }
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if word.is_empty() { return; }
        let w = std::mem::take(word);
        let letters: String = w.chars().take_while(|c| c.is_alphabetic()).collect();
        let digits = &w[letters.len()..];
        if GREEK.contains(&letters.as_str()) || FUNCS.contains(&letters.as_str()) { out.push('\\'); }
        out.push_str(&letters);
        if !digits.is_empty() { out.push('_'); out.push_str(digits); } // v0 -> v_0
    };
    for c in s.chars() {
        if c.is_alphanumeric() && !(word.is_empty() && c.is_ascii_digit()) { word.push(c); }
        else { flush(&mut word, &mut out); out.push(c); }
    }
    flush(&mut word, &mut out);
    out
}

fn looks_like_equation(t: &str) -> bool {
    let long_words = t.split(|c: char| !c.is_alphabetic()).filter(|w| w.len() > 4 && !GREEK.contains(w) && !FUNCS.contains(w)).count();
    t.contains('=') && t.chars().count() <= 60 && long_words == 0
}

fn escape(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for c in t.chars() {
        if "\\*_$`[]<>|#".contains(c) { out.push('\\'); }
        out.push(c);
    }
    // A leading "- ", "+ " or "1. " would start a list.
    if out.starts_with("- ") || out.starts_with("+ ") || out.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) { out.insert(0, '\\'); }
    out
}

pub fn ingest_pdf(doc_name: &str, bytes: &[u8]) -> Result<Ingested, IngestError> {
    let doc = Document::load_mem(bytes).map_err(|e| IngestError::Unreadable(format!("{doc_name}: {e}")))?;
    if doc.is_encrypted() { return Err(IngestError::Unreadable(format!("{doc_name} is encrypted"))); }
    let pages = doc.get_pages().len();
    if pages > MAX_PAGES { return Err(IngestError::LimitExceeded(format!("{doc_name} has {pages} pages (limit {MAX_PAGES})"))); }
    let mut c = Collector::default();
    pdf_extract::output_doc(&doc, &mut c).map_err(|e| IngestError::Unreadable(format!("{doc_name}: {e:?}")))?;
    c.flush();
    let lines = c.lines;
    if lines.iter().map(|l| l.text.chars().filter(|ch| ch.is_alphanumeric()).count()).sum::<usize>() < 20 {
        return Err(IngestError::NoTextLayer("No text layer found — OCR is not yet supported".into()));
    }

    // Body size = the most common line size (by characters); larger sizes become heading levels.
    let mut by_size: Vec<(f64, usize)> = Vec::new();
    for l in &lines {
        let s = (l.size * 2.0).round() / 2.0;
        match by_size.iter_mut().find(|e| e.0 == s) { Some(e) => e.1 += l.text.len(), None => by_size.push((s, l.text.len())) }
    }
    let body = by_size.iter().max_by_key(|e| e.1).map(|e| e.0).unwrap_or(10.0);
    let mut heading_sizes: Vec<f64> = by_size.iter().map(|e| e.0).filter(|s| *s >= body * 1.2).collect();
    heading_sizes.sort_by(|a, b| b.total_cmp(a));

    // Markdown, remembering which source line each Markdown line came from.
    let mut md: Vec<String> = Vec::new();
    let mut origin: Vec<Option<usize>> = Vec::new();
    let mut push = |text: String, src: Option<usize>, md: &mut Vec<String>| { md.push(text); origin.push(src); };
    let mut in_refs = false;
    let mut prev: Option<&Line> = None;
    for (i, l) in lines.iter().enumerate() {
        let level = heading_sizes.iter().position(|s| (l.size * 2.0).round() / 2.0 >= *s - 1e-9).filter(|_| l.text.chars().count() <= 100);
        if let Some(level) = level {
            in_refs = ["references", "bibliography", "sources"].contains(&l.text.trim().to_lowercase().as_str());
            push(String::new(), None, &mut md);
            push(format!("{} {}", "#".repeat((level + 1).min(6)), escape(&l.text)), Some(i), &mut md);
            push(String::new(), None, &mut md);
        } else if let Some(rest) = ["Figure ", "Fig. "].iter().find_map(|p| l.text.strip_prefix(p)) {
            push(String::new(), None, &mut md);
            push(format!("![{}](page-{})", escape(&format!("Figure {rest}")), l.page), Some(i), &mut md);
            push(String::new(), None, &mut md);
        } else if in_refs {
            push(format!("- {}", escape(&l.text)), Some(i), &mut md);
        } else if looks_like_equation(&l.text) {
            push(String::new(), None, &mut md);
            push(format!("$${}$$", to_latex(&l.text)), Some(i), &mut md);
            push(String::new(), None, &mut md);
        } else {
            // A big vertical gap or a page change starts a new paragraph.
            let gap = prev.is_some_and(|p| p.page != l.page || (p.bbox[1] - l.bbox[3]) > body * 1.0);
            if gap { push(String::new(), None, &mut md); }
            push(escape(&l.text), Some(i), &mut md);
        }
        prev = Some(l);
    }
    let mut out = ingest_markdown(doc_name, &md.join("\n"))?;
    // Map Markdown lines back to PDF page + box.
    for n in &mut out.graph.nodes {
        for p in &mut n.provenance {
            if let Locator::Heading { line, .. } = p.locator
                && let Some(Some(src)) = origin.get(line as usize - 1) {
                let l = &lines[*src];
                p.locator = Locator::Page { n: l.page, bbox: Some(l.bbox) };
            }
        }
    }
    out.warnings.push(format!("PDF: {} lines on {pages} page(s); tables are not detected", lines.len()));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::content::{Content, Operation};
    use lopdf::{dictionary, Object, Stream};
    use lumen_core::graph::NodeKind;
    use lumen_core::units::Dimension;

    /// A PDF whose pages hold (font size, x, y, text) lines in Helvetica.
    fn pdf(pages: &[&[(f64, f64, f64, &str)]]) -> Vec<u8> {
        let mut doc = lopdf::Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
        let resources = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font } });
        let kids: Vec<Object> = pages.iter().map(|lines| {
            let mut ops = vec![];
            for &(size, x, y, text) in lines.iter() {
                ops.push(Operation::new("BT", vec![]));
                ops.push(Operation::new("Tf", vec!["F1".into(), size.into()]));
                ops.push(Operation::new("Td", vec![x.into(), y.into()]));
                ops.push(Operation::new("Tj", vec![Object::string_literal(text)]));
                ops.push(Operation::new("ET", vec![]));
            }
            let content = doc.add_object(Stream::new(dictionary! {}, Content { operations: ops }.encode().unwrap()));
            doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages_id, "Contents" => content }).into()
        }).collect();
        let count = kids.len() as i64;
        doc.objects.insert(pages_id, Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => kids, "Count" => count, "Resources" => resources,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        }));
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog);
        let mut buf = Vec::new();
        doc.save_to(&mut buf).unwrap();
        buf
    }

    fn page_of(n: &lumen_core::graph::Node) -> (u32, [f64; 4]) {
        match &n.provenance[0].locator { Locator::Page { n, bbox: Some(b) } => (*n, *b), other => panic!("expected a page locator, got {other:?}") }
    }

    #[test]
    fn projectile_pdf_becomes_a_graph_with_page_and_box_provenance() {
        let bytes = pdf(&[
            &[(24.0, 72.0, 760.0, "Projectile motion"),
              (11.0, 72.0, 720.0, "A projectile moves under gravity alone. Its horizontal"),
              (11.0, 72.0, 706.0, "speed stays constant while it rises and falls."),
              (16.0, 72.0, 660.0, "Equations"),
              (11.0, 100.0, 630.0, "R = v0^2 sin(2 theta)/g"),
              (11.0, 72.0, 600.0, "Take g = 9.81 m/s^2 for the gravitational acceleration."),
              (10.0, 72.0, 560.0, "Figure 1: Trajectory of the ball.")],
            &[(16.0, 72.0, 760.0, "References"),
              (11.0, 72.0, 730.0, "Halliday, Resnick, Walker. Fundamentals of Physics.")],
        ]);
        let out = ingest_pdf("paper.pdf", &bytes).unwrap();
        let g = &out.graph;
        assert!(g.check().is_empty(), "{:?}", g.check());

        let concepts: Vec<&str> = g.of_kind(NodeKind::Concept).map(|n| n.label.as_str()).collect();
        assert_eq!(concepts, ["Projectile motion", "Equations", "References"], "headings found from font size");
        let (page, b) = page_of(g.of_kind(NodeKind::Concept).next().unwrap());
        assert_eq!(page, 1);
        assert!((b[0] - 72.0).abs() < 0.5 && (b[1] - 760.0).abs() < 0.5 && b[2] > 200.0 && (b[3] - 784.0).abs() < 1.0, "title box {b:?}");

        let eq = g.of_kind(NodeKind::Equation).next().expect("equation line");
        let info = eq.equation.as_ref().unwrap();
        assert!(info.ast.is_some(), "plain notation was normalised and parsed: {}", info.latex);
        let syms: Vec<&str> = info.variables.iter().map(|id| g.node(id).unwrap().label.as_str()).collect();
        for s in ["R", "v_0", "theta", "g"] { assert!(syms.contains(&s), "{s} in {syms:?}"); }

        let gv = g.of_kind(NodeKind::Variable).find(|n| n.label == "g").unwrap();
        assert_eq!(gv.variable.as_ref().unwrap().value, Some(9.81));
        assert_eq!(gv.variable.as_ref().unwrap().unit, Some(Dimension::Acceleration));
        assert_eq!(page_of(gv).0, 1);
        assert!((page_of(gv).1[1] - 600.0).abs() < 0.5, "value provenance is the line that states it");

        assert!(g.of_kind(NodeKind::Figure).next().unwrap().label.starts_with("Figure 1"));
        let cite = g.of_kind(NodeKind::Citation).next().unwrap();
        assert!(cite.label.starts_with("Halliday"));
        assert_eq!(page_of(cite).0, 2);
        assert!(g.of_kind(NodeKind::Entity).count() == 0, "PDF text has no bold markup");
    }

    #[test]
    fn a_pdf_without_text_reports_no_text_layer() {
        let bytes = pdf(&[&[]]);
        assert_eq!(ingest_pdf("scan.pdf", &bytes).err(), Some(IngestError::NoTextLayer("No text layer found — OCR is not yet supported".into())));
        assert!(matches!(ingest_pdf("junk.pdf", b"not a pdf"), Err(IngestError::Unreadable(_))));
    }

    #[test]
    fn plain_notation_is_normalised_to_the_latex_subset() {
        assert_eq!(to_latex("v = v0 + a t"), "v = v_0 + a t");
        assert_eq!(to_latex("T = 2π√(L/g)").replace(' ', ""), "T=2\\pi\\sqrt(L/g)");
        assert_eq!(to_latex("x = A cos(omega t)"), "x = A \\cos(\\omega t)");
        assert!(lumen_core::expr::parse(&to_latex("E = m c²")).is_ok());
        assert_eq!(to_latex("y = sin θ").replace(' ', ""), "y=\\sin\\theta", "one backslash each");
        assert!(lumen_core::expr::parse(&to_latex("T = 2π√(L/g)")).is_ok());
        assert!(!looks_like_equation("The value is defined as x = 3 throughout this chapter."));
        assert_eq!(escape("*not* emphasis $5"), "\\*not\\* emphasis \\$5");
        assert_eq!(escape("1. not a list"), "\\1. not a list");
    }
}
