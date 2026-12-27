//! CSV -> Concept Graph. Provenance unit: row + column (PRD §6.1). One Dataset node, plus a Variable
//! node per numeric column with its unit (from headers like "speed (m/s)") and value range.

use crate::{split_unit, IngestError, Ingested, Table, MAX_DATASET_ROWS};
use lumen_core::graph::*;
use lumen_core::spec::{Locator, Provenance};

/// Cells that mean "no value" in published data (GISTEMP uses `***`).
const MISSING: &[&str] = &["", "***", "****", "NA", "N/A", "n/a", "NaN", "nan", "null", "-", "--", "..."];

/// The header line: skip `#` comments and any title lines before it. The header is the first line with as
/// many fields as most of the lines that follow (so a one-field title such as "Land-Ocean: Global Means"
/// is passed over). Returns the 0-based line index.
fn header_index(text: &str) -> usize {
    let fields = |l: &str| csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(l.as_bytes()).records().next().and_then(Result::ok).map_or(0, |r| r.len());
    let lines: Vec<(usize, usize)> = text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#')).take(60).map(|(i, l)| (i, fields(l))).collect();
    let mut counts = std::collections::BTreeMap::new();
    for (_, n) in &lines { *counts.entry(*n).or_insert(0) += 1; }
    let modal = counts.iter().max_by_key(|(n, c)| (**c, **n)).map_or(0, |(n, _)| *n);
    lines.iter().find(|(_, n)| *n == modal).map_or(0, |(i, _)| *i)
}

pub fn ingest_csv(doc: &str, text: &str) -> Result<Ingested, IngestError> {
    let start = header_index(text);
    let body = text.lines().skip(start).collect::<Vec<_>>().join("\n");
    let mut reader = csv::ReaderBuilder::new().flexible(false).trim(csv::Trim::All).comment(Some(b'#')).from_reader(body.as_bytes());
    let header: Vec<String> = reader.headers().map_err(|e| IngestError::Unreadable(format!("{doc}: {e}")))?.iter().map(str::to_string).collect();
    if header.is_empty() { return Err(IngestError::Unreadable(format!("{doc}: no header row"))); }
    let mut rows = Vec::new();
    for (i, rec) in reader.records().enumerate() {
        if i >= MAX_DATASET_ROWS { return Err(IngestError::LimitExceeded(format!("{doc} has more than {MAX_DATASET_ROWS} rows"))); }
        let rec = rec.map_err(|e| IngestError::Unreadable(format!("{doc}: {e}")))?;
        rows.push(rec.iter().map(str::to_string).collect::<Vec<_>>());
    }
    let prov = |row: u64, col: &str, quote: &str| Provenance { doc: doc.to_string(), locator: Locator::Row { row, col: col.to_string() }, quote: quote.to_string() };

    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut columns = Vec::new();
    let mut warnings = Vec::new();
    if start > 0 { warnings.push(format!("header found on line {}; the {start} comment or title line(s) before it were skipped", start + 1)); }
    for (i, h) in header.iter().enumerate() {
        let (name, unit) = split_unit(h);
        let present = |c: &&String| !MISSING.contains(&c.as_str());
        let values: Vec<f64> = rows.iter().filter_map(|r| r.get(i)).filter(present).filter_map(|c| c.parse().ok()).collect();
        let filled = rows.iter().filter(|r| r.get(i).is_some_and(|c| present(&c))).count();
        let numeric = filled > 0 && values.len() == filled;
        if filled > 0 && !numeric && !values.is_empty() { warnings.push(format!("column {name:?} mixes numbers and text; treated as text")); }
        columns.push(Column { name: name.clone(), dtype: if numeric { DType::Number } else { DType::Text }, unit });
        if numeric {
            let (lo, hi) = values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
            let id = format!("v{}", i + 1);
            nodes.push(Node { id: id.clone(), kind: NodeKind::Variable, label: name.clone(), text: None, equation: None, dataset: None,
                variable: Some(VariableInfo { symbol: name.clone(), unit, value: None, range: Some((lo, hi)) }),
                provenance: vec![prov(1, &name, h)], confidence: 0.9 });
            edges.push(Edge { from: id, to: "d1".into(), kind: EdgeKind::PartOf, provenance: None });
        }
    }
    nodes.insert(0, Node { id: "d1".into(), kind: NodeKind::Dataset, label: doc.to_string(), text: None, equation: None, variable: None,
        dataset: Some(DatasetInfo { columns, rows: rows.len() as u64 }), provenance: vec![prov(1, "", &header.join(","))], confidence: 1.0 });
    let graph = ConceptGraph { version: 1, source_id: doc.to_string(), nodes, edges, text: None, ocr: false };
    debug_assert!(graph.check().is_empty());
    Ok(Ingested { graph, tables: vec![Table { node_id: "d1".into(), columns: header, rows, header_line: start as u64 + 1 }], warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::units::Dimension;

    #[test]
    fn columns_get_types_units_and_ranges() {
        let csv = "time (s), height [m], label\n0, 0.0, start\n0.5, 4.8, rising\n1.0, 7.1, top\n";
        let out = ingest_csv("flight.csv", csv).unwrap();
        assert!(out.graph.check().is_empty());
        let d = out.graph.node("d1").unwrap().dataset.clone().unwrap();
        assert_eq!(d.rows, 3);
        assert_eq!(d.columns.iter().map(|c| (c.name.as_str(), c.dtype, c.unit)).collect::<Vec<_>>(),
            [("time", DType::Number, Some(Dimension::Time)), ("height", DType::Number, Some(Dimension::Length)), ("label", DType::Text, None)]);
        let h = out.graph.of_kind(NodeKind::Variable).find(|n| n.label == "height").unwrap();
        assert_eq!(h.variable.as_ref().unwrap().range, Some((0.0, 7.1)));
        assert!(matches!(&h.provenance[0].locator, Locator::Row { row: 1, col } if col == "height"));
        assert_eq!(out.tables[0].rows.len(), 3);
    }

    /// Published data: NOAA puts `#` notes first, NASA GISTEMP a title line, and missing values are `***`.
    #[test]
    fn comment_and_title_lines_are_skipped_and_stars_mean_missing() {
        let noaa = "# USE OF NOAA GML DATA\n#\n# See the website, x, y\nyear,month,average\n1958,3,315.7\n1958,4,317.4\n";
        let out = ingest_csv("co2.csv", noaa).unwrap();
        assert_eq!(out.tables[0].columns, ["year", "month", "average"]);
        assert_eq!(out.tables[0].header_line, 4);
        let gis = "Land-Ocean: Global Means\nYear,Jan,Feb\n1880,-.19,-.25\n2026,1.10,***\n";
        let out = ingest_csv("gis.csv", gis).unwrap();
        let d = out.graph.node("d1").unwrap().dataset.clone().unwrap();
        assert_eq!(d.rows, 2);
        assert!(d.columns.iter().all(|c| c.dtype == DType::Number), "*** is missing, not text: {:?}", d.columns);
        assert_eq!(out.tables[0].header_line, 2);
        assert!(out.warnings[0].contains("line 2"), "{:?}", out.warnings);
    }

    #[test]
    fn ragged_rows_are_an_error_and_mixed_columns_warn() {
        assert!(matches!(ingest_csv("bad.csv", "a,b\n1,2\n3\n"), Err(IngestError::Unreadable(_))));
        let out = ingest_csv("mixed.csv", "x\n1\nhello\n").unwrap();
        assert_eq!(out.warnings.len(), 1);
    }
}
