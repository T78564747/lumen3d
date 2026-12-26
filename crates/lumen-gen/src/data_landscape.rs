//! Data landscapes & equation surfaces (PRD §6.2.3): a dataset with three or more numeric columns becomes a
//! 3D scatter (the Spec references the file; the viewer loads it), and an equation z = f(x, y) becomes a
//! surface. Every column and the equation keep their provenance as Sourced trust labels.

use lumen_core::expr::Expr;
use lumen_core::graph::{ConceptGraph, DType, NodeKind};
use lumen_core::spec::*;
use std::collections::{BTreeMap, BTreeSet};

/// An equation of the form z = f(x, y), as LaTeX, with its node.
fn surface_equation(g: &ConceptGraph) -> Option<&lumen_core::graph::Node> {
    g.of_kind(NodeKind::Equation).find(|n| {
        let Some(ast) = n.equation.as_ref().and_then(|e| e.ast.as_ref()) else { return false };
        let (Expr::Var(_), Some(rhs)) = (&ast.lhs, &ast.rhs) else { return false };
        let mut vars = BTreeSet::new();
        rhs.variables(&mut vars);
        vars.contains("x") && vars.contains("y") && vars.iter().all(|v| v == "x" || v == "y")
    })
}

pub fn data_landscape(g: &ConceptGraph) -> Session {
    let title = g.of_kind(NodeKind::Concept).next().map(|c| c.label.clone()).unwrap_or_else(|| g.source_id.clone());
    let mut labels = BTreeMap::new();
    let (entity, text, camera) = match g.of_kind(NodeKind::Dataset).find(|d| d.dataset.as_ref().is_some_and(|d| d.columns.iter().filter(|c| c.dtype == DType::Number).count() >= 3)) {
        Some(d) => {
            let info = d.dataset.as_ref().expect("filtered");
            let numeric: Vec<&str> = info.columns.iter().filter(|c| c.dtype == DType::Number).map(|c| c.name.as_str()).collect();
            labels.insert("data".to_string(), Label { trust: Trust::Sourced, provenance: d.provenance.clone() });
            let colour = numeric.get(3).map(|c| format!(", coloured by {c}")).unwrap_or_default();
            (Entity::Surface { id: "data".into(), source: SurfaceSource::Dataset(g.source_id.clone()) },
             format!("{} rows from {}: {} across, {} up, {} deep{colour}. Hover a point to see its row.", info.rows, g.source_id, numeric[0], numeric[1], numeric[2]),
             CameraSpec { target: [0.0, 0.0, 0.0], yaw_deg: 35.0, pitch_deg: 25.0, distance: 16.0 })
        }
        None => {
            let eq = surface_equation(g).expect("data_landscape is only generated for a dataset or a z = f(x, y) equation");
            let latex = eq.equation.as_ref().expect("equation node").latex.clone();
            labels.insert("surface".to_string(), Label { trust: Trust::Sourced, provenance: eq.provenance.clone() });
            (Entity::Surface { id: "surface".into(), source: SurfaceSource::Expr(latex.clone()) },
             format!("The surface ${latex}$ over x, y in [-2, 2]. Colour shows height."),
             CameraSpec { target: [0.0, 0.0, 0.0], yaw_deg: 40.0, pitch_deg: 30.0, distance: 14.0 })
        }
    };
    Session {
        version: 1, seed: 1, title, archetype: "data_landscape".into(), level: Level::Intro,
        source: g.nodes.first().and_then(|n| n.provenance.first().cloned()).into_iter().collect(), physics: Physics::default(),
        entities: vec![entity], rules: Vec::new(), params: Vec::new(), bindings: BTreeMap::new(), interactions: vec![Interaction::Orbit],
        steps: vec![Step { text, highlight: None, set_params: BTreeMap::new(), camera: Some(camera), wait_for: None }], quizzes: Vec::new(), labels,
    }
}

/// True when the graph has what a data landscape needs.
pub fn can_build(g: &ConceptGraph) -> bool {
    g.of_kind(NodeKind::Dataset).any(|d| d.dataset.as_ref().is_some_and(|d| d.columns.iter().filter(|c| c.dtype == DType::Number).count() >= 3)) || surface_equation(g).is_some()
}
