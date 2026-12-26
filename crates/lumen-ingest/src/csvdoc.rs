//! CSV -> Concept Graph. Provenance unit: row + column (PRD §6.1). One Dataset node, plus a Variable
//! node per numeric column with its unit (from headers like "speed (m/s)") and value range.

use crate::{split_unit, IngestError, Ingested, Table, MAX_DATASET_ROWS};
use lumen_core::graph::*;
use lumen_core::spec::{Locator, Provenance};

pub fn ingest_csv(doc: &str, text: &str) -> Result<Ingested, IngestError> {
    let mut reader = csv::ReaderBuilder::new().flexible(false).trim(csv::Trim::All).from_reader(text.as_bytes());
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
    for (i, h) in header.iter().enumerate() {
        let (name, unit) = split_unit(h);
        let values: Vec<f64> = rows.iter().filter_map(|r| r.get(i)).filter(|c| !c.is_empty()).filter_map(|c| c.parse().ok()).collect();
        let filled = rows.iter().filter(|r| r.get(i).is_some_and(|c| !c.is_empty())).count();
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
    let graph = ConceptGraph { version: 1, source_id: doc.to_string(), nodes, edges };
    debug_assert!(graph.check().is_empty());
    Ok(Ingested { graph, tables: vec![Table { node_id: "d1".into(), columns: header, rows }], warnings })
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

    #[test]
    fn ragged_rows_are_an_error_and_mixed_columns_warn() {
        assert!(matches!(ingest_csv("bad.csv", "a,b\n1,2\n3\n"), Err(IngestError::Unreadable(_))));
        let out = ingest_csv("mixed.csv", "x\n1\nhello\n").unwrap();
        assert_eq!(out.warnings.len(), 1);
    }
}
