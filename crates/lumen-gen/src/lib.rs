//! lumen-gen (PRD §6.2): Concept Graph -> Session Spec, without an LLM.
//!
//! The Archetype Selector scores every archetype's match manifest (`templates/<archetype>/manifest.ron`)
//! against the graph: equations 0.5, units 0.25, data shape 0.15, keywords 0.10 (PRD starting values,
//! to be tuned on the eval corpus). Score >= 0.6 picks the archetype, 0.35-0.6 offers the top three,
//! below that the Concept Map fallback. The Spec Builder then fills that archetype's template.
//! Builders: mechanics, waves & optics, data landscapes & equation surfaces, and the Concept Map fallback.

mod concept_map;
mod data_landscape;
mod domains;
mod equation;
pub use equation::runnable;
mod mechanics;
mod quiz;
mod waves;

use lumen_core::expr::Expr;
use lumen_core::graph::{ConceptGraph, DType, NodeKind};
use lumen_core::spec::{Param, Session};
use lumen_core::units::Dimension;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub use concept_map::concept_map;
pub use data_landscape::data_landscape;
pub use mechanics::mechanics;
pub use waves::waves;

/// PRD §6.2.2 weights and thresholds (starting values).
/// Equations, units, data shape, keywords. Tuned on the eval corpus's Markdown documents (PRD §6.2.2, §10.3);
/// the PDFs and CSVs were held out. Units are weak evidence (Length and Time belong to every archetype).
pub const WEIGHTS: (f64, f64, f64, f64) = (0.45, 0.10, 0.15, 0.30);
/// Keyword density (weighted mentions per 1000 words) that counts as full keyword evidence.
pub const KEYWORD_FULL_DENSITY: f64 = 15.0;
/// Share of a document's parsed equations that must match an archetype for full equation evidence (at least 2).
pub const EQUATION_SHARE: f64 = 0.2;
pub const CHOOSE_AT: f64 = 0.6;
/// Tuned on the corpus's Markdown documents: Concept Map documents scored at most 0.17, the others at least 0.21.
pub const OFFER_AT: f64 = 0.20;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub archetype: String,
    pub title: String,
    /// Symbol sets an equation must use (subscripts ignored).
    pub equations: Vec<Vec<String>>,
    pub units: Vec<Dimension>,
    pub keywords: BTreeMap<String, f64>,
    #[serde(default)]
    pub min_numeric_columns: Option<usize>,
}

/// The compiled-in v1 manifests (PRD §8.3: v1 archetypes are compiled in).
pub fn manifests() -> Vec<Manifest> {
    [include_str!("../../../templates/mechanics/manifest.ron"), include_str!("../../../templates/waves/manifest.ron"),
     include_str!("../../../templates/data_landscape/manifest.ron"), include_str!("../../../templates/electromagnetism/manifest.ron"),
     include_str!("../../../templates/thermodynamics/manifest.ron"), include_str!("../../../templates/circuits/manifest.ron"),
     include_str!("../../../templates/kinetics/manifest.ron"), include_str!("../../../templates/quantum/manifest.ron")]
        .iter().map(|t| ron::from_str(t).expect("built-in manifests parse")).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion { pub archetype: String, pub score: f64, pub reasons: Vec<String> }

#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Chosen(Suggestion),
    /// Ask the user (or agent) to pick one of these.
    Offer(Vec<Suggestion>),
    ConceptMap,
}

/// `v_0` -> `v`, `E_{k}` -> `E`.
fn stem(symbol: &str) -> &str { symbol.split('_').next().unwrap_or(symbol) }

fn symbols(e: &Expr, out: &mut BTreeSet<String>) {
    match e {
        Expr::Num(_) => {}
        Expr::Var(v) => { out.insert(stem(v).to_string()); }
        Expr::Neg(a) => symbols(a, out),
        Expr::Func(f, a) => { out.insert(f.clone()); symbols(a, out); }
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => { symbols(a, out); symbols(b, out); }
    }
}

/// Stemmed symbols and function names of each parsed equation, with its LaTeX. The selector and builders use only
/// parsed equations: a garbled equation's bag of letters would match structural signatures by accident.
pub(crate) fn equation_symbols(g: &ConceptGraph) -> Vec<(String, BTreeSet<String>)> { symbols_of(g, false) }

/// Also unparsed equations, by their leniently read symbols: what extraction found (the eval measures this).
#[cfg(test)]
pub(crate) fn extracted_equation_symbols(g: &ConceptGraph) -> Vec<(String, BTreeSet<String>)> { symbols_of(g, true) }

fn symbols_of(g: &ConceptGraph, lenient: bool) -> Vec<(String, BTreeSet<String>)> {
    g.of_kind(NodeKind::Equation).filter_map(|n| {
        let info = n.equation.as_ref()?;
        let Some(ast) = info.ast.as_ref() else {
            return (lenient && !info.symbols.is_empty()).then(|| (info.latex.clone(), info.symbols.iter().map(|v| stem(v).to_string()).collect()));
        };
        let mut s = BTreeSet::new();
        symbols(&ast.lhs, &mut s);
        if let Some(r) = &ast.rhs { symbols(r, &mut s); }
        for a in &ast.also { symbols(a, &mut s); }
        Some((info.latex.clone(), s))
    }).collect()
}

/// All text in the graph, lower-cased, for keyword matching.
pub(crate) fn corpus(g: &ConceptGraph) -> String {
    g.nodes.iter().flat_map(|n| [Some(n.label.as_str()), n.text.as_deref()]).flatten().collect::<Vec<_>>().join(" ").to_lowercase()
}

pub fn score(g: &ConceptGraph, m: &Manifest) -> Suggestion {
    let mut reasons = Vec::new();
    let eqs = equation_symbols(g);
    let fits = |m: &Manifest, s: &BTreeSet<String>| m.equations.iter().any(|sig| sig.iter().all(|x| s.contains(x)));
    let all = manifests();
    // An equation that fits several archetypes' signatures is shared between them.
    let mut credit = 0.0;
    let matched: Vec<&String> = eqs.iter().filter(|(_, s)| fits(m, s)).map(|(l, s)| { credit += 1.0 / all.iter().filter(|o| fits(o, s)).count().max(1) as f64; l }).collect();
    let eq = (credit / (EQUATION_SHARE * eqs.len() as f64).max(2.0)).min(1.0);
    if !matched.is_empty() { reasons.push(format!("{} equation(s) match {} signatures: {}", matched.len(), m.archetype, matched.iter().map(|l| format!("${l}$")).collect::<Vec<_>>().join(", "))); }

    let dims: BTreeSet<String> = g.nodes.iter().flat_map(|n| {
        let v = n.variable.as_ref().and_then(|v| v.unit);
        let c = n.dataset.iter().flat_map(|d| d.columns.iter().filter_map(|c| c.unit)).collect::<Vec<_>>();
        v.into_iter().chain(c)
    }).filter(|d| m.units.contains(d)).map(|d| format!("{d:?}")).collect();
    let units = (dims.len() as f64 / 3.0).min(1.0);
    if !dims.is_empty() { reasons.push(format!("units: {}", dims.iter().cloned().collect::<Vec<_>>().join(", "))); }

    let data = match m.min_numeric_columns {
        Some(n) if g.of_kind(NodeKind::Dataset).any(|d| d.dataset.as_ref().is_some_and(|d| d.columns.iter().filter(|c| c.dtype == DType::Number).count() >= n)) => {
            reasons.push(format!("a dataset with at least {n} numeric columns"));
            1.0
        }
        _ => 0.0,
    };
    // A bare table has no equations to match, so its column structure stands in for the signature (PRD §6.2.2).
    let eq = if data == 1.0 && eqs.is_empty() { reasons.push("no equations: the table's columns are the structure".into()); 1.0 } else { eq };

    // Density, not presence: a passing mention in a long article is weak evidence. Counted over the whole
    // document when ingest recorded its words; otherwise over the graph's own text.
    let text = corpus(g);
    let stats = g.text.as_ref().filter(|t| t.words > 0);
    let count = |k: &str| stats.map_or_else(|| text.matches(k).count() as u64, |t| t.count(k));
    let words = stats.map_or_else(|| text.split_whitespace().count() as u64, |t| t.words);
    let found: Vec<(&String, &f64)> = m.keywords.iter().filter(|(k, _)| count(k) > 0).collect();
    let density = found.iter().map(|(k, w)| **w * count(k) as f64).sum::<f64>() / ((words as f64).max(200.0) / 1000.0);
    let kw = (density / KEYWORD_FULL_DENSITY).min(1.0);
    if !found.is_empty() { reasons.push(format!("keywords: {}", found.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join(", "))); }

    let (we, wu, wd, wk) = WEIGHTS;
    Suggestion { archetype: m.archetype.clone(), score: we * eq + wu * units + wd * data + wk * kw, reasons }
}

/// Every archetype's score, best first (PRD `suggest_archetypes`).
pub fn suggest(g: &ConceptGraph) -> Vec<Suggestion> {
    let mut s: Vec<Suggestion> = manifests().iter().map(|m| score(g, m)).collect();
    s.sort_by(|a, b| b.score.total_cmp(&a.score));
    s
}

pub fn select(g: &ConceptGraph) -> Choice {
    let s = suggest(g);
    match s.first() {
        Some(top) if top.score >= CHOOSE_AT => Choice::Chosen(top.clone()),
        Some(top) if top.score >= OFFER_AT => Choice::Offer(s.into_iter().filter(|x| x.score > 0.0).take(3).collect()),
        _ => Choice::ConceptMap,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum GenError {
    /// The archetype is recognised but its Spec Builder is not written yet.
    NotImplemented(String),
    /// The generated Spec failed validation (a builder bug).
    Invalid(Vec<String>),
}

impl std::fmt::Display for GenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GenError::NotImplemented(a) => write!(f, "the {a} archetype cannot be generated yet"),
            GenError::Invalid(e) => write!(f, "generated Spec is invalid: {}", e.join("; ")),
        }
    }
}

/// Build the Spec for an archetype, and check it with the Validator.
pub fn generate(g: &ConceptGraph, archetype: &str) -> Result<Session, GenError> {
    let mut spec = match archetype {
        "mechanics" => mechanics(g),
        "concept_map" => concept_map(g),
        "waves" => waves(g),
        "data_landscape" if data_landscape::can_build(g) => data_landscape(g),
        "electromagnetism" => domains::electromagnetism(g),
        "thermodynamics" => domains::thermodynamics(g),
        "circuits" => domains::circuits(g),
        "kinetics" => domains::kinetics(g),
        "quantum" => domains::quantum(g),
        "equation" => equation::equation_spec(g).ok_or_else(|| GenError::Invalid(vec!["the document has no differential equation that can run".into()]))?,
        other => return Err(GenError::NotImplemented(other.to_string())),
    };
    fit_slider_ranges(&mut spec);
    if spec.quizzes.is_empty() { spec.quizzes = quiz::for_spec(&spec); }
    // Values read from a scan carry the lower OCR label, not Sourced (PRD-3 §7).
    if g.ocr { for l in spec.labels.values_mut() { if l.trust == lumen_core::spec::Trust::Sourced { l.trust = lumen_core::spec::Trust::Ocr; } } }
    let v = lumen_core::validate(&spec);
    if !v.is_ok() { return Err(GenError::Invalid(v.errors.iter().map(|i| format!("{}: {}", i.path, i.message)).collect())); }
    Ok(spec)
}

/// A value taken from the document may lie outside a template's slider range (a stated v0 = 0, an index of 4):
/// the range grows to include it rather than the value being dropped.
fn fit_slider_ranges(spec: &mut Session) {
    for p in &mut spec.params {
        if let Param::Slider { range: (lo, hi), default, .. } = p && default.is_finite() {
            *lo = lo.min(*default);
            *hi = hi.max(*default);
        }
    }
}

/// Select, then generate. With an Offer, the top suggestion is used. If that archetype's Spec still fails
/// validation, the Concept Map is generated instead: a document never ends in an error (PRD §15.1).
pub fn generate_auto(g: &ConceptGraph) -> Result<(Session, Choice), GenError> {
    let choice = select(g);
    let archetype = match &choice {
        Choice::Chosen(s) => s.archetype.clone(),
        Choice::Offer(list) => list[0].archetype.clone(),
        Choice::ConceptMap => "concept_map".to_string(),
    };
    // PRD-3 §7: rather than a Concept Map, a document's differential equation runs directly.
    if archetype == "concept_map" && runnable(g) && let Ok(spec) = generate(g, "equation") {
        return Ok((spec, Choice::Chosen(Suggestion { archetype: "equation".into(), score: 0.0, reasons: vec!["the document has a differential equation that runs directly".into()] })));
    }
    generate_or_map(g, &archetype, choice)
}

/// Generate `archetype`; if its builder cannot make a scene from this document (invalid, or e.g. a data landscape with
/// no dataset), a Concept Map instead: a document never ends in an error (PRD §15.1).
fn generate_or_map(g: &ConceptGraph, archetype: &str, choice: Choice) -> Result<(Session, Choice), GenError> {
    match generate(g, archetype) {
        Ok(spec) => Ok((spec, choice)),
        Err(_) if archetype != "concept_map" => Ok((generate(g, "concept_map")?, Choice::ConceptMap)),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod corpus_eval;
