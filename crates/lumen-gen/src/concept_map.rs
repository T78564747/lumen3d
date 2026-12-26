//! Concept Map 3D (PRD §6.2.2): the universal fallback. Every Concept Graph node becomes a map node whose
//! trust label carries its provenance, so "Why?" on any node shows the passage it came from.

use lumen_core::graph::ConceptGraph;
use lumen_core::spec::*;
use std::collections::BTreeMap;

fn short(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= 48 { s.to_string() } else { s.chars().take(45).collect::<String>() + "..." }
}

pub fn concept_map(g: &ConceptGraph) -> Session {
    let mut nodes: Vec<GraphNode> = g.nodes.iter().map(|n| GraphNode { id: n.id.clone(), label: short(&n.label), kind: Some(format!("{:?}", n.kind)) }).collect();
    let mut labels: BTreeMap<String, Label> = g.nodes.iter().map(|n| (n.id.clone(), Label { trust: Trust::Sourced, provenance: n.provenance.clone() })).collect();
    if nodes.is_empty() {
        // Nothing was extracted: one node for the document itself, so the session still opens.
        nodes.push(GraphNode { id: "document".into(), label: short(&g.source_id), kind: Some("Document".into()) });
        labels.insert("document".into(), Label { trust: Trust::Sourced, provenance: vec![Provenance { doc: g.source_id.clone(), locator: Locator::Line { file: g.source_id.clone(), line: 1 }, quote: String::new() }] });
    }
    let edges = g.edges.iter().map(|e| GraphEdge { from: e.from.clone(), to: e.to.clone(), label: Some(format!("{:?}", e.kind)) }).collect();
    let title = g.of_kind(lumen_core::graph::NodeKind::Concept).next().map(|c| c.label.clone()).unwrap_or_else(|| g.source_id.clone());
    let n = nodes.len();
    Session {
        version: 1, seed: 1, title, archetype: "concept_map".into(), level: Level::Intro,
        source: g.nodes.first().and_then(|n| n.provenance.first().cloned()).into_iter().collect(),
        physics: Physics::default(),
        entities: vec![Entity::Graph { id: "map".into(), nodes, edges }],
        rules: Vec::new(), params: Vec::new(), bindings: BTreeMap::new(), interactions: vec![Interaction::Orbit],
        steps: vec![Step {
            text: format!("No simulation template matched {}, so this is a map of its {n} ideas. Click a node to see where it came from.", g.source_id),
            highlight: None, set_params: BTreeMap::new(), camera: Some(CameraSpec { target: [0.0, 0.0, 0.0], yaw_deg: 20.0, pitch_deg: 20.0, distance: 18.0 }), wait_for: None,
        }],
        quizzes: Vec::new(), labels,
    }
}
