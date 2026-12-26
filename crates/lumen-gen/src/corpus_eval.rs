//! Eval corpus (PRD §10.3): runs every document in `corpus/labels.json` through ingest and the selector and
//! reports selector accuracy, per-archetype precision, key-equation recall and stated-value recall.
//! PDFs and CSVs are not in git: fetch them with `corpus/tools/fetch_all.sh`; missing files are skipped and counted.
//!
//! Run: `cargo test --release -p lumen-gen corpus_eval -- --ignored --nocapture`
//! (`LUMEN_WRITE_EVAL=1` also writes `corpus/eval-report.md`).

use crate::{equation_symbols, select, suggest, Choice};
use lumen_core::graph::NodeKind;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Instant;

struct Row { file: String, split: String, format: String, expected: String, also: Vec<String>, chosen: String, best: String, eq_found: usize, eq_total: usize, val_found: usize, val_total: usize, ms: f64, missed: Vec<String> }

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
        let chosen = chosen_archetype(&select(&ingested.graph));
        let top = suggest(&ingested.graph);
        let best = top.first().map(|t| format!("{} {:.2}", t.archetype, t.score)).unwrap_or_default();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let extracted = equation_symbols(&ingested.graph);
        let (mut eq_found, mut missed) = (0, Vec::new());
        let eqs = d["equations"].as_array().cloned().unwrap_or_default();
        for e in &eqs {
            let need: BTreeSet<String> = strs(&e["symbols"]).into_iter().collect();
            if extracted.iter().any(|(_, s)| need.is_subset(s)) { eq_found += 1; } else { missed.push(e["latex"].as_str().unwrap_or("").to_string()); }
        }
        let vals = d["values"].as_array().cloned().unwrap_or_default();
        let val_found = vals.iter().filter(|v| {
            let (sym, want) = (v["symbol"].as_str().unwrap_or(""), v["value_si"].as_f64().unwrap_or(f64::NAN));
            ingested.graph.of_kind(NodeKind::Variable).any(|n| n.variable.as_ref().is_some_and(|vi| vi.symbol.split('_').next() == Some(sym) && vi.value.is_some_and(|x| (x - want).abs() <= 0.01 * want.abs())))
        }).count();
        rows.push(Row { file, split: d["split"].as_str().unwrap_or("dev").into(), format: d["format"].as_str().unwrap_or("").into(), expected: d["expected_archetype"].as_str().unwrap().into(), also: strs(&d["also_acceptable"]),
            chosen, best, eq_found, eq_total: eqs.len(), val_found, val_total: vals.len(), ms, missed });
    }
    report(&rows, &skipped, &failed, docs.len())
}

fn pct(a: usize, b: usize) -> String { if b == 0 { "n/a".into() } else { format!("{:.0}% ({a}/{b})", 100.0 * a as f64 / b as f64) } }

fn report(rows: &[Row], skipped: &[String], failed: &[String], total: usize) -> String {
    let ok = |r: &Row| r.chosen == r.expected || r.also.contains(&r.chosen);
    let mut s = String::from("# Eval corpus report\n\n");
    s += &format!("{} documents labelled; {} evaluated, {} skipped (file not fetched), {} failed to ingest.\n\n", total, rows.len(), skipped.len(), failed.len());
    s += "## Summary\n\n| Measure | Result |\n|---|---|\n";
    s += &format!("| Selector accuracy (chosen archetype acceptable; ingest failures count as wrong) | {} |\n", pct(rows.iter().filter(|r| ok(r)).count(), rows.len() + failed.len()));
    s += &format!("| Selector accuracy, strict (exactly the expected archetype) | {} |\n", pct(rows.iter().filter(|r| r.chosen == r.expected).count(), rows.len() + failed.len()));
    for f in ["md", "pdf", "csv"] {
        let rs: Vec<&Row> = rows.iter().filter(|r| r.format == f && r.split == "dev").collect();
        s += &format!("| Selector accuracy, dev {f} | {} |\n", pct(rs.iter().filter(|r| ok(r)).count(), rs.len()));
    }
    let hold: Vec<&Row> = rows.iter().filter(|r| r.split == "holdout-2").collect();
    s += &format!("| **Selector accuracy, holdout-2 (never used for tuning)** | {} |\n", pct(hold.iter().filter(|r| ok(r)).count(), hold.len()));
    for f in ["md", "pdf"] {
        let (a, b) = rows.iter().filter(|r| r.format == f).fold((0, 0), |(a, b), r| (a + r.eq_found, b + r.eq_total));
        s += &format!("| Key-equation recall, {f} | {} |\n", pct(a, b));
    }
    let (a, b) = rows.iter().fold((0, 0), |(a, b), r| (a + r.val_found, b + r.val_total));
    s += &format!("| Stated-value recall | {} |\n", pct(a, b));
    let mut times: Vec<f64> = rows.iter().map(|r| r.ms).collect();
    times.sort_by(f64::total_cmp);
    if let Some(max) = times.last() { s += &format!("| Ingest + select time, median / max | {:.0} ms / {max:.0} ms |\n", times[times.len() / 2]); }

    s += "\n## Precision per chosen archetype\n\nOf the documents the selector put in each archetype, how many belong there (PRD §6.2.2 selector precision).\n\n| Chosen | Precision |\n|---|---|\n";
    let archetypes = ["mechanics", "waves", "data_landscape", "concept_map"];
    for a in archetypes {
        let rs: Vec<&Row> = rows.iter().filter(|r| r.chosen == a).collect();
        s += &format!("| {a} | {} |\n", pct(rs.iter().filter(|r| ok(r)).count(), rs.len()));
    }
    s += "\n## Confusion (rows: expected, columns: chosen)\n\n| expected \\ chosen | ";
    s += &archetypes.join(" | ");
    s += " |\n|---|---|---|---|---|\n";
    for e in archetypes {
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
