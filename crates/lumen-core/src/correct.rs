//! Corrections to an extracted Concept Graph (PRD-2 §6.1 correction UI): a user's fixes to equations,
//! variables, units and source links. They are kept next to the source document and applied after every
//! extraction, so re-ingesting the document keeps them.

use crate::graph::ConceptGraph;
use crate::spec::Locator;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Correction {
    /// The node's id in the extracted graph.
    pub node: String,
    /// The node's label as extracted. If the document changed and the node no longer matches, the correction
    /// is skipped (and reported) rather than applied to the wrong concept.
    pub was: String,
    pub fix: Fix,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum Fix {
    /// An equation's LaTeX.
    Equation(String),
    /// A variable: only the fields given change. `unit` as written (e.g. "m/s"); `value` in that unit, or in SI
    /// when no unit is given.
    Variable { #[serde(default)] symbol: Option<String>, #[serde(default)] unit: Option<String>, #[serde(default)] value: Option<f64> },
    /// One source link: its quote, and its location when given.
    Source { index: usize, quote: String, #[serde(default)] locator: Option<Locator> },
    /// The node was extracted by mistake.
    Remove,
}

/// Apply `corrections` in order. Returns a note for each one that could not be applied.
pub fn apply(g: &mut ConceptGraph, corrections: &[Correction]) -> Vec<String> {
    let mut notes = Vec::new();
    for c in corrections {
        let Some(i) = g.nodes.iter().position(|n| n.id == c.node) else { notes.push(format!("correction for {}: no such node (the document changed?)", c.node)); continue };
        if g.nodes[i].label != c.was { notes.push(format!("correction for {}: the node is now {:?}, not {:?} (the document changed?)", c.node, g.nodes[i].label, c.was)); continue; }
        if let Err(e) = fix(g, i, &c.fix) { notes.push(format!("correction for {}: {e}", c.node)); }
    }
    notes
}

fn fix(g: &mut ConceptGraph, i: usize, f: &Fix) -> Result<(), String> {
    let n = &mut g.nodes[i];
    match f {
        Fix::Equation(latex) => {
            let eq = n.equation.as_mut().ok_or("not an equation")?;
            eq.latex = latex.clone();
            eq.ast = crate::expr::parse(latex).ok();
        }
        Fix::Variable { symbol, unit, value } => {
            let v = n.variable.as_mut().ok_or("not a variable")?;
            if let Some(s) = symbol { v.symbol = s.clone(); }
            let scale = match unit {
                Some(u) => { let (dim, scale) = crate::units::parse(u).ok_or_else(|| format!("unknown unit {u:?}"))?; v.unit = Some(dim); scale }
                None => 1.0,
            };
            if let Some(x) = value { v.value = Some(x * scale); }
        }
        Fix::Source { index, quote, locator } => {
            let p = n.provenance.get_mut(*index).ok_or_else(|| format!("no source link {index}"))?;
            p.quote = quote.clone();
            if let Some(l) = locator { p.locator = l.clone(); }
        }
        Fix::Remove => {
            let id = g.nodes.remove(i).id;
            g.edges.retain(|e| e.from != id && e.to != id);
            for n in &mut g.nodes { if let Some(eq) = &mut n.equation { eq.variables.retain(|v| *v != id); } }
            return Ok(());
        }
    }
    n.confidence = 1.0; // checked by a person
    Ok(())
}
