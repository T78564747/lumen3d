//! Concept Graph, schema v1 (PRD §8.5): what ingestion extracted from a document, every node linked to
//! the passage it came from.

use crate::expr::Equation;
use crate::spec::Provenance;
use crate::units::Dimension;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ConceptGraph {
    pub version: u32,
    pub source_id: String,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Word counts over the whole document, for archetype selection (node text keeps only short summaries).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<TextStats>,
    /// The text came from OCR of a scan: lower trust (PRD-3 §7).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ocr: bool,
}

/// How often each lower-case word and two-word phrase occurs in the document's prose.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct TextStats {
    pub words: u64,
    pub terms: BTreeMap<String, u32>,
}

impl TextStats {
    /// Count the words and adjacent word pairs of `text` (letters and digits; anything else separates).
    pub fn add(&mut self, text: &str) {
        let words: Vec<String> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
        self.words += words.len() as u64;
        for (i, w) in words.iter().enumerate() {
            *self.terms.entry(w.clone()).or_insert(0) += 1;
            if let Some(next) = words.get(i + 1) { *self.terms.entry(format!("{w} {next}")).or_insert(0) += 1; }
        }
    }

    /// Occurrences of a keyword, matched like a substring: "wave" also counts "waves" and "wavelength";
    /// a two-word keyword is looked up among the word pairs.
    pub fn count(&self, keyword: &str) -> u64 {
        let two = keyword.contains(' ');
        self.terms.iter().filter(|(t, _)| t.contains(' ') == two && t.contains(keyword)).map(|(_, n)| *n as u64).sum()
    }
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind { Concept, Entity, Equation, Variable, Dataset, Figure, Citation }

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub kind: NodeKind,
    /// Short name.
    pub label: String,
    /// The extracted passage.
    #[serde(default)] pub text: Option<String>,
    #[serde(default)] pub equation: Option<EquationInfo>,
    #[serde(default)] pub variable: Option<VariableInfo>,
    #[serde(default)] pub dataset: Option<DatasetInfo>,
    /// At least one (checked by `check`).
    pub provenance: Vec<Provenance>,
    /// 0..=1: how sure the extractor is.
    pub confidence: f64,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EquationInfo {
    pub latex: String,
    /// Parsed form; None when the LaTeX is outside the supported subset (`expr` module).
    #[serde(default)] pub ast: Option<Equation>,
    /// Ids of the Variable nodes it uses.
    pub variables: Vec<String>,
    /// When `ast` is None: the symbols read leniently from the LaTeX (`expr::lenient_symbols`), for linking only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<String>,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct VariableInfo {
    pub symbol: String,
    #[serde(default)] pub unit: Option<Dimension>,
    /// Stated value, in SI.
    #[serde(default)] pub value: Option<f64>,
    #[serde(default)] pub range: Option<(f64, f64)>,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DatasetInfo {
    pub columns: Vec<Column>,
    pub rows: u64,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Column {
    pub name: String,
    pub dtype: DType,
    #[serde(default)] pub unit: Option<Dimension>,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
pub enum DType { Number, Text }

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeKind { Defines, DependsOn, Uses, PartOf, Illustrates, Cites, Contradicts }

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub kind: EdgeKind,
    #[serde(default)] pub provenance: Option<Provenance>,
}

impl ConceptGraph {
    pub fn node(&self, id: &str) -> Option<&Node> { self.nodes.iter().find(|n| n.id == id) }
    pub fn of_kind(&self, kind: NodeKind) -> impl Iterator<Item = &Node> { self.nodes.iter().filter(move |n| n.kind == kind) }

    /// Schema rules: version 1, unique ids, >= 1 provenance per node, confidence in 0..=1, edges between
    /// existing nodes, equation variables that exist. Returns every problem found.
    pub fn check(&self) -> Vec<String> {
        let mut errs = Vec::new();
        if self.version != 1 { errs.push(format!("unsupported graph version {}", self.version)); }
        let mut ids = BTreeSet::new();
        for n in &self.nodes {
            if !ids.insert(n.id.as_str()) { errs.push(format!("duplicate node id {:?}", n.id)); }
            if n.provenance.is_empty() { errs.push(format!("node {:?} has no provenance", n.id)); }
            if !(0.0..=1.0).contains(&n.confidence) { errs.push(format!("node {:?} confidence {} outside 0..=1", n.id, n.confidence)); }
        }
        for e in &self.edges {
            for end in [&e.from, &e.to] { if !ids.contains(end.as_str()) { errs.push(format!("edge refers to missing node {end:?}")); } }
        }
        for n in &self.nodes {
            if let Some(eq) = &n.equation {
                for v in &eq.variables { if !ids.contains(v.as_str()) { errs.push(format!("equation {:?} uses missing variable {v:?}", n.id)); } }
            }
        }
        errs
    }
}

/// The published JSON Schema for the Concept Graph.
pub fn json_schema() -> String {
    crate::spec::schema_text(schemars::schema_for!(ConceptGraph))
}
