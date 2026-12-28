//! Markdown -> Concept Graph. Provenance unit: heading path + line (PRD §6.1).
//!
//! Extracted: headings (Concept, nested with PartOf), **bold** terms (Entity), `$...$` / `$$...$$`
//! equations (Equation, parsed by `lumen_core::expr`, linked to Variable nodes with Uses), assignments
//! like `$g = 9.81$ m/s^2` (Variable value and unit), tables (Dataset), images (Figure), and list items
//! under a References / Bibliography / Sources heading (Citation).

use crate::{split_unit, IngestError, Ingested, Table, MAX_DOCUMENT_BYTES};
use lumen_core::expr::{self, Expr};
use lumen_core::graph::*;
use lumen_core::spec::{Locator, Provenance};
use lumen_core::units;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::collections::BTreeMap;

struct Builder {
    doc: String,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    tables: Vec<Table>,
    warnings: Vec<String>,
    /// (level, title, node id) of the open headings.
    headings: Vec<(u8, String, String)>,
    variables: BTreeMap<String, String>, // symbol -> node id
    entities: BTreeMap<String, String>,  // lower-case label -> node id
    counters: BTreeMap<&'static str, usize>,
    stats: TextStats,
}

/// A table being read: header cells, finished rows, the row in progress, the cell in progress, start line.
#[derive(Default)]
struct TableState { header: Vec<String>, rows: Vec<Vec<String>>, row: Vec<String>, cell: String, line: u32 }

fn quote(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= 200 { s.to_string() } else { s.chars().take(197).collect::<String>() + "..." }
}

impl Builder {
    fn id(&mut self, prefix: &'static str) -> String {
        let n = self.counters.entry(prefix).or_insert(0);
        *n += 1;
        format!("{prefix}{n}")
    }
    fn provenance(&self, line: u32, text: &str) -> Provenance {
        Provenance { doc: self.doc.clone(), locator: Locator::Heading { path: self.headings.iter().map(|h| h.1.clone()).collect(), line }, quote: quote(text) }
    }
    fn section(&self) -> Option<String> { self.headings.last().map(|h| h.2.clone()) }
    fn add(&mut self, kind: NodeKind, prefix: &'static str, label: &str, line: u32, text: &str, confidence: f64) -> String {
        let id = self.id(prefix);
        let provenance = vec![self.provenance(line, text)];
        self.nodes.push(Node { id: id.clone(), kind, label: label.trim().to_string(), text: None, equation: None, variable: None, dataset: None, provenance, confidence });
        if kind != NodeKind::Concept && let Some(sec) = self.section() {
            self.edges.push(Edge { from: id.clone(), to: sec, kind: EdgeKind::PartOf, provenance: None });
        }
        id
    }
    fn node_mut(&mut self, id: &str) -> &mut Node { self.nodes.iter_mut().find(|n| n.id == id).expect("added") }

    /// Record where a variable's value is stated: that passage becomes its first provenance.
    fn value_source(&mut self, id: &str, line: u32, text: &str) {
        let p = self.provenance(line, text);
        let n = self.node_mut(id);
        if !n.provenance.contains(&p) { n.provenance.insert(0, p); }
    }

    fn variable(&mut self, symbol: &str, line: u32, text: &str) -> String {
        if let Some(id) = self.variables.get(symbol) { return id.clone(); }
        let id = self.add(NodeKind::Variable, "v", symbol, line, text, 0.8);
        self.node_mut(&id).variable = Some(VariableInfo { symbol: symbol.to_string(), unit: None, value: None, range: None });
        self.variables.insert(symbol.to_string(), id.clone());
        id
    }

    /// Returns the variable id when the math is a plain assignment `symbol = number`.
    fn math(&mut self, latex: &str, line: u32, display: bool) -> Option<String> {
        // Multi-line blocks (align, cases, gathered): one equation per line; a line that starts with a relation
        // (`&= ...`) continues the previous line's left side.
        if latex.contains("\\\\") {
            let body = strip_environments(latex);
            let mut lhs = String::new();
            for part in body.split("\\\\").map(|p| p.replace('&', "")).map(|p| p.trim().to_string()).filter(|p| !p.is_empty()) {
                let starts_with_relation = part.starts_with(['=', '<', '>']) || ["\\approx", "\\le", "\\ge", "\\equiv"].iter().any(|r| part.starts_with(r));
                let full = if starts_with_relation && !lhs.is_empty() { format!("{lhs} {part}") } else { part.clone() };
                if !starts_with_relation && let Some(i) = part.find('=') { lhs = part[..i].trim().to_string(); }
                self.math(&full, line, true);
            }
            return None;
        }
        let parsed = expr::parse(latex);
        if let Ok(eq) = &parsed && let (Expr::Var(sym), Some(Expr::Num(v))) = (&eq.lhs, &eq.rhs) {
            let id = self.variable(sym, line, latex);
            if let Some(info) = self.node_mut(&id).variable.as_mut() { info.value = Some(*v); }
            self.value_source(&id, line, latex);
            return Some(id);
        }
        if !latex.contains('=') && !display { return None; } // an inline mention such as $v$
        let id = self.add(NodeKind::Equation, "eq", latex, line, latex, if parsed.is_ok() { 0.95 } else { 0.6 });
        let (ast, vars) = match parsed {
            Ok(eq) => {
                let vars: Vec<String> = eq.variables().into_iter().map(|s| { let v = self.variable(&s, line, latex); self.edges.push(Edge { from: id.clone(), to: v.clone(), kind: EdgeKind::Uses, provenance: None }); v }).collect();
                (Some(eq), vars)
            }
            Err(e) => { self.warnings.push(format!("line {line}: could not parse equation {latex:?}: {}", e.message)); (None, Vec::new()) }
        };
        let symbols = if ast.is_none() { lumen_core::expr::lenient_symbols(latex).into_iter().collect() } else { Vec::new() };
        self.node_mut(&id).equation = Some(EquationInfo { latex: latex.to_string(), ast, variables: vars, symbols });
        None
    }

    /// `g = 9.81 m/s^2` written in plain text.
    fn text_assignments(&mut self, text: &str, line: u32) {
        let words: Vec<&str> = text.split_whitespace().collect();
        for w in words.windows(4) {
            if w[1] != "=" || !w[0].chars().next().is_some_and(char::is_alphabetic) || w[0].len() > 8 { continue; }
            // "v0" is written for v_0
            let letters: String = w[0].chars().take_while(|c| c.is_alphabetic()).collect();
            let digits = &w[0][letters.len()..];
            let sym_owned = if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) { format!("{letters}_{digits}") } else { w[0].to_string() };
            let sym = sym_owned.as_str();
            let Ok(v) = w[2].trim_end_matches([',', ';']).parse::<f64>() else { continue };
            let id = self.variable(sym, line, text);
            self.value_source(&id, line, text);
            let unit = units::parse(w[3].trim_end_matches(['.', ',', ';', ')']));
            if let Some(info) = self.node_mut(&id).variable.as_mut() {
                info.value = Some(v * unit.map_or(1.0, |u| u.1));
                info.unit = unit.map(|u| u.0).or(info.unit);
            }
        }
    }
}

pub fn ingest_markdown(doc: &str, text: &str) -> Result<Ingested, IngestError> {
    if text.len() > MAX_DOCUMENT_BYTES { return Err(IngestError::LimitExceeded(format!("{doc} is {} bytes", text.len()))); }
    let line_starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let line_of = |offset: usize| (line_starts.partition_point(|&s| s <= offset)) as u32;

    let mut b = Builder { doc: doc.to_string(), nodes: Vec::new(), edges: Vec::new(), tables: Vec::new(), warnings: Vec::new(), stats: TextStats::default(),
        headings: Vec::new(), variables: BTreeMap::new(), entities: BTreeMap::new(), counters: BTreeMap::new() };
    let mut heading: Option<(u8, String, u32)> = None;
    let mut strong: Option<(String, u32)> = None;
    let mut image: Option<(String, String, u32)> = None; // alt text, url, line
    let mut table: Option<TableState> = None;
    let mut item: Option<(String, u32)> = None;
    let mut pending_unit_for: Option<String> = None; // variable assigned in math, waiting for a unit in the next text
    let mut in_references = false;

    let options = Options::ENABLE_TABLES | Options::ENABLE_MATH;
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        let line = line_of(range.start);
        // Text-like content goes to whatever is collecting it.
        let content = match &event { Event::Text(t) | Event::Code(t) => Some(t.to_string()), Event::InlineMath(t) => Some(format!("${t}$")), _ => None };
        if let Some(c) = &content {
            if let Some(h) = heading.as_mut() { h.1.push_str(c); continue; }
            if let Some(t) = table.as_mut() { t.cell.push_str(c); continue; }
            if let Some(i) = image.as_mut() { i.0.push_str(c); continue; }
            if let Some(s) = strong.as_mut() { s.0.push_str(c); }
            if let Some(it) = item.as_mut() { it.0.push_str(c); }
        }
        match event {
            Event::Start(Tag::Heading { level, .. }) => heading = Some((level as u8, String::new(), line)),
            Event::End(TagEnd::Heading(_)) => {
                let (level, title, hline) = heading.take().expect("heading open");
                while b.headings.last().is_some_and(|h| h.0 >= level) { b.headings.pop(); }
                let parent = b.section();
                let lower = title.trim().to_lowercase();
                in_references = ["references", "bibliography", "sources", "further reading"].contains(&lower.as_str());
                b.headings.push((level, title.trim().to_string(), String::new()));
                let id = b.add(NodeKind::Concept, "c", &title, hline, &title, 0.9);
                b.headings.last_mut().expect("pushed").2 = id.clone();
                if let Some(p) = parent { b.edges.push(Edge { from: id, to: p, kind: EdgeKind::PartOf, provenance: None }); }
            }
            Event::Text(t) => {
                let t = t.to_string();
                if let Some(var) = pending_unit_for.take() {
                    let first = t.split_whitespace().next().unwrap_or("").trim_end_matches(['.', ',', ';', ')']);
                    if let Some((dim, factor)) = units::parse(first).filter(|_| !first.is_empty())
                        && let Some(info) = b.node_mut(&var).variable.as_mut() {
                        info.unit = Some(dim);
                        info.value = info.value.map(|v| v * factor);
                    }
                }
                b.text_assignments(&t, line);
                b.stats.add(&t);
                if let Some(sec) = b.section() {
                    let n = b.node_mut(&sec);
                    let body = n.text.get_or_insert_with(String::new);
                    if body.chars().count() < 600 { if !body.is_empty() { body.push(' '); } body.push_str(t.trim()); }
                }
            }
            Event::InlineMath(m) => pending_unit_for = b.math(&m, line, false),
            Event::DisplayMath(m) => { b.math(&m, line, true); }
            Event::Start(Tag::Strong) => strong = Some((String::new(), line)),
            Event::End(TagEnd::Strong) => {
                let (label, sline) = strong.take().expect("strong open");
                let key = label.trim().to_lowercase();
                if !key.is_empty() && !b.entities.contains_key(&key) {
                    let id = b.add(NodeKind::Entity, "e", &label, sline, &label, 0.6);
                    b.entities.insert(key, id);
                }
            }
            Event::Start(Tag::Image { dest_url, .. }) => image = Some((String::new(), dest_url.to_string(), line)),
            Event::End(TagEnd::Image) => {
                let (alt, url, iline) = image.take().expect("image open");
                let label = if alt.trim().is_empty() { url.clone() } else { alt };
                b.add(NodeKind::Figure, "f", &label, iline, &label, 0.9); // quote the caption, not the file name
            }
            Event::Start(Tag::Item) if in_references => item = Some((String::new(), line)),
            Event::End(TagEnd::Item) => if let Some((cite, iline)) = item.take() && !cite.trim().is_empty() {
                b.add(NodeKind::Citation, "r", &cite, iline, &cite, 0.85);
            },
            Event::Start(Tag::Table(_)) => table = Some(TableState { line, ..TableState::default() }),
            Event::End(TagEnd::TableCell) => if let Some(t) = table.as_mut() { let cell = std::mem::take(&mut t.cell); t.row.push(cell.trim().to_string()); },
            Event::End(TagEnd::TableHead) => if let Some(t) = table.as_mut() { t.header = std::mem::take(&mut t.row); },
            Event::End(TagEnd::TableRow) => if let Some(t) = table.as_mut() { let row = std::mem::take(&mut t.row); t.rows.push(row); },
            Event::End(TagEnd::Table) => {
                let TableState { header, rows, line: tline, .. } = table.take().expect("table open");
                let columns: Vec<Column> = header.iter().enumerate().map(|(i, h)| {
                    let (name, unit) = split_unit(h);
                    let numeric = !rows.is_empty() && rows.iter().all(|r| r.get(i).is_some_and(|c| c.parse::<f64>().is_ok()));
                    Column { name, dtype: if numeric { DType::Number } else { DType::Text }, unit }
                }).collect();
                let label = format!("Table ({})", header.join(", "));
                let id = b.add(NodeKind::Dataset, "d", &label, tline, &header.join(" | "), 0.95);
                b.node_mut(&id).dataset = Some(DatasetInfo { columns, rows: rows.len() as u64 });
                b.tables.push(Table { node_id: id, columns: header, rows, header_line: tline as u64 + 1 }); // after the |---| line
            }
            _ => {}
        }
    }
    let graph = ConceptGraph { version: 1, source_id: doc.to_string(), nodes: b.nodes, edges: b.edges, text: Some(b.stats), ocr: false };
    if graph.nodes.is_empty() { b.warnings.push("no headings, equations, tables or figures found".into()); }
    debug_assert!(graph.check().is_empty(), "{:?}", graph.check());
    Ok(Ingested { graph, tables: b.tables, warnings: b.warnings })
}

/// Remove `\begin{..}` / `\end{..}` wrappers (and an `{align}`-style argument) from a maths block.
fn strip_environments(latex: &str) -> String {
    let mut out = String::new();
    let mut rest = latex;
    while let Some(i) = rest.find("\\begin{").or_else(|| rest.find("\\end{")) {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        rest = rest.find('}').map_or("", |j| &rest[j + 1..]);
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::units::Dimension;

    const NOTE: &str = r#"# Projectile motion

A **projectile** moves under gravity alone. Its horizontal speed stays constant.

## Equations

The height follows $y = v_0 t \sin\theta - \frac{1}{2} g t^2$.

$$R = \frac{v_0^2 \sin(2\theta)}{g}$$

Take $g = 9.81$ m/s^2 and $v_0 = 12$ m/s.

| angle (deg) | range (m) |
|---|---|
| 30 | 12.7 |
| 45 | 14.7 |

![Trajectory sketch](traj.png)

## References

- Halliday, Resnick, Walker. Fundamentals of Physics.
"#;

    fn line(n: &Node) -> u32 { match &n.provenance[0].locator { Locator::Heading { line, .. } => *line, _ => 0 } }

    #[test]
    fn physics_note_becomes_a_valid_graph() {
        let out = ingest_markdown("note.md", NOTE).unwrap();
        let g = &out.graph;
        assert!(g.check().is_empty(), "{:?}", g.check());
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);

        let concepts: Vec<&str> = g.of_kind(NodeKind::Concept).map(|n| n.label.as_str()).collect();
        assert_eq!(concepts, ["Projectile motion", "Equations", "References"]);
        let eqs = g.node("c2").unwrap();
        assert!(g.edges.iter().any(|e| e.from == eqs.id && e.to == "c1" && e.kind == EdgeKind::PartOf), "subsections nest");

        assert_eq!(g.of_kind(NodeKind::Entity).map(|n| n.label.as_str()).collect::<Vec<_>>(), ["projectile"]);

        let equations: Vec<&Node> = g.of_kind(NodeKind::Equation).collect();
        assert_eq!(equations.len(), 2);
        assert!(equations.iter().all(|e| e.equation.as_ref().unwrap().ast.is_some()), "both equations parsed");
        assert_eq!((line(equations[0]), line(equations[1])), (7, 9), "provenance lines");

        let var = |s: &str| g.of_kind(NodeKind::Variable).find(|n| n.label == s).unwrap_or_else(|| panic!("no variable {s}")).variable.clone().unwrap();
        assert_eq!(var("g").value, Some(9.81));
        let g_node = g.of_kind(NodeKind::Variable).find(|n| n.label == "g").unwrap();
        assert_eq!(line(g_node), 11, "a variable's first provenance is where its value is stated");
        assert_eq!(var("g").unit, Some(Dimension::Acceleration));
        assert_eq!(var("v_0").value, Some(12.0));
        assert_eq!(var("v_0").unit, Some(Dimension::Speed));
        for s in ["y", "t", "theta", "R"] { var(s); }

        let d = g.of_kind(NodeKind::Dataset).next().unwrap().dataset.clone().unwrap();
        assert_eq!(d.rows, 2);
        assert_eq!(d.columns.iter().map(|c| (c.name.as_str(), c.dtype, c.unit)).collect::<Vec<_>>(),
            [("angle", DType::Number, Some(Dimension::Angle)), ("range", DType::Number, Some(Dimension::Length))]);
        assert_eq!(out.tables[0].rows[1], ["45", "14.7"]);

        assert_eq!(g.of_kind(NodeKind::Figure).next().unwrap().label, "Trajectory sketch");
        let cite = g.of_kind(NodeKind::Citation).next().unwrap();
        assert!(cite.label.starts_with("Halliday"));
        assert!(matches!(&cite.provenance[0].locator, Locator::Heading { path, line: 22 } if path == &["Projectile motion".to_string(), "References".to_string()]),
            "citation provenance: {:?}", cite.provenance[0].locator);
    }

    #[test]
    fn align_blocks_become_one_equation_per_line() {
        let out = ingest_markdown("x.md", "# A\n\n$$\n\\begin{align}\np &= p_1 + p_2 \\\\\n  &= m_1 v_1 + m_2 v_2.\n\\end{align}\n$$\n").unwrap();
        let eqs: Vec<_> = out.graph.of_kind(NodeKind::Equation).filter_map(|n| n.equation.as_ref()?.ast.clone()).collect();
        assert_eq!(eqs.len(), 2, "{:?}", out.graph.of_kind(NodeKind::Equation).map(|n| &n.label).collect::<Vec<_>>());
        assert!(eqs[1].variables().contains("p") && eqs[1].variables().contains("m_1"), "the continuation keeps p: {:?}", eqs[1]);
    }

    #[test]
    fn unparsed_equations_are_kept_with_a_warning() {
        let out = ingest_markdown("x.md", "# A\n\n$$M = \\mathscr{R} x$$\n").unwrap();
        let eq = out.graph.of_kind(NodeKind::Equation).next().unwrap();
        assert!(eq.equation.as_ref().unwrap().ast.is_none());
        assert!(eq.confidence < 0.9);
        assert_eq!(out.warnings.len(), 1);
    }

    #[test]
    fn empty_documents_warn_instead_of_failing() {
        let out = ingest_markdown("empty.md", "just a sentence").unwrap();
        assert!(out.graph.nodes.is_empty());
        assert_eq!(out.warnings.len(), 1);
    }
}
