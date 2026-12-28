//! Eval corpus (PRD §10.3): runs every document in `corpus/labels.json` through ingest and the selector and
//! reports selector accuracy, per-archetype precision, key-equation recall, stated-value recall and
//! provenance accuracy (a sample of citations checked against the source, independently of our extractor:
//! the cited Markdown line or CSV row, or the cited PDF page box read with poppler's `pdftotext`).
//! PDFs and CSVs are not in git: fetch them with `corpus/tools/fetch_all.sh`; missing files are skipped and counted.
//!
//! Run: `cargo test --release -p lumen-gen corpus_eval -- --ignored --nocapture`
//! (`LUMEN_WRITE_EVAL=1` also writes `corpus/eval-report.md`).

use crate::{extracted_equation_symbols, generate_auto, select, suggest, Choice};
use lumen_core::graph::{ConceptGraph, NodeKind};
use lumen_core::spec::Locator;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Instant;

struct Row { session: Result<(), String>, prov_ok: usize, prov_total: usize, file: String, split: String, format: String, expected: String, also: Vec<String>, chosen: String, best: String, eq_found: usize, eq_total: usize, val_found: usize, val_total: usize, ms: f64, missed: Vec<String>, num: NumberedEq }

/// Numbered display equations (PRD-3 §7 PDF equation F1): each paper's equations (1) to (K) are labelled; recall is the
/// share found (an extracted equation has all a label's symbols); precision is the share of extracted equations
/// numbered 1..K that match the label with their number (unparsed ones count as wrong).
#[derive(Default, Clone, Copy)]
struct NumberedEq { labelled: usize, found: usize, extracted: usize, correct: usize }

/// The equation number a PDF line ends with, like `(3)` or `(12).`.
fn equation_number(latex: &str) -> Option<u32> {
    let t = latex.trim_end().trim_end_matches(['.', ',', ';']).trim_end();
    let open = t.strip_suffix(')')?.rfind('(')?;
    let inner = &t[open + 1..t.len() - 1];
    (!inner.is_empty() && inner.len() <= 3 && inner.chars().all(|c| c.is_ascii_digit())).then(|| inner.parse().ok()).flatten()
}

fn chosen_archetype(c: &Choice) -> String {
    match c {
        Choice::Chosen(s) => s.archetype.clone(),
        Choice::Offer(list) => list[0].archetype.clone(), // generate_auto builds the best match
        Choice::ConceptMap => "concept_map".into(),
    }
}

pub fn run(root: &Path) -> String {
    let labels: Value = serde_json::from_str(&std::fs::read_to_string(root.join("labels.json")).expect("corpus/labels.json")).expect("labels.json parses");
    let docs = labels["documents"].as_array().expect("documents");
    let (mut rows, mut skipped, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    for d in docs {
        let file = d["file"].as_str().unwrap().to_string();
        let path = root.join("docs").join(&file);
        if !path.exists() { skipped.push(file); continue; }
        let strs = |v: &Value| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>()).unwrap_or_default();
        let t = Instant::now();
        let ingested = match lumen_ingest::ingest_path(&path) { Ok(i) => i, Err(e) => { failed.push(format!("{file}: {e}")); continue; } };
        // The archetype the user gets: generate_auto's (it runs a document's equation instead of a Concept Map).
        let generated = generate_auto(&ingested.graph);
        let chosen = generated.as_ref().map(|(spec, _)| spec.archetype.clone()).unwrap_or_else(|_| chosen_archetype(&select(&ingested.graph)));
        // The whole pipeline must end in a session that builds (PRD 15.1: a document never ends in an error).
        let session = generated.map_err(|e| e.to_string())
            .and_then(|(spec, _)| lumen_core::build(&spec, &lumen_core::defaults(&spec)).map(|_| ()).map_err(|e| e.to_string()));
        let top = suggest(&ingested.graph);
        let best = top.first().map(|t| format!("{} {:.2}", t.archetype, t.score)).unwrap_or_default();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let extracted = extracted_equation_symbols(&ingested.graph);
        let (mut eq_found, mut missed) = (0, Vec::new());
        let eqs = d["equations"].as_array().cloned().unwrap_or_default();
        for e in &eqs {
            let need: BTreeSet<String> = strs(&e["symbols"]).into_iter().collect();
            if extracted.iter().any(|(_, s)| need.is_subset(s)) { eq_found += 1; } else { missed.push(e["latex"].as_str().unwrap_or("").to_string()); }
        }
        let mut num = NumberedEq::default();
        if let Some(labelled) = d["numbered_equations"].as_array() {
            let want: BTreeMap<u32, BTreeSet<String>> = labelled.iter().filter_map(|e| Some((e["n"].as_u64()? as u32, strs(&e["symbols"]).into_iter().collect()))).collect();
            num.labelled = want.len();
            num.found = want.values().filter(|need| extracted.iter().any(|(_, s)| need.is_subset(s))).count();
            // Every extracted equation that carries a number, parsed or not; one per number.
            let parsed: BTreeMap<&str, &BTreeSet<String>> = extracted.iter().map(|(l, s)| (l.as_str(), s)).collect();
            let mut by_number: BTreeMap<u32, bool> = BTreeMap::new();
            for n in ingested.graph.of_kind(NodeKind::Equation) {
                let Some(latex) = n.equation.as_ref().map(|e| e.latex.as_str()) else { continue };
                // Only numbers up to the last labelled one: equations are labelled (1) to (K) per paper.
                let Some(k) = equation_number(latex).filter(|k| want.keys().next_back().is_some_and(|max| k <= max)) else { continue };
                let ok = want.get(&k).is_some_and(|need| parsed.get(latex).is_some_and(|s| need.is_subset(s)));
                *by_number.entry(k).or_insert(false) |= ok;
            }
            num.extracted = by_number.len();
            num.correct = by_number.values().filter(|&&c| c).count();
            // Development aid: LUMEN_EVAL_NUMBERED=1 prints each labelled equation's outcome, for dev documents only
            // (holdout documents must not guide tuning).
            if std::env::var("LUMEN_EVAL_NUMBERED").is_ok() && d["split"] == "dev" {
                for (k, need) in &want {
                    let found = extracted.iter().any(|(_, s)| need.is_subset(s));
                    let got: Vec<&str> = ingested.graph.of_kind(NodeKind::Equation).filter_map(|n| n.equation.as_ref().map(|e| e.latex.as_str())).filter(|l| equation_number(l) == Some(*k)).collect();
                    let ok = by_number.get(k).copied().unwrap_or(false);
                    println!("NUM {file} ({k}) found={found} numbered_ok={ok} need={need:?} got={:?}", got.first().map(|l| &l[..l.len().min(120)]));
                }
            }
        }
        let vals = d["values"].as_array().cloned().unwrap_or_default();
        let val_found = vals.iter().filter(|v| {
            let (sym, want) = (v["symbol"].as_str().unwrap_or(""), v["value_si"].as_f64().unwrap_or(f64::NAN));
            ingested.graph.of_kind(NodeKind::Variable).any(|n| n.variable.as_ref().is_some_and(|vi| vi.symbol.split('_').next() == Some(sym) && vi.value.is_some_and(|x| (x - want).abs() <= 0.01 * want.abs())))
        }).count();
        let (prov_ok, prov_total) = provenance_check(&path, &ingested.graph, ingested.tables.first().map_or(1, |t| t.header_line));
        rows.push(Row { session, prov_ok, prov_total, file, split: d["split"].as_str().unwrap_or("dev").into(), format: d["format"].as_str().unwrap_or("").into(), expected: d["expected_archetype"].as_str().unwrap().into(), also: strs(&d["also_acceptable"]),
            chosen, best, eq_found, eq_total: eqs.len(), val_found, val_total: vals.len(), ms, missed, num });
    }
    report(&rows, &skipped, &failed, docs.len())
}

/// Lower-case alphanumeric words; for PDFs, LaTeX command names our maths rebuild added are dropped.
fn words(s: &str, drop_commands: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_cmd = false;
    for c in s.chars().chain([' ']) {
        if c.is_alphanumeric() { cur.extend(c.to_lowercase()); continue; }
        if !cur.is_empty() && !(drop_commands && in_cmd) { out.push(std::mem::take(&mut cur)); }
        cur.clear();
        in_cmd = c == '\\';
    }
    out
}

/// At least 80% of the quote's words occur in the cited text, or (for formulas, whose words split
/// differently: `T_0` against `T0`) all the quote's letters and digits occur within the small cited box.
fn covers(quote: &str, cited: &str, pdf: bool) -> Option<bool> {
    let q = words(quote.trim_end_matches("..."), pdf);
    if q.is_empty() { return None; }
    let have: BTreeSet<String> = words(cited, false).into_iter().collect();
    if q.iter().filter(|w| have.contains(*w)).count() * 5 >= q.len() * 4 { return Some(true); }
    // Formulas: poppler reads a stacked fraction in another order, so compare letters as a multiset.
    let skeleton = q.concat();
    let mut pool: BTreeMap<char, usize> = BTreeMap::new();
    for c in words(cited, false).concat().chars() { *pool.entry(c).or_insert(0) += 1; }
    Some(skeleton.chars().count() >= 2 && skeleton.chars().all(|c| pool.get_mut(&c).is_some_and(|n| { let ok = *n > 0; *n = n.saturating_sub(1); ok })))
}

/// Check up to 10 evenly spaced citations of a document; returns (correct, checked).
fn provenance_check(path: &Path, g: &ConceptGraph, header_line: u64) -> (usize, usize) {
    let cites: Vec<_> = g.nodes.iter().flat_map(|n| n.provenance.first()).filter(|p| !p.quote.is_empty()).collect();
    if cites.is_empty() { return (0, 0); }
    let step = cites.len().div_ceil(10);
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let pdf_sizes = path.extension().is_some_and(|e| e == "pdf").then(|| pdf_page_sizes(path)).flatten();
    let (mut ok, mut total) = (0, 0);
    for p in cites.iter().step_by(step.max(1)) {
        let cited = match &p.locator {
            Locator::Heading { line, .. } => lines.get(*line as usize - 1..(*line as usize + 3).min(lines.len())).map(|w| w.join(" ")),
            Locator::Row { row, .. } => lines.get((header_line + row - 2) as usize).map(|l| l.to_string()),
            Locator::Page { n, bbox: Some(b) } => pdf_sizes.as_ref().and_then(|sz| pdf_box_text(path, *n, b, sz.get(*n as usize - 1).copied()?)),
            _ => None,
        };
        let Some(cited) = cited else { continue }; // e.g. pdftotext not installed
        if let Some(good) = covers(&p.quote, &cited, matches!(p.locator, Locator::Page { .. })) {
            total += 1; ok += good as usize;
            if !good && std::env::var("LUMEN_PROV_DEBUG").is_ok() { eprintln!("MISS {} {:?}\n   quote: {:.100}\n   cited: {:.160}", path.display(), p.locator, p.quote, cited.replace('\n', " ")); }
        }
    }
    (ok, total)
}

/// Page heights in points, from poppler's `pdfinfo` (None when it is not installed).
fn pdf_page_sizes(path: &Path) -> Option<Vec<f64>> {
    let out = std::process::Command::new("pdfinfo").args(["-f", "1", "-l", "100000"]).arg(path).output().ok()?;
    let sizes: Vec<f64> = String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.starts_with("Page") && l.contains(" size:"))
        .filter_map(|l| l.split(" x ").nth(1)?.split_whitespace().next()?.parse().ok()).collect();
    (!sizes.is_empty()).then_some(sizes)
}

/// Text inside a PDF box (points, origin bottom-left), padded by 3 pt, read with `pdftotext`.
fn pdf_box_text(path: &Path, page: u32, b: &[f64; 4], height: f64) -> Option<String> {
    let (x, y, w, h) = (b[0] - 3.0, height - b[3] - 3.0, b[2] - b[0] + 6.0, b[3] - b[1] + 6.0);
    let n = page.to_string();
    let out = std::process::Command::new("pdftotext").args(["-f", &n, "-l", &n, "-r", "72", "-x", &format!("{x:.0}"), "-y", &format!("{y:.0}"), "-W", &format!("{w:.0}"), "-H", &format!("{h:.0}")])
        .arg(path).arg("-").output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn pct(a: usize, b: usize) -> String { if b == 0 { "n/a".into() } else { format!("{:.0}% ({a}/{b})", 100.0 * a as f64 / b as f64) } }

fn report(rows: &[Row], skipped: &[String], failed: &[String], total: usize) -> String {
    let ok = |r: &Row| r.chosen == r.expected || r.also.contains(&r.chosen);
    let mut s = String::from("# Eval corpus report\n\n");
    s += &format!("{} documents labelled; {} evaluated, {} skipped (file not fetched), {} failed to ingest.\n\n", total, rows.len(), skipped.len(), failed.len());
    s += "## Summary\n\n| Measure | Result |\n|---|---|\n";
    s += &format!("| Documents that become a working session (generate + build) | {} |\n", pct(rows.iter().filter(|r| r.session.is_ok()).count(), rows.len() + failed.len()));
    s += &format!("| Selector accuracy (chosen archetype acceptable; ingest failures count as wrong) | {} |\n", pct(rows.iter().filter(|r| ok(r)).count(), rows.len() + failed.len()));
    s += &format!("| Selector accuracy, strict (exactly the expected archetype) | {} |\n", pct(rows.iter().filter(|r| r.chosen == r.expected).count(), rows.len() + failed.len()));
    for f in ["md", "pdf", "csv"] {
        let rs: Vec<&Row> = rows.iter().filter(|r| r.format == f && r.split == "dev").collect();
        s += &format!("| Selector accuracy, dev {f} | {} |\n", pct(rs.iter().filter(|r| ok(r)).count(), rs.len()));
    }
    let h3: Vec<&Row> = rows.iter().filter(|r| r.split == "holdout-3").collect();
    if !h3.is_empty() {
        let fmt = |f: &str| h3.iter().filter(|r| r.format == f).count();
        s += &format!("| **Selector accuracy, holdout-3 ({} documents, labelled before their first run; md {}, pdf {}, csv {})** | {} |\n", h3.len(), fmt("md"), fmt("pdf"), fmt("csv"), pct(h3.iter().filter(|r| ok(r)).count(), h3.len()));
        let mut kinds: Vec<&str> = h3.iter().map(|r| r.chosen.as_str()).collect();
        kinds.sort(); kinds.dedup();
        let precisions: Vec<f64> = kinds.iter().map(|k| { let rs: Vec<&&Row> = h3.iter().filter(|r| r.chosen == *k).collect(); rs.iter().filter(|r| ok(r)).count() as f64 / rs.len() as f64 }).collect();
        s += &format!("| **Selector precision, holdout-3 (macro average over chosen archetypes)** | {:.0}% over {} archetypes |\n", 100.0 * precisions.iter().sum::<f64>() / precisions.len().max(1) as f64, precisions.len());
    }
    // PDF numbered-equation F1 per split that has labelled equations (dev: tuning; holdout-3: never tuned on).
    for split in ["dev", "holdout-3"] {
        let n = rows.iter().filter(|r| r.split == split).fold(NumberedEq::default(), |a, r| NumberedEq { labelled: a.labelled + r.num.labelled, found: a.found + r.num.found, extracted: a.extracted + r.num.extracted, correct: a.correct + r.num.correct });
        if n.labelled == 0 { continue; }
        let (rec, prec) = (n.found as f64 / n.labelled as f64, if n.extracted > 0 { n.correct as f64 / n.extracted as f64 } else { 0.0 });
        let f1 = if rec + prec > 0.0 { 2.0 * rec * prec / (rec + prec) } else { 0.0 };
        let bold = if split == "holdout-3" { "**" } else { "" };
        s += &format!("| {bold}PDF numbered-equation F1, {split}{bold} | {f1:.2} (recall {} = {:.0}%, precision {} = {:.0}%) |\n", format_args!("{}/{}", n.found, n.labelled), 100.0 * rec, format_args!("{}/{}", n.correct, n.extracted), 100.0 * prec);
    }
    let hold: Vec<&Row> = rows.iter().filter(|r| r.split == "holdout-2").collect();
    s += &format!("| **Selector accuracy, holdout-2 (never used for tuning)** | {} |\n", pct(hold.iter().filter(|r| ok(r)).count(), hold.len()));
    for f in ["md", "pdf"] {
        let (a, b) = rows.iter().filter(|r| r.format == f).fold((0, 0), |(a, b), r| (a + r.eq_found, b + r.eq_total));
        s += &format!("| Key-equation recall, {f} | {} |\n", pct(a, b));
    }
    let (a, b) = rows.iter().fold((0, 0), |(a, b), r| (a + r.val_found, b + r.val_total));
    s += &format!("| Stated-value recall | {} |\n", pct(a, b));
    for f in ["md", "pdf", "csv"] {
        let (a, b) = rows.iter().filter(|r| r.format == f).fold((0, 0), |(a, b), r| (a + r.prov_ok, b + r.prov_total));
        s += &format!("| Provenance accuracy (sampled citations), {f} | {} |\n", pct(a, b));
    }
    let mut times: Vec<f64> = rows.iter().map(|r| r.ms).collect();
    times.sort_by(f64::total_cmp);
    if let Some(max) = times.last() { s += &format!("| Ingest + select time, median / max | {:.0} ms / {max:.0} ms |\n", times[times.len() / 2]); }

    s += "\n## Precision per chosen archetype\n\nOf the documents the selector put in each archetype, how many belong there (PRD §6.2.2 selector precision).\n\n| Chosen | Precision |\n|---|---|\n";
    // Every archetype that is expected or chosen somewhere, in manifest order, then the Concept Map.
    let used: std::collections::BTreeSet<&str> = rows.iter().flat_map(|r| [r.expected.as_str(), r.chosen.as_str()]).collect();
    let names: Vec<String> = crate::manifests().into_iter().map(|m| m.archetype).chain(["equation".to_string(), "concept_map".to_string()]).collect();
    let archetypes: Vec<&str> = names.iter().map(String::as_str).filter(|a| used.contains(a)).collect();
    for &a in &archetypes {
        let rs: Vec<&Row> = rows.iter().filter(|r| r.chosen == a).collect();
        s += &format!("| {a} | {} |\n", pct(rs.iter().filter(|r| ok(r)).count(), rs.len()));
    }
    s += "\n## Confusion (rows: expected, columns: chosen)\n\n| expected \\ chosen | ";
    s += &archetypes.join(" | ");
    s += &format!(" |\n|---|{}\n", "---|".repeat(archetypes.len()));
    for &e in &archetypes {
        let mut counts = BTreeMap::new();
        for r in rows.iter().filter(|r| r.expected == e) { *counts.entry(r.chosen.as_str()).or_insert(0) += 1; }
        s += &format!("| {e} | {} |\n", archetypes.iter().map(|c| counts.get(c).copied().unwrap_or(0).to_string()).collect::<Vec<_>>().join(" | "));
    }
    s += "\n## Per document\n\nBest = the top-scoring archetype, shown even when its score fell below the offer threshold and a Concept Map was used.\n\n| File | Expected | Chosen | Best score | Key equations | Values | Missed equations |\n|---|---|---|---|---|---|---|\n";
    for r in rows {
        let mark = if ok(r) { "" } else { " ✗" };
        s += &format!("| {} | {}{} | {}{mark} | {} | {}/{} | {}/{} | {} |\n", r.file, r.expected,
            if r.also.is_empty() { String::new() } else { format!(" (or {})", r.also.join(", ")) }, r.chosen, r.best, r.eq_found, r.eq_total, r.val_found, r.val_total,
            r.missed.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(", "));
    }
    let broken: Vec<&Row> = rows.iter().filter(|r| r.session.is_err()).collect();
    if !broken.is_empty() { s += "\n## Sessions that fail to build\n\n"; for r in broken { s += &format!("- {} ({}): {}\n", r.file, r.chosen, r.session.as_ref().unwrap_err()); } }
    if !failed.is_empty() { s += "\n## Ingest failures\n\n"; for f in failed { s += &format!("- {f}\n"); } }
    if !skipped.is_empty() { s += &format!("\n## Skipped (run corpus/tools/fetch_all.sh)\n\n{}\n", skipped.join(", ")); }
    s
}

#[test]
#[ignore = "reads the eval corpus; run in release with --ignored"]
fn corpus_eval() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let report = run(&root);
    println!("{report}");
    if std::env::var("LUMEN_WRITE_EVAL").is_ok_and(|v| v == "1") { std::fs::write(root.join("eval-report.md"), &report).expect("write report"); }
}

#[test]
#[ignore = "diagnostic"]
fn corpus_parse_failures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/docs");
    let mut counts: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let (mut total, mut parsed) = (0, 0);
    for f in std::fs::read_dir(&root).unwrap().flatten() {
        let p = f.path();
        if !matches!(p.extension().and_then(|e| e.to_str()), Some("md") | Some("pdf")) { continue; }
        let Ok(ing) = lumen_ingest::ingest_path(&p) else { continue };
        for n in ing.graph.of_kind(NodeKind::Equation) {
            let Some(info) = &n.equation else { continue };
            total += 1;
            match lumen_core::expr::parse(&info.latex) {
                Ok(_) => parsed += 1,
                Err(e) => { let key: String = e.message.chars().take(60).collect(); let c = counts.entry(key).or_insert((0, String::new())); c.0 += 1; if c.1.is_empty() { c.1 = format!("{}: {}", p.file_name().unwrap().to_string_lossy(), info.latex.chars().take(90).collect::<String>()); } }
            }
        }
    }
    println!("equations: {total}, parsed: {parsed}");
    let mut v: Vec<_> = counts.into_iter().collect();
    v.sort_by_key(|e| std::cmp::Reverse(e.1.0));
    for (msg, (n, ex)) in v.iter().take(40) { println!("{n:5}  {msg}   e.g. {ex}"); }
}

#[test]
#[ignore = "diagnostic"]
fn corpus_pdf_equations() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/docs");
    for f in std::env::var("LUMEN_DOCS").unwrap_or("arxiv-2104.08621.pdf,arxiv-1206.6489.pdf,arxiv-2310.01776.pdf".into()).split(',') {
        let g = lumen_ingest::ingest_path(&root.join(f)).unwrap().graph;
        println!("== {f}");
        for sg in suggest(&g).iter().take(2) { println!("   SCORE {} {:.2}: {}", sg.archetype, sg.score, sg.reasons.join("; ").chars().take(300).collect::<String>()); }
        for n in g.of_kind(NodeKind::Equation).take(25) { println!("   {} {}", if n.equation.as_ref().is_some_and(|e| e.ast.is_some()) { "ok " } else { "ERR" }, n.label.chars().take(100).collect::<String>()); }
    }
}

#[test]
fn equation_numbers_at_the_end_of_a_line() {
    assert_eq!(equation_number(r"x(t) = \frac{U}{k}(1 - e^{-kt}), (3)"), Some(3));
    assert_eq!(equation_number("E = mc^2 (12)."), Some(12));
    assert_eq!(equation_number("f(x) = g(x)"), None, "a function call is not a number");
    assert_eq!(equation_number("y = (a)"), None);
    assert_eq!(equation_number("a = b (2024)"), None, "more than 3 digits is not an equation number");
}
