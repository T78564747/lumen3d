//! More ingest (PRD-3 §7): LaTeX, HTML, JSON and Jupyter, and OCR for scanned PDFs. Text formats are turned
//! into the Markdown the Markdown reader understands, one output line per source line, so its line-based
//! provenance points into the original file; notebooks and scans get their locators remapped to cells and pages.

use crate::{ingest_csv, ingest_markdown, IngestError, Ingested};
use lumen_core::spec::Locator;

/// Unescaped `%` starts a LaTeX comment.
fn strip_comment(line: &str) -> &str {
    let b = line.as_bytes();
    for i in 0..b.len() { if b[i] == b'%' && (i == 0 || b[i - 1] != b'\\') { return &line[..i]; } }
    line
}

/// The argument of `\cmd{...}` at the start of `s` (after the command name): (inside, rest).
fn braced(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start().strip_prefix('*').unwrap_or(s.trim_start()).trim_start();
    let s = s.strip_prefix('{')?;
    let mut depth = 1;
    for (i, c) in s.char_indices() { match c { '{' => depth += 1, '}' => { depth -= 1; if depth == 0 { return Some((&s[..i], &s[i + 1..])); } } _ => {} } }
    None
}

const DISPLAY_ENVS: &[&str] = &["equation", "equation*", "displaymath", "multline", "multline*", "gather", "gather*", "align", "align*", "eqnarray", "eqnarray*"];

/// LaTeX to Markdown, line for line.
pub fn latex_to_markdown(src: &str) -> String {
    let lines: Vec<&str> = src.lines().collect();
    let mut out = vec![String::new(); lines.len()];
    let body_start = lines.iter().position(|l| l.contains(r"\begin{document}")).map_or(0, |i| i + 1);
    let mut display: Option<(usize, bool, Vec<String>)> = None; // (start line, one equation per row, rows)
    for (i, raw) in lines.iter().enumerate() {
        let line = strip_comment(raw).trim();
        if let Some(t) = line.strip_prefix(r"\title").and_then(braced) { out[i] = format!("# {}", t.0); continue; }
        if i < body_start { continue; }
        if let Some((start, rows_each, rows)) = display.as_mut() {
            let ends = DISPLAY_ENVS.iter().any(|e| line.contains(&format!(r"\end{{{e}}}"))) || line.contains(r"\]");
            let content = DISPLAY_ENVS.iter().fold(line.to_string(), |l, e| l.replace(&format!(r"\end{{{e}}}"), "")).replace(r"\]", "");
            if !content.trim().is_empty() { rows.push(content); }
            if ends {
                let clean = |r: &str| { let mut r = r.replace('&', "").replace(r"\nonumber", ""); while let Some(a) = r.find(r"\label{") { let b = r[a..].find('}').map_or(r.len(), |b| a + b + 1); r.replace_range(a..b, ""); } r.trim().trim_end_matches(r"\\").trim().to_string() };
                if *rows_each {
                    let rows_split: Vec<String> = rows.join(" ").split(r"\\").map(clean).filter(|r| !r.is_empty()).collect();
                    for (k, r) in rows_split.iter().enumerate() { let at = (*start + k).min(i); out[at] = format!("{} $${r}$$", out[at]).trim().to_string(); }
                } else {
                    let eq = clean(&rows.join(" "));
                    if !eq.is_empty() { out[*start] = format!("$${eq}$$"); }
                }
                display = None;
            }
            continue;
        }
        if let Some(e) = DISPLAY_ENVS.iter().find(|e| line.starts_with(&format!(r"\begin{{{e}}}"))) {
            let rest = line[format!(r"\begin{{{e}}}").len()..].to_string();
            display = Some((i, e.starts_with("align") || e.starts_with("gather") || e.starts_with("eqnarray"), Vec::new()));
            let one_line_end = DISPLAY_ENVS.iter().any(|x| rest.contains(&format!(r"\end{{{x}}}")));
            if !rest.trim().is_empty() || one_line_end {
                // Reprocess the remainder through the same path.
                let (s, each, mut rows) = display.take().expect("just set");
                let content = DISPLAY_ENVS.iter().fold(rest.clone(), |l, e| l.replace(&format!(r"\end{{{e}}}"), ""));
                rows.push(content);
                if one_line_end { out[s] = format!("$${}$$", rows.join(" ").replace('&', "").trim()); } else { display = Some((s, each, rows)); }
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix(r"\[") {
            if let Some(eq) = rest.strip_suffix(r"\]") { out[i] = format!("$${}$$", eq.trim()); } else { display = Some((i, false, vec![rest.to_string()])); }
            continue;
        }
        let heading = [(r"\chapter", "#"), (r"\section", "#"), (r"\subsection", "##"), (r"\subsubsection", "###")].iter()
            .find_map(|(c, h)| line.strip_prefix(c).filter(|r| r.trim_start().starts_with(['{', '*'])).and_then(braced).map(|(t, _)| format!("{h} {t}")));
        if let Some(h) = heading { out[i] = h; continue; }
        if line.starts_with(r"\begin{") || line.starts_with(r"\end{") || line.starts_with(r"\maketitle") || line.starts_with(r"\label{") { continue; }
        let mut text = line.strip_prefix(r"\item").map(|r| format!("- {}", r.trim())).unwrap_or_else(|| line.to_string());
        for (cmd, wrap) in [(r"\textbf{", "**"), (r"\emph{", "*"), (r"\textit{", "*")] {
            while let Some(a) = text.find(cmd) {
                let Some((inner, rest)) = braced(&text[a + cmd.len() - 1..]) else { break };
                text = format!("{}{wrap}{inner}{wrap}{rest}", &text[..a]);
            }
        }
        for cmd in [r"\cite{", r"\ref{", r"\eqref{", r"\label{", r"\footnote{"] {
            while let Some(a) = text.find(cmd) { let b = text[a..].find('}').map_or(text.len(), |b| a + b + 1); text.replace_range(a..b, ""); }
        }
        out[i] = text.replace(r"\(", "$").replace(r"\)", "$").replace("~", " ").replace("``", "\"").replace("''", "\"");
    }
    out.join("\n")
}

fn decode_entities(s: &str) -> String {
    let mut s = s.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&minus;", "−").replace("&times;", "×");
    while let Some(a) = s.find("&#") {
        let Some(b) = s[a..].find(';').map(|b| a + b) else { break };
        let code = &s[a + 2..b];
        let c = if let Some(h) = code.strip_prefix(['x', 'X']) { u32::from_str_radix(h, 16).ok() } else { code.parse().ok() }.and_then(char::from_u32);
        match c { Some(c) => s.replace_range(a..=b, &c.to_string()), None => break }
    }
    s.replace("&amp;", "&")
}

/// HTML to Markdown, keeping line breaks: headings, list items, MathML (via its TeX `alttext`) and MathJax.
pub fn html_to_markdown(src: &str) -> String {
    let lower = src.to_ascii_lowercase();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let bytes = src.as_bytes();
    while i < src.len() {
        if bytes[i] != b'<' { let next = src[i..].find('<').map_or(src.len(), |n| i + n); out.push_str(&src[i..next]); i = next; continue; }
        let Some(end) = src[i..].find('>').map(|e| i + e) else { out.push_str(&src[i..]); break };
        let tag = &lower[i + 1..end];
        let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        let closing = tag.starts_with('/');
        let skip_to = |close: &str, from: usize| lower[from..].find(close).map_or(src.len(), |c| from + c + close.len());
        match (name.as_str(), closing) {
            ("script" | "style" | "head" | "svg", false) => {
                let stop = skip_to(&format!("</{name}>"), end);
                out.extend(std::iter::repeat_n('\n', src[i..stop].matches('\n').count()));
                i = stop; continue;
            }
            ("math", false) => {
                let alt = src[i..end].find("alttext=\"").map(|a| { let s = i + a + 9; &src[s..s + src[s..].find('"').unwrap_or(0)] });
                let stop = skip_to("</math>", end);
                if let Some(a) = alt { let tex = decode_entities(a); out.push_str(&format!(" ${}$ ", tex.trim().trim_start_matches(r"{\displaystyle").trim_end_matches('}').trim())); }
                out.extend(std::iter::repeat_n('\n', src[i..stop].matches('\n').count()));
                i = stop; continue;
            }
            (h, false) if h.len() == 2 && h.starts_with('h') && h.as_bytes()[1].is_ascii_digit() => { out.push('\n'); out.push_str(&"#".repeat((h.as_bytes()[1] - b'0') as usize)); out.push(' '); }
            (h, true) if h.len() == 2 && h.starts_with('h') && h.as_bytes()[1].is_ascii_digit() => out.push('\n'),
            ("li", false) => out.push_str("\n- "),
            ("br" | "p" | "div" | "tr", _) => out.push('\n'),
            ("td" | "th", false) => out.push(' '),
            _ => {}
        }
        out.extend(std::iter::repeat_n('\n', src[i..=end].matches('\n').count()));
        i = end + 1;
    }
    decode_entities(&out).replace(r"\(", "$").replace(r"\)", "$").replace(r"\[", "$$").replace(r"\]", "$$")
}

pub fn ingest_latex(name: &str, text: &str) -> Result<Ingested, IngestError> { ingest_markdown(name, &latex_to_markdown(text)) }

pub fn ingest_html(name: &str, text: &str) -> Result<Ingested, IngestError> { ingest_markdown(name, &html_to_markdown(text)) }

/// Point Markdown line locators at (cell, line) or (page) of the original, from a line -> place map.
pub(crate) fn remap(ing: &mut Ingested, place: impl Fn(u32) -> Option<Locator>) {
    let fix = |l: &mut Locator| if let Locator::Heading { line, .. } = l && let Some(p) = place(*line) { *l = p; };
    for n in &mut ing.graph.nodes { for p in &mut n.provenance { fix(&mut p.locator); } }
    for e in &mut ing.graph.edges { if let Some(p) = &mut e.provenance { fix(&mut p.locator); } }
}

/// A Jupyter notebook: its Markdown cells (code is never run). Provenance points at cell and line.
pub fn ingest_jupyter(name: &str, text: &str) -> Result<Ingested, IngestError> {
    let nb: serde_json::Value = serde_json::from_str(text).map_err(|e| IngestError::Unreadable(format!("{name}: not a notebook ({e})")))?;
    let cells = nb["cells"].as_array().ok_or_else(|| IngestError::Unreadable(format!("{name}: no cells")))?;
    let (mut md, mut map) = (String::new(), Vec::new()); // map[line - 1] = (cell, line in cell)
    for (idx, c) in cells.iter().enumerate() {
        if c["cell_type"] != "markdown" { continue; }
        let src = match &c["source"] { serde_json::Value::Array(a) => a.iter().filter_map(|s| s.as_str()).collect::<String>(), serde_json::Value::String(s) => s.clone(), _ => continue };
        for (k, l) in src.lines().enumerate() { md.push_str(l); md.push('\n'); map.push((idx as u32, k as u32 + 1)); }
        md.push('\n'); map.push((idx as u32, 0));
    }
    let mut ing = ingest_markdown(name, &md)?;
    remap(&mut ing, |line| map.get(line.checked_sub(1)? as usize).map(|&(idx, line)| Locator::Cell { idx, line }));
    Ok(ing)
}

/// JSON: an array of records becomes a table (as CSV would); anything else is read as `key: value` text.
pub fn ingest_json(name: &str, text: &str) -> Result<Ingested, IngestError> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| IngestError::Unreadable(format!("{name}: not JSON ({e})")))?;
    if let Some(rows) = v.as_array().filter(|a| !a.is_empty() && a.iter().all(|r| r.is_object())) {
        let mut cols: Vec<String> = Vec::new();
        for r in rows { for k in r.as_object().expect("checked").keys() { if !cols.contains(k) { cols.push(k.clone()); } } }
        let mut w = csv::Writer::from_writer(Vec::new());
        w.write_record(&cols).map_err(|e| IngestError::Unreadable(e.to_string()))?;
        for r in rows {
            let cell = |c: &String| match &r[c] { serde_json::Value::String(s) => s.clone(), serde_json::Value::Null => String::new(), x => x.to_string() };
            w.write_record(cols.iter().map(cell)).map_err(|e| IngestError::Unreadable(e.to_string()))?;
        }
        let csv_text = String::from_utf8(w.into_inner().map_err(|e| IngestError::Unreadable(e.to_string()))?).map_err(|e| IngestError::Unreadable(e.to_string()))?;
        return ingest_csv(name, &csv_text);
    }
    let mut md = String::new();
    fn walk(v: &serde_json::Value, path: &str, depth: usize, out: &mut String) {
        if depth > 32 || out.len() > 4_000_000 { return; }
        match v {
            serde_json::Value::Object(m) => {
                if depth > 0 && depth <= 3 && !path.is_empty() { out.push_str(&format!("{} {path}\n", "#".repeat(depth))); }
                for (k, x) in m { walk(x, k, depth + 1, out); }
            }
            serde_json::Value::Array(a) => for x in a { walk(x, path, depth + 1, out); },
            serde_json::Value::String(s) => out.push_str(&format!("{path}: {s}\n")),
            serde_json::Value::Number(n) => out.push_str(&format!("{path} = {n}\n")),
            serde_json::Value::Bool(b) => out.push_str(&format!("{path}: {b}\n")),
            serde_json::Value::Null => {}
        }
    }
    walk(&v, "", 0, &mut md);
    ingest_markdown(name, &md)
}

/// Parquet (M4): its rows become a table, as CSV would. Numbers keep their plain form (not `9.8E0`); dates and
/// times read as text, nested columns as their printed form. Snappy, gzip and zstd compression are read.
pub fn ingest_parquet(name: &str, path: &std::path::Path) -> Result<Ingested, IngestError> {
    use parquet::file::reader::{FileReader, SerializedFileReader};
    use parquet::record::Field;
    let bad = |e: parquet::errors::ParquetError| {
        let m = e.to_string();
        IngestError::Unreadable(if m.contains("Disabled feature") { format!("{name}: {m}; save it with snappy, gzip or zstd compression") } else { format!("{name}: not a readable Parquet file ({m})") })
    };
    let file = std::fs::File::open(path).map_err(|e| IngestError::Unreadable(format!("{name}: {e}")))?;
    let reader = SerializedFileReader::new(file).map_err(bad)?;
    let meta = reader.metadata().file_metadata();
    if meta.num_rows().max(0) as usize > crate::MAX_DATASET_ROWS { return Err(IngestError::LimitExceeded(format!("{name} has {} rows (limit {})", meta.num_rows(), crate::MAX_DATASET_ROWS))); }
    let columns: Vec<String> = meta.schema_descr().root_schema().get_fields().iter().map(|f| f.name().to_string()).collect();
    let mut w = csv::Writer::from_writer(Vec::new());
    let csv_err = |e: csv::Error| IngestError::Unreadable(e.to_string());
    w.write_record(&columns).map_err(csv_err)?;
    for row in reader.get_row_iter(None).map_err(bad)? {
        let row = row.map_err(bad)?;
        w.write_record(row.get_column_iter().map(|(_, f)| match f {
            Field::Null => String::new(),
            Field::Str(s) => s.clone(),
            Field::Float(v) => v.to_string(),
            Field::Double(v) => v.to_string(),
            Field::Float16(v) => v.to_string(),
            other => other.to_string(),
        })).map_err(csv_err)?;
    }
    let csv_text = String::from_utf8(w.into_inner().map_err(|e| IngestError::Unreadable(e.to_string()))?).map_err(|e| IngestError::Unreadable(e.to_string()))?;
    ingest_csv(name, &csv_text)
}

/// OCR gives plain text: mark short title-like lines as headings and wrap `a = b c` formulas in `$...$`, so the
/// Markdown reader finds concepts and equations. One output line per input line.
pub fn ocr_to_markdown(text: &str) -> String {
    const WORDS: &[&str] = &["an", "as", "at", "be", "by", "if", "in", "is", "it", "of", "on", "or", "so", "to", "we", "and", "for", "the", "its", "are", "was", "has", "then", "with"];
    let symbolic = |t: &str| { let t = t.trim_end_matches(['.', ',', ';', ':']);
        !t.is_empty() && !WORDS.contains(&t.to_lowercase().as_str()) && (t.chars().count() <= 2 || t.chars().any(|c| c.is_ascii_digit() || "=+-*/^()".contains(c))) };
    let mut prev_blank = true;
    text.lines().map(|line| {
        let l = line.trim();
        let words: Vec<&str> = l.split_whitespace().collect();
        let out = if l.is_empty() { String::new() }
        else if prev_blank && words.len() <= 6 && !l.ends_with(['.', ',', ';', ':']) && l.chars().next().is_some_and(char::is_uppercase) && !l.contains('=') { format!("## {l}") }
        else if let Some(eq) = words.iter().position(|w| *w == "=") {
            let (mut a, mut b) = (eq, eq);
            while a > 0 && symbolic(words[a - 1]) { a -= 1; }
            while b + 1 < words.len() && symbolic(words[b + 1]) { b += 1; }
            let formula = words[a..=b].join(" ");
            let tail = formula.len() - formula.trim_end_matches(['.', ',', ';', ':']).len();
            let (f, punct) = formula.split_at(formula.len() - tail);
            [words[..a].join(" "), format!("${f}${punct}"), words[b + 1..].join(" ")].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" ")
        } else { l.to_string() };
        prev_blank = l.is_empty();
        out
    }).collect::<Vec<_>>().join("\n")
}

pub const MAX_OCR_PAGES: u32 = 40;
const OCR_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// Run a program with a time limit and no stdin; Err with its stderr on failure.
fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let mut child = std::process::Command::new(program).args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped()).spawn().map_err(|e| format!("{program}: {e}"))?;
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return if status.success() { Ok(()) } else { Err(format!("{program} failed ({status})")) };
        }
        if start.elapsed() > OCR_TIMEOUT { let _ = child.kill(); return Err(format!("{program} took longer than {} s", OCR_TIMEOUT.as_secs())); }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// OCR a scanned PDF (no text layer) with poppler's pdftoppm and tesseract, if installed. The graph is marked
/// `ocr` (generated sessions label its values "From OCR" rather than "Sourced"); provenance points at pages.
pub fn ingest_scanned_pdf(name: &str, path: &std::path::Path) -> Result<Ingested, IngestError> {
    let dir = std::env::temp_dir().join(format!("lumen-ocr-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    std::fs::create_dir_all(&dir).map_err(|e| IngestError::Unreadable(e.to_string()))?;
    let result = (|| {
        let prefix = dir.join("page");
        let (src, pre) = (path.to_str().ok_or("path is not UTF-8")?, prefix.to_str().ok_or("temp path is not UTF-8")?);
        run("pdftoppm", &["-r", "200", "-gray", "-png", "-l", &MAX_OCR_PAGES.to_string(), src, pre])?;
        let mut pages: Vec<std::path::PathBuf> = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "png")).collect();
        pages.sort();
        let (mut md, mut page_of) = (String::new(), Vec::new());
        for (n, img) in pages.iter().enumerate() {
            let base = img.with_extension("");
            run("tesseract", &[img.to_str().ok_or("temp path")?, base.to_str().ok_or("temp path")?, "--psm", "3"])?;
            let text = std::fs::read_to_string(base.with_extension("txt")).unwrap_or_default();
            for l in text.lines() { md.push_str(l); md.push('\n'); page_of.push(n as u32 + 1); }
        }
        if md.trim().is_empty() { return Err("OCR found no text".to_string()); }
        Ok((md, page_of))
    })();
    let _ = std::fs::remove_dir_all(&dir);
    let (md, page_of) = result.map_err(|e| IngestError::NoTextLayer(format!("{name}: no text layer, and OCR did not work: {e}")))?;
    let mut ing = ingest_markdown(name, &ocr_to_markdown(&md))?;
    remap(&mut ing, |line| page_of.get(line.checked_sub(1)? as usize).map(|&n| Locator::Page { n, bbox: None }));
    ing.graph.ocr = true;
    for n in &mut ing.graph.nodes { n.confidence = n.confidence.min(0.5); }
    ing.warnings.push(format!("{name} is a scan: its text came from OCR, so values are labelled \"From OCR\" (check them against the page)"));
    Ok(ing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::graph::NodeKind;

    #[test]
    fn latex_keeps_lines_headings_and_equations() {
        let tex = "\\documentclass{article}\n\\title{Springs}\n\\begin{document}\n\\section{Hooke's law}\nA spring obeys % comment\n\\begin{equation}\nF = -k x \\label{eq:hooke}\n\\end{equation}\nwith \\textbf{stiffness} $k = 200$ N/m.\n\\begin{align}\nU &= \\frac{1}{2} k x^2 \\\\\nT &= 2\\pi\\sqrt{m/k}\n\\end{align}\n\\end{document}\n";
        let md = latex_to_markdown(tex);
        let lines: Vec<&str> = md.lines().collect();
        assert_eq!(md.split('\n').count(), tex.lines().count(), "one line per source line");
        assert_eq!(lines[3], "# Hooke's law");
        assert_eq!(lines[5], "$$F = -k x$$");
        assert!(lines[8].contains("**stiffness**") && lines[8].contains("$k = 200$"));
        assert!(md.contains("$$U = \\frac{1}{2} k x^2$$") && md.contains("$$T = 2\\pi\\sqrt{m/k}$$"), "{md}");
        let g = ingest_latex("springs.tex", tex).unwrap().graph;
        let eq = g.of_kind(NodeKind::Equation).find(|n| n.label.contains("k x")).expect("Hooke's law extracted");
        assert!(matches!(&eq.provenance[0].locator, Locator::Heading { line: 6, .. }), "{:?}", eq.provenance[0].locator);
    }

    #[test]
    fn html_headings_mathml_and_entities() {
        let html = "<html><head><title>x</title><script>var a = 1;\n</script></head><body>\n<h2>Free fall</h2>\n<p>Near the ground <math alttext=\"{\\displaystyle v = g t}\"><mi>v</mi></math> &amp; the height falls.</p>\n<ul><li>g &asymp; 9.81&#160;m/s²</li></ul></body></html>";
        let md = html_to_markdown(html);
        assert!(md.contains("## Free fall") && md.contains("$v = g t$") && md.contains("& the height") && !md.contains("var a"), "{md}");
        let g = ingest_html("fall.html", html).unwrap().graph;
        assert!(g.of_kind(NodeKind::Equation).any(|n| n.label.contains("g t")));
    }

    #[test]
    fn jupyter_markdown_cells_with_cell_locators() {
        let nb = r##"{"cells": [{"cell_type": "markdown", "source": ["# Pendulum\n", "The period is\n", "$$T = 2\\pi\\sqrt{L/g}$$\n"]}, {"cell_type": "code", "source": ["import os; os.system('rm -rf /')"]}, {"cell_type": "markdown", "source": "With $L = 1.5$ m."}], "nbformat": 4}"##;
        let ing = ingest_jupyter("pendulum.ipynb", nb).unwrap();
        let eq = ing.graph.of_kind(NodeKind::Equation).next().expect("equation");
        assert!(matches!(eq.provenance[0].locator, Locator::Cell { idx: 0, line: 3 }), "{:?}", eq.provenance[0].locator);
        assert!(!ing.graph.nodes.iter().any(|n| n.text.as_deref().is_some_and(|t| t.contains("os.system"))), "code cells are not read");
    }

    #[test]
    fn ocr_text_gets_headings_and_formulas() {
        assert_eq!(ocr_to_markdown("Free fall\n\nThe speed grows as v = g t near the ground."), "## Free fall\n\nThe speed grows as $v = g t$ near the ground.");
        assert_eq!(ocr_to_markdown("so F = m a."), "so $F = m a$.");
        assert_eq!(ocr_to_markdown("Energy E = m c^2 holds."), "Energy $E = m c^2$ holds.");
    }

    #[test]
    fn json_records_become_a_table_and_objects_become_text() {
        let ing = ingest_json("planets.json", r#"[{"planet": "Earth", "a_AU": 1.0, "T_yr": 1.0}, {"planet": "Mars", "a_AU": 1.524, "T_yr": 1.881}]"#).unwrap();
        assert_eq!(ing.tables[0].columns, ["planet", "a_AU", "T_yr"]);
        assert_eq!(ing.tables[0].rows.len(), 2);
        let ing = ingest_json("notes.json", r#"{"topic": "Projectile motion", "facts": {"g": 9.81, "launch": "45 degrees gives the longest range"}}"#).unwrap();
        assert!(!ing.graph.nodes.is_empty());
        assert!(ingest_json("bad.json", "{oops").is_err());
    }

    /// Parquet: a typed table (doubles, an optional string column with a gap) in snappy and zstd row groups reads
    /// as a table with plain numbers and units from the headers, as CSV does.
    #[test]
    fn parquet_rows_become_a_table() {
        use parquet::basic::{Compression, ZstdLevel};
        use parquet::data_type::{ByteArray, ByteArrayType, DoubleType};
        use parquet::file::{properties::WriterProperties, writer::SerializedFileWriter};
        let dir = std::env::temp_dir().join(format!("lumen-parquet-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fall.parquet");
        let schema = std::sync::Arc::new(parquet::schema::parser::parse_message_type("message fall { REQUIRED DOUBLE t_s; REQUIRED DOUBLE height_m; OPTIONAL BYTE_ARRAY note (UTF8); }").unwrap());
        for (k, codec) in [Compression::SNAPPY, Compression::ZSTD(ZstdLevel::default())].into_iter().enumerate() {
            let props = std::sync::Arc::new(WriterProperties::builder().set_compression(codec).build());
            let file = std::fs::File::create(if k == 0 { path.clone() } else { dir.join("z.parquet") }).unwrap();
            let mut w = SerializedFileWriter::new(file, schema.clone(), props).unwrap();
            let mut rg = w.next_row_group().unwrap();
            let mut col = 0;
            while let Some(mut c) = rg.next_column().unwrap() {
                match col {
                    0 => { c.typed::<DoubleType>().write_batch(&[0.0, 0.5, 1.0], None, None).unwrap(); }
                    1 => { c.typed::<DoubleType>().write_batch(&[20.0, 18.775, 15.1], None, None).unwrap(); }
                    _ => { c.typed::<ByteArrayType>().write_batch(&[ByteArray::from("dropped"), ByteArray::from("landed")], Some(&[1, 0, 1]), None).unwrap(); }
                }
                c.close().unwrap();
                col += 1;
            }
            rg.close().unwrap();
            w.close().unwrap();
        }
        for p in [path.clone(), dir.join("z.parquet")] {
            let ing = crate::ingest_path(&p).unwrap();
            let t = &ing.tables[0];
            assert_eq!(t.columns, ["t_s", "height_m", "note"]);
            assert_eq!(t.rows, [["0", "20", "dropped"], ["0.5", "18.775", ""], ["1", "15.1", "landed"]], "plain numbers, an empty cell for a null");
        }
        std::fs::write(dir.join("bad.parquet"), b"not parquet").unwrap();
        assert!(matches!(crate::ingest_path(&dir.join("bad.parquet")), Err(IngestError::Unreadable(m)) if m.contains("not a readable Parquet file")));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// OCR, end to end when poppler and tesseract are installed (skipped otherwise): a PDF rendered from an image
    /// of text is read, its values marked OCR and located by page.
    #[test]
    fn a_scanned_pdf_is_read_by_ocr() {
        let have = |p: &str| std::process::Command::new(p).arg("-v").output().is_ok();
        if !(have("tesseract") && have("pdftoppm") && have("sips")) { eprintln!("OCR tools missing: skipped"); return; }
        let dir = std::env::temp_dir().join(format!("lumen-ocr-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A scan: text drawn into an image, wrapped in a PDF with no text layer (macOS sips makes the PDF).
        let png = dir.join("scan.png");
        let svg = dir.join("scan.svg");
        std::fs::write(&svg, "<svg xmlns='http://www.w3.org/2000/svg' width='1700' height='600'><rect width='100%' height='100%' fill='white'/><text x='80' y='200' font-size='64' font-family='Helvetica'>Free fall</text><text x='80' y='360' font-size='56' font-family='Helvetica'>The speed grows as v = g t near the ground.</text></svg>").unwrap();
        if std::process::Command::new("sips").args(["-s", "format", "png", svg.to_str().unwrap(), "--out", png.to_str().unwrap()]).output().map(|o| !o.status.success()).unwrap_or(true) { eprintln!("could not render the test scan: skipped"); return; }
        let pdf = dir.join("scan.pdf");
        assert!(std::process::Command::new("sips").args(["-s", "format", "pdf", png.to_str().unwrap(), "--out", pdf.to_str().unwrap()]).status().unwrap().success());
        let ing = ingest_scanned_pdf("scan.pdf", &pdf).expect("OCR reads it");
        assert!(ing.graph.ocr);
        let text: String = ing.graph.nodes.iter().filter_map(|n| n.text.clone().or(Some(n.label.clone()))).collect::<Vec<_>>().join(" ");
        assert!(text.to_lowercase().contains("free fall") || text.to_lowercase().contains("speed"), "{text}");
        assert!(ing.graph.nodes.iter().all(|n| n.provenance.iter().all(|p| matches!(p.locator, Locator::Page { n: 1, .. }))));
        std::fs::remove_dir_all(&dir).ok();
    }
}
