//! PDF (text layer) -> Concept Graph. Provenance unit: page + bounding box in PDF points (PRD §6.1).
//!
//! Text is collected per character with its position (pdf-extract), grouped into lines with bounding boxes,
//! and turned into Markdown by layout: lines in noticeably larger type become headings (level by size),
//! short lines with `=` become equations (plain notation normalised: `v0` -> `v_0`, `theta` -> `\theta`,
//! `²` -> `^2`), `Figure N:` lines become figures, and lines under a References heading become citations.
//! The Markdown extractor then builds the graph, and every provenance is mapped back to its page and box.
//!
//! Display maths is rebuilt from glyph positions: around an equation line, small raised or lowered glyphs
//! become `^{..}` / `_{..}`, short fragments just above and below that overlap in x become `\frac{..}{..}`,
//! a raised `√` becomes `\sqrt`, and pieces on the same baseline are joined (`assemble_math`).
//!
//! Limits: no OCR (scanned pages fail with NoTextLayer), no table detection, no MathML; multi-column
//! layouts are read in drawing order; matrices, cases and multi-line derivations are not rebuilt.

use crate::{ingest_markdown, IngestError, Ingested};
use lumen_core::spec::Locator;
use pdf_extract::{Document, MediaBox, OutputDev, OutputError, Transform};

/// PRD §6.1 default limit.
pub const MAX_PAGES: usize = 500;

/// One drawn character: its text, horizontal extent, baseline height and size.
#[derive(Clone, Debug, PartialEq)]
struct Glyph { s: String, x0: f64, x1: f64, y: f64, size: f64 }

#[derive(Clone, Debug, PartialEq)]
struct Line { page: u32, text: String, bbox: [f64; 4], size: f64, glyphs: Vec<Glyph> }

#[derive(Default)]
struct Collector { page: u32, lines: Vec<Line>, current: Option<Line>, last_end: f64, media: [f64; 4] }

impl Collector {
    fn flush(&mut self) {
        if let Some(l) = self.current.take() && !l.text.trim().is_empty() {
            self.lines.push(Line { text: l.text.trim().to_string(), ..l });
        }
    }
}

impl OutputDev for Collector {
    fn begin_page(&mut self, page_num: u32, media: &MediaBox, _art: Option<(f64, f64, f64, f64)>) -> Result<(), OutputError> {
        self.page = page_num;
        self.media = [media.llx, media.lly, media.urx, media.ury];
        Ok(())
    }
    fn end_page(&mut self) -> Result<(), OutputError> { self.flush(); Ok(()) }
    fn output_character(&mut self, trm: &Transform, width: f64, _spacing: f64, font_size: f64, ch: &str) -> Result<(), OutputError> {
        // Typographic ligatures (ﬀ ﬁ ﬂ ﬃ ﬄ) become their letters, so "coeﬃcient" reads as "coefficient".
        let ch = match ch { "ﬀ" => "ff", "ﬁ" => "fi", "ﬂ" => "fl", "ﬃ" => "ffi", "ﬄ" => "ffl", "ﬅ" | "ﬆ" => "st", c => c };
        // Rotated text (e.g. the arXiv identifier printed up the margin) is not body text.
        if trm.m12.abs() > 0.1 * trm.m11.abs() || trm.m21.abs() > 0.1 * trm.m22.abs() { return Ok(()); }
        // Scale of the text matrix applied to the font size (as pdf-extract's own text output does).
        let size = ((font_size * (trm.m11 + trm.m21)).abs() * (font_size * (trm.m12 + trm.m22)).abs()).sqrt().max(1e-6);
        let (x, y) = (trm.m31, trm.m32);
        // Text placed off the page (seen with labels inside embedded plots) has no place to cite.
        let m = self.media;
        if m[2] > m[0] && !(m[0] - 1.0..=m[2] + 1.0).contains(&x) || m[3] > m[1] && !(m[1] - 1.0..=m[3] + 1.0).contains(&y) { return Ok(()); }
        // A new baseline, a jump back, or a wide jump forward (the gap between two columns) starts a new line.
        let new_line = match &self.current { Some(l) => (y - l.bbox[1]).abs() > size * 0.5 || x < self.last_end - size * 2.0 || x > self.last_end + size * 1.5, None => true };
        if new_line {
            self.flush();
            self.current = Some(Line { page: self.page, text: String::new(), bbox: [x, y, x, y + size], size, glyphs: Vec::new() });
        } else if x > self.last_end + size * 0.15 {
            self.current.as_mut().expect("open").text.push(' ');
        }
        let advance = width * size;
        let l = self.current.as_mut().expect("open");
        l.text.push_str(ch);
        if !ch.trim().is_empty() { l.glyphs.push(Glyph { s: ch.to_string(), x0: x, x1: x + advance, y, size }); }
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
        if (GREEK.contains(&letters.as_str()) || FUNCS.contains(&letters.as_str())) && !out.ends_with('\\') { out.push('\\'); }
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

/// Longer words that appear inside formulas.
const MATH_WORDS: &[&str] = &["const", "constant"];

/// The line without a trailing equation number like `(3)`, spaces collapsed.
fn without_number(t: &str) -> String {
    let t = t.trim_end();
    let core = t.strip_suffix(')').and_then(|u| u.rfind('(').map(|o| (o, &u[o + 1..]))).filter(|(_, n)| !n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()))
        .map_or(t, |(o, _)| &t[..o]);
    core.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn looks_like_equation(t: &str) -> bool {
    let t = without_number(t);
    let long_words = t.split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().count() > 4 && !GREEK.contains(w) && !FUNCS.contains(w) && !MATH_WORDS.contains(w)).count();
    t.contains('=') && t.chars().count() <= 100 && long_words == 0
}

/// A numerator or denominator run: x0, x1, baseline height, and its pieces by x.
type Run = (f64, f64, f64, Vec<(f64, String)>);

/// A line that is only an equation number, like `(3)` or `(12a)`.
fn is_number_line(t: &str) -> bool {
    let t = t.trim();
    t.len() >= 3 && t.len() <= 6 && t.starts_with('(') && t.ends_with(')') && t[1..t.len() - 1].chars().next().is_some_and(|c| c.is_ascii_digit())
        && t[1..t.len() - 1].chars().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
}

/// A numbered display with no `=` (`t -> t + e (6)`, `u : S x S -> R (2)`): an equation number, no prose words, and
/// some maths in it.
fn numbered_display(t: &str) -> bool {
    let core = without_number(t);
    core.len() < t.trim().len() && !core.is_empty() && core.chars().count() <= 100
        && !core.split(|c: char| !c.is_alphabetic()).any(|w| w.chars().count() > 4 && !GREEK.contains(&w) && !FUNCS.contains(&w))
        && core.chars().any(|c| "=+−-×·/^∇∂→←<>≤≥≈∑∫√±".contains(c) || ('\u{0391}'..='\u{03C9}').contains(&c))
}

/// Whether a short fragment could be part of a formula (no prose words).
fn math_like(t: &str) -> bool {
    t.chars().count() <= 25 && !t.split(|c: char| !c.is_alphabetic()).any(|w| w.len() > 4 && !GREEK.contains(&w) && !FUNCS.contains(&w))
}

/// `math_like`, also judged on the piece's full-size glyphs alone: a base letter and its small subscript letters
/// (A_cube) read as one long word in the text.
fn math_like_line(l: &Line) -> bool {
    if math_like(&l.text) { return true; }
    let mut main = String::new();
    let mut end = f64::NEG_INFINITY;
    for g in &l.glyphs {
        if g.x0 > end + 0.15 * g.size { main.push(' '); }
        if g.size >= 0.85 * l.size { main.push_str(&g.s); } else { main.push(' '); }
        end = g.x1;
    }
    math_like(main.trim())
}

/// Rebuild 2D display maths around equation lines (see the module docs). Returns, per anchor line, its
/// LaTeX, and marks the fragments folded into it as used.
fn assemble_math(lines: &[Line]) -> (Vec<Option<String>>, Vec<bool>, Vec<[f64; 4]>) {
    let mut boxes: Vec<[f64; 4]> = lines.iter().map(|l| l.bbox).collect();
    let mut latex = vec![None; lines.len()];
    let mut used = vec![false; lines.len()];
    for (a, line) in lines.iter().enumerate() {
        if used[a] || !(looks_like_equation(&line.text) || line.text.trim_end().ends_with('=') || numbered_display(&line.text)) || line.glyphs.is_empty() { continue; }
        // Glyphs drawn out of x order (overlapping chunks): rebuilding by position would interleave them.
        if line.glyphs.windows(2).any(|w| w[1].x0 < w[0].x0 - 0.5 * w[0].size) {
            if looks_like_equation(&line.text) {
                // Still take its equation number from the right margin.
                let size = line.size.max(1.0);
                let number = (a + 1..(a + 40).min(lines.len())).find(|&i| !used[i] && lines[i].page == line.page && is_number_line(&lines[i].text)
                    && lines[i].bbox[0] >= line.bbox[2] - 0.2 * size && (lines[i].bbox[1] - line.bbox[1]).abs() <= 0.5 * size);
                let mut t = line.text.clone();
                if let Some(i) = number { used[i] = true; t = format!("{} {}", t, lines[i].text.trim()); }
                latex[a] = Some(to_latex(&t));
            }
            continue;
        }
        // Baseline and size of the line: its full-size glyphs.
        let size = line.glyphs.iter().map(|g| g.size).fold(0.0, f64::max);
        let mut ys: Vec<f64> = line.glyphs.iter().filter(|g| g.size >= 0.9 * size).map(|g| g.y).collect();
        ys.sort_by(f64::total_cmp);
        let base = ys[ys.len() / 2];
        // Fragments nearby on the same page: within one line height vertically, overlapping or to the right.
        // A piece on the same baseline joins only from the right (never overlapping: some PDFs draw a line in
        // overlapping chunks, and merging those by x interleaves their letters).
        // Judged by the piece's full-size glyphs: its own scripts (the 2 of 6l^2) sit off the baseline.
        let same_baseline = |l: &Line| {
            let mut full = l.glyphs.iter().filter(|g| g.size >= 0.85 * l.size).peekable();
            full.peek().is_some() && full.all(|g| (g.y - base).abs() <= 0.2 * size)
        };
        // Same-baseline pieces join from the right, or from the left (the start of the formula, e.g. the kappa of
        // `kappa^mu =`, drawn as its own piece) when they end before the anchor starts.
        // The reach is wide: the leftward chain below keeps only pieces that touch (within 3 sizes) one after another.
        let left_of = |l: &Line| same_baseline(l) && l.bbox[2] <= line.bbox[0] + 0.2 * size && l.bbox[2] >= line.bbox[0] - 30.0 * size;
        // A line starting with `=` has its left-hand side before it, often a fraction drawn above and below (dx/ds =).
        let lhs_before = line.text.trim_start().starts_with('=');
        let near = |l: &Line| l.page == line.page && l.glyphs.iter().all(|g| (g.y - base).abs() <= 1.0 * size)
            && (l.bbox[0] >= line.bbox[0] - 2.0 * size || left_of(l) || (lhs_before && l.bbox[2] <= line.bbox[0] + 0.2 * size && l.bbox[0] >= line.bbox[0] - 6.0 * size)) && math_like_line(l)
            && (!same_baseline(l) || l.bbox[0] >= line.bbox[2] - 0.2 * size || left_of(l))
            // An equation number sits at the right margin, however far away.
            && (l.bbox[0] <= line.bbox[2] + 25.0 * size || (same_baseline(l) && is_number_line(&l.text)));
        // Wide enough for a formula drawn in many pieces (every script its own run) with its number at the far right.
        let window = a.saturating_sub(10)..(a + 40).min(lines.len());
        let mut parts: Vec<usize> = window.filter(|&i| i != a && !used[i] && near(&lines[i])).collect();
        // Same-baseline pieces chain left to right, each starting after the last (no overlaps between them).
        parts.sort_by(|&p, &q| lines[p].bbox[0].total_cmp(&lines[q].bbox[0]));
        let mut edge = line.bbox[2];
        let right: Vec<usize> = parts.iter().copied().filter(|&i| {
            if !same_baseline(&lines[i]) || left_of(&lines[i]) { return true; }
            let ok = lines[i].bbox[0] >= edge - 0.2 * size;
            if ok { edge = lines[i].bbox[2]; }
            ok
        }).collect();
        // Leftward, each piece must end where the previous one (or the anchor) starts, within a small gap.
        let mut left_edge = line.bbox[0];
        let mut keep_left = std::collections::BTreeSet::new();
        // Scripts left of the anchor (the 3 of l^3) bridge the gap too, though only baseline pieces are kept by it.
        let mut leftward: Vec<usize> = right.iter().copied().filter(|&i| left_of(&lines[i]) || (!same_baseline(&lines[i]) && lines[i].bbox[2] <= line.bbox[0] + 0.2 * size)).collect();
        leftward.sort_by(|&p, &q| lines[q].bbox[2].total_cmp(&lines[p].bbox[2]));
        for i in leftward {
            let l = &lines[i];
            if l.bbox[2] <= left_edge + 0.2 * size && l.bbox[2] >= left_edge - 3.0 * size {
                if left_of(l) { keep_left.insert(i); }
                left_edge = left_edge.min(l.bbox[0]);
            }
        }
        parts = right.into_iter().filter(|i| !left_of(&lines[*i]) || keep_left.contains(i)).collect();
        let mut glyphs: Vec<Glyph> = line.glyphs.clone();
        for &i in &parts { glyphs.extend(lines[i].glyphs.iter().cloned()); }
        glyphs.sort_by(|p, q| p.x0.total_cmp(&q.x0));
        // Classify: baseline, script (small and close) or a fraction part (full size, further away).
        let (mut items, mut above, mut below): (Vec<(f64, String)>, Vec<&Glyph>, Vec<&Glyph>) = (Vec::new(), Vec::new(), Vec::new());
        let mut scripts: Vec<(f64, f64, bool, String, f64)> = Vec::new(); // x0, x1, raised, text, height
        for g in &glyphs {
            let dy = g.y - base;
            if ["˙", "¨", "ˆ", "˜", "¯", "´", "`", "\u{20D7}", "→"].contains(&g.s.as_str()) { continue; } // accents over a letter
            if g.s == "√" { items.push((g.x0, " \\sqrt ".into())); }
            // Brackets are drawn taller and off the baseline when they enclose fractions; they stay on it.
            // Tall delimiters are drawn in pieces, some raised or lowered: they are never scripts.
            else if dy.abs() <= 0.2 * size || ("()[]{}|∣∥‖⟨⟩".contains(g.s.as_str()) && dy.abs() <= 1.5 * size) { items.push((g.x0, g.s.clone())); }
            else if g.size < 0.85 * size && dy.abs() < 0.65 * size {
                match scripts.last_mut() { Some(s) if s.2 == (dy > 0.0) && g.x0 - s.1 <= 0.3 * size => { s.3.push_str(&g.s); s.1 = g.x1; } _ => scripts.push((g.x0, g.x1, dy > 0.0, g.s.clone(), g.y)) }
            }
            else if dy > 0.0 { above.push(g); } else { below.push(g); }
        }
        // Runs of a fraction's numerator or denominator: (x0, x1, baseline height, pieces by x).
        let runs = |gs: &[&Glyph]| {
            let mut r: Vec<Run> = Vec::new();
            for g in gs { match r.last_mut() { Some(x) if g.x0 - x.1 <= 1.2 * size => { let sp = if g.x0 - x.1 > 0.15 * size { " " } else { "" }; x.3.push((g.x0, format!("{sp}{}", g.s))); x.1 = g.x1; } _ => r.push((g.x0, g.x1, g.y, vec![(g.x0, g.s.clone())])) } }
            r
        };
        let (mut num_runs, mut den_runs) = (runs(&above), runs(&below));
        // A small glyph within a numerator's or denominator's span, nearer its baseline than the line's, is that part's
        // own script (the square in (x - vt)^2 under a fraction bar), not a script of the whole line.
        scripts.retain(|sc| {
            let home = num_runs.iter_mut().chain(den_runs.iter_mut())
                .filter(|r| sc.0 >= r.0 - 0.2 * size && sc.0 <= r.1 + 0.6 * size && (sc.4 - r.2).abs() < (sc.4 - base).abs())
                .min_by(|p, q| (sc.4 - p.2).abs().total_cmp(&(sc.4 - q.2).abs()));
            match home {
                Some(r) => { r.3.push((sc.0, format!("{}{{{}}}", if sc.4 > r.2 { '^' } else { '_' }, sc.3))); r.1 = r.1.max(sc.1); false }
                None => true,
            }
        });
        let text_of = |r: &Run| { let mut v = r.3.clone(); v.sort_by(|p, q| p.0.total_cmp(&q.0)); v.into_iter().map(|p| p.1).collect::<String>() };
        let mut num: Vec<(f64, f64, String)> = num_runs.iter().map(|r| (r.0, r.1, text_of(r))).collect();
        let den: Vec<(f64, f64, String)> = den_runs.iter().map(|r| (r.0, r.1, text_of(r))).collect();
        let mut den_used = vec![false; den.len()];
        for n in num.iter_mut() {
            // The first unused denominator overlapping this numerator in x.
            if let Some(j) = (0..den.len()).find(|&j| !den_used[j] && den[j].0 < n.1 + 0.3 * size && n.0 < den[j].1 + 0.3 * size) {
                den_used[j] = true;
                items.push((n.0.min(den[j].0), format!(" \\frac{{{}}}{{{}}} ", n.2, den[j].2)));
                n.2.clear();
            }
        }
        for n in num.into_iter().filter(|n| !n.2.is_empty()) { items.push((n.0, format!("^{{{}}}", n.2))); }
        // A denominator whose numerator was lost (an integral's 1/(A E)) keeps its symbols as plain text.
        for (d, _) in den.into_iter().zip(den_used).filter(|(_, u)| !u) { items.push((d.0, format!(" ({}) ", d.2))); }
        for (x0, _, up, t, _) in scripts { items.push((x0, format!("{}{{{t}}}", if up { '^' } else { '_' }))); }
        items.sort_by(|p, q| p.0.total_cmp(&q.0));
        // Join, with a space where glyphs were visibly apart.
        let mut text = String::new();
        let mut last_x1 = f64::NEG_INFINITY;
        for (x, t) in &items {
            if *x > last_x1 + 0.15 * size && !text.is_empty() { text.push(' '); }
            text.push_str(t);
            let g_end = glyphs.iter().find(|g| g.x0 == *x).map_or(*x + 0.5 * size, |g| g.x1);
            last_x1 = g_end;
        }
        latex[a] = Some(to_latex(&text));
        // The formula's citation box covers every piece folded into it.
        for i in parts {
            used[i] = true;
            let (b, p) = (&mut boxes[a], lines[i].bbox);
            *b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[2]), b[3].max(p[3])];
        }
        // A line starting with `=`, `+` or `-` continues the formula just above it (a multi-line display): append it,
        // with its equation number, to that formula.
        let starts_with_operator = line.text.trim_start().starts_with(['=', '+', '−', '-']);
        if starts_with_operator && let Some(prev) = (a.saturating_sub(6)..a).rev().find(|&i| latex[i].is_some() && !used[i] && lines[i].page == line.page && (lines[i].bbox[1] - line.bbox[3]).abs() <= 3.0 * size) {
            let tail = latex[a].take().unwrap_or_default();
            if let Some(head) = latex[prev].as_mut() { *head = format!("{} {}", without_number(head), tail); }
            used[a] = true;
            let (b, p) = (boxes[a], &mut boxes[prev]);
            *p = [p[0].min(b[0]), p[1].min(b[1]), p[2].max(b[2]), p[3].max(b[3])];
        }
    }
    (latex, used, boxes)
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
    // The PDF libraries can panic on malformed or unusual files; a document must never take the process down, so a
    // panic becomes an unreadable text layer (and ingest_path then tries OCR on the page images).
    let unreadable = || IngestError::NoTextLayer(format!("{doc_name}: the text layer could not be read (the PDF reader failed on this file)"));
    let doc = std::panic::catch_unwind(|| Document::load_mem(bytes)).map_err(|_| unreadable())?
        .map_err(|e| IngestError::Unreadable(format!("{doc_name}: {e}")))?;
    if doc.is_encrypted() { return Err(IngestError::Unreadable(format!("{doc_name} is encrypted"))); }
    let pages = doc.get_pages().len();
    if pages > MAX_PAGES { return Err(IngestError::LimitExceeded(format!("{doc_name} has {pages} pages (limit {MAX_PAGES})"))); }
    let mut c = Collector::default();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pdf_extract::output_doc(&doc, &mut c))).map_err(|_| unreadable())?
        .map_err(|e| IngestError::Unreadable(format!("{doc_name}: {e:?}")))?;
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
    let (math, used, boxes) = assemble_math(&lines);
    // Lines of only numbers and panel letters ("5 10 15 20", "(a) (b)") are plot ticks or page numbers.
    let tick_label = |t: &str| !t.contains('=') && t.split_whitespace().all(|w| {
        let w = w.trim_matches(|c: char| "().,;:%".contains(c));
        w.is_empty() || w.parse::<f64>().is_ok() || (w.chars().count() == 1 && w.chars().all(char::is_alphabetic))
    });
    for (i, l) in lines.iter().enumerate() {
        if used[i] || tick_label(&l.text) { continue; } // folded into a rebuilt formula, or a plot label
        let level = heading_sizes.iter().position(|s| (l.size * 2.0).round() / 2.0 >= *s - 1e-9).filter(|_| l.text.chars().count() <= 100);
        if let Some(level) = level {
            in_refs = ["references", "bibliography", "sources"].contains(&l.text.trim().to_lowercase().as_str());
            push(String::new(), None, &mut md);
            push(format!("{} {}", "#".repeat((level + 1).min(6)), escape(&l.text)), Some(i), &mut md);
            push(String::new(), None, &mut md);
        } else if let Some(rest) = ["Figure ", "Fig. "].iter().find_map(|p| l.text.strip_prefix(p)) {
            push(String::new(), None, &mut md);
            let _ = rest;
            push(format!("![{}](page-{})", escape(&l.text), l.page), Some(i), &mut md); // the caption as printed
            push(String::new(), None, &mut md);
        } else if in_refs {
            push(format!("- {}", escape(&l.text)), Some(i), &mut md);
        } else if let Some(m) = &math[i] {
            push(String::new(), None, &mut md);
            push(format!("$${m}$$"), Some(i), &mut md);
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
                p.locator = Locator::Page { n: lines[*src].page, bbox: Some(boxes[*src]) };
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
    pub(super) fn pdf(pages: &[&[(f64, f64, f64, &str)]]) -> Vec<u8> {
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

#[cfg(test)]
mod math_layout_tests {
    use super::tests::pdf;
    use lumen_core::graph::NodeKind;

    fn equations(bytes: &[u8]) -> Vec<(String, Vec<String>)> {
        let g = super::ingest_pdf("m.pdf", bytes).unwrap().graph;
        g.of_kind(NodeKind::Equation).map(|n| (n.label.clone(), n.equation.as_ref().and_then(|e| e.ast.as_ref()).map(|a| a.variables().into_iter().collect()).unwrap_or_default())).collect()
    }

    /// T0 = 2 L/g typeset as LaTeX does it: L above and g below the main line. (Helvetica has no √, so roots
    /// are covered by the eval corpus PDFs, not here.)
    #[test]
    fn stacked_fractions_are_rebuilt() {
        let body: Vec<(f64, f64, f64, &str)> = (0..6).map(|k| (10.0, 50.0, 700.0 - 12.0 * k as f64, "A pendulum of length L swings under gravity in the laboratory.")).collect();
        let mut lines = body.clone();
        lines.extend([(10.0, 150.0, 600.0, "T0 = 2"), (10.0, 198.0, 609.0, "L"), (10.0, 199.0, 594.0, "g")]);
        let eqs = equations(&pdf(&[&lines]));
        let t = eqs.iter().find(|(l, _)| l.contains("frac")).unwrap_or_else(|| panic!("no rebuilt fraction: {eqs:?}"));
        assert_eq!(t.1, ["L", "T_0", "g"], "{t:?}");
        assert!(!eqs.iter().any(|(l, _)| l == "L" || l == "g"), "fragments are not left behind as separate lines");
    }

    /// A_cube = 6 l^2,  V_cube = l^3  =>  p = 6/l  (1): pieces separated by wide gaps, each with its own scripts
    /// (a base letter and subscript letters read as one long word in the text), join the numbered part on the right.
    #[test]
    fn spaced_pieces_with_scripts_join_the_numbered_part() {
        let mut lines: Vec<(f64, f64, f64, &str)> = (0..6).map(|k| (12.0, 50.0, 700.0 - 14.0 * k as f64, "For example, the surface area to volume ratio of a cube follows.")).collect();
        lines.extend([(12.0, 171.0, 578.0, "A"), (8.0, 179.0, 575.0, "cube"), (12.0, 197.0, 578.0, "= 6l"), (8.0, 222.0, 584.0, "2"), (12.0, 227.0, 578.0, ","),
            (12.0, 252.0, 578.0, "V"), (8.0, 260.0, 575.0, "cube"), (12.0, 278.0, 578.0, "= l"), (8.0, 295.0, 584.0, "3"), (12.0, 322.0, 578.0, "=> p = 6 / l   (1)")]);
        let eqs = equations(&pdf(&[&lines]));
        let e = eqs.iter().find(|(l, _)| l.contains("(1)")).unwrap_or_else(|| panic!("no numbered equation: {eqs:?}"));
        let t = e.0.replace(' ', "");
        assert!(t.starts_with("A_{cube}=6l^{2},V_{cube}=l^{3}=>"), "{e:?}");
    }

    #[test]
    fn small_raised_glyphs_become_superscripts() {
        let mut lines: Vec<(f64, f64, f64, &str)> = (0..6).map(|k| (10.0, 50.0, 700.0 - 12.0 * k as f64, "Free fall from rest covers a distance that grows with time squared.")).collect();
        lines.extend([(10.0, 150.0, 600.0, "y = g t"), (7.0, 181.0, 604.0, "2")]);
        let eqs = equations(&pdf(&[&lines]));
        assert!(eqs.iter().any(|(l, v)| l.contains("^{2}") && v == &["g", "t", "y"]), "{eqs:?}");
    }
}

#[cfg(test)]
mod layout_debug {
    #[test]
    #[ignore = "diagnostic: LUMEN_PDF=path LUMEN_FIND=text"]
    fn dump_lines_near() {
        let (Ok(path), Ok(find)) = (std::env::var("LUMEN_PDF"), std::env::var("LUMEN_FIND")) else { return };
        let doc = pdf_extract::Document::load_mem(&std::fs::read(path).unwrap()).unwrap();
        let mut c = super::Collector::default();
        pdf_extract::output_doc(&doc, &mut c).unwrap();
        c.flush();
        let i = c.lines.iter().position(|l| l.text.contains(&find)).expect("text found");
        for l in &c.lines[i.saturating_sub(4)..(i + 6).min(c.lines.len())] {
            println!("p{} size {:4.1} x {:6.1}..{:6.1} y {:6.1}..{:6.1} | {}", l.page, l.size, l.bbox[0], l.bbox[2], l.bbox[1], l.bbox[3], l.text);
        }
    }
}

#[cfg(test)]
mod equation_diagnostics {
    /// Development aid (run with LUMEN_DIAG_DIR=<folder of PDFs> and --ignored --nocapture): for each PDF, the
    /// equation numbers (1)-(6) that poppler's text layer shows, and what Lumen extracted for each.
    #[test]
    #[ignore]
    fn pdf_equation_diagnostics() {
        let Ok(dir) = std::env::var("LUMEN_DIAG_DIR") else { return };
        let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "pdf")).collect();
        files.sort();
        let (mut shown, mut found, mut parsed) = (0, 0, 0);
        for f in files {
            let txt = std::process::Command::new("pdftotext").args(["-layout", f.to_str().unwrap(), "-"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            let num = |l: &str| { let t = l.trim_end().trim_end_matches(['.', ',']); let o = t.strip_suffix(')')?.rfind('(')?; let n: u32 = t[o + 1..t.len() - 1].parse().ok()?; (1..=6).contains(&n).then_some(n) };
            let mut want: Vec<u32> = txt.lines().filter_map(num).collect();
            want.sort(); want.dedup();
            let g = match crate::ingest_pdf(f.file_name().unwrap().to_str().unwrap(), &std::fs::read(&f).unwrap()) { Ok(i) => i.graph, Err(e) => { println!("== {}: {e}", f.display()); continue } };
            println!("== {}", f.file_name().unwrap().to_string_lossy());
            for n in &want {
                shown += 1;
                let hit = g.of_kind(lumen_core::graph::NodeKind::Equation).find_map(|e| { let eq = e.equation.as_ref()?; num(&eq.latex).filter(|k| k == n).map(|_| (eq.latex.clone(), eq.ast.is_some())) });
                match hit {
                    Some((l, ok)) => { found += 1; if ok { parsed += 1; } println!("  ({n}) {} {}", if ok { "parsed  " } else { "UNPARSED" }, &l[..l.len().min(110)]); }
                    None => println!("  ({n}) MISSING  {}", txt.lines().find(|l| num(l) == Some(*n)).unwrap_or("").trim().chars().take(100).collect::<String>()),
                }
            }
            // LUMEN_DIAG_ALL=1: every extracted equation, numbered or not.
            if std::env::var("LUMEN_DIAG_ALL").is_ok() {
                for e in g.of_kind(lumen_core::graph::NodeKind::Equation) { if let Some(eq) = &e.equation { println!("    all: {}", &eq.latex[..eq.latex.len().min(140)]); } }
            }
        }
        println!("numbered (1)-(6) in the text layer: {shown}; extracted with that number: {found}; of those parsed: {parsed}");
    }
}
