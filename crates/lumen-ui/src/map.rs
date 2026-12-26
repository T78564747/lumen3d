//! Concept Map 3D layout (PRD §6.2.2): the Spec's Graph entities placed by a force-directed layout
//! (Fruchterman & Reingold, 1991) in 3D, seeded by the Spec's seed so the same Spec always gives the
//! same picture (PRD §6.2.5).

use eframe::egui::Color32;
use lumen_core::spec::{Entity, Session};
use lumen_sim::{Rng, Vec3};

pub struct MapNode { pub id: String, pub label: String, pub kind: String, pub pos: Vec3, /** Number of links. */ pub degree: usize }

#[derive(Default)]
pub struct Map { pub nodes: Vec<MapNode>, pub edges: Vec<(usize, usize)>, /** Layout radius, m. */ pub radius: f64 }

/// Layout radius for a small map, in metres; larger maps grow so node density stays about the same.
pub const RADIUS: f64 = 6.0;

pub fn radius_for(n: usize) -> f64 { RADIUS * (n as f64 / 40.0).cbrt().max(1.0) }

/// Okabe-Ito colours (PRD §6.6 colour-blind-safe default). Checked by simulating deuteranopia and protanopia
/// (Machado et al. 2009, full severity): the closest pair stays at CIE76 ΔE ≥ 17.9 in normal and both simulated
/// views (the earlier palette dropped to 5.9). Citation grey was chosen to maximise that worst case.
pub fn color(kind: &str) -> Color32 {
    match kind {
        "Concept" => Color32::from_rgb(0, 114, 178),
        "Equation" => Color32::from_rgb(230, 159, 0),
        "Variable" => Color32::from_rgb(0, 158, 115),
        "Entity" => Color32::from_rgb(204, 121, 167),
        "Dataset" => Color32::from_rgb(86, 180, 233),
        "Figure" => Color32::from_rgb(213, 94, 0),
        "Citation" => Color32::from_gray(245),
        _ => Color32::from_gray(170),
    }
}

pub fn layout(spec: &Session) -> Map {
    let mut map = Map::default();
    for e in &spec.entities {
        let Entity::Graph { nodes, edges, .. } = e else { continue };
        let base = map.nodes.len();
        for n in nodes {
            map.nodes.push(MapNode { id: n.id.clone(), label: n.label.clone(), kind: n.kind.clone().unwrap_or_default(), pos: Vec3::ZERO, degree: 0 });
        }
        for ed in edges {
            let find = |id: &str| nodes.iter().position(|n| n.id == id).map(|i| base + i);
            if let (Some(a), Some(b)) = (find(&ed.from), find(&ed.to)) { map.edges.push((a, b)); }
        }
    }
    for &(a, b) in &map.edges { map.nodes[a].degree += 1; map.nodes[b].degree += 1; }
    let n = map.nodes.len();
    map.radius = radius_for(n);
    if n == 0 { return map; }
    const RADIUS: f64 = 6.0; // the force model works at this scale; the result is rescaled to map.radius
    let mut rng = Rng::new(spec.seed);
    let mut p: Vec<Vec3> = (0..n).map(|_| Vec3::new(rng.uniform() - 0.5, rng.uniform() - 0.5, rng.uniform() - 0.5) * (2.0 * RADIUS)).collect();
    // Ideal edge length for n nodes filling a cube of side 2 R.
    let k = 2.0 * RADIUS / (n as f64).cbrt();
    let iterations = if n > 300 { 120 } else { 300 };
    let mut temperature = RADIUS / 3.0;
    for _ in 0..iterations {
        let mut disp = vec![Vec3::ZERO; n];
        for i in 0..n {
            for j in i + 1..n {
                let d = p[i] - p[j];
                let dist = d.length().max(0.01);
                let push = d * (k * k / (dist * dist)); // repulsion k^2 / dist, along d / dist
                disp[i] = disp[i] + push;
                disp[j] = disp[j] - push;
            }
        }
        for &(a, b) in &map.edges {
            let d = p[a] - p[b];
            let pull = d * (d.length() / k); // attraction dist^2 / k, along d / dist
            disp[a] = disp[a] - pull;
            disp[b] = disp[b] + pull;
        }
        for i in 0..n {
            disp[i] = disp[i] - p[i] * 0.05; // a weak pull to the centre keeps separate clusters close
            let len = disp[i].length();
            if len > 1e-12 { p[i] = p[i] + disp[i] * (len.min(temperature) / len); }
        }
        temperature = (temperature * 0.98).max(0.01);
    }
    let centre = p.iter().fold(Vec3::ZERO, |s, v| s + *v) * (1.0 / n as f64);
    let extent = p.iter().map(|v| (*v - centre).length()).fold(0.0, f64::max).max(1e-9);
    let scale = if n == 1 { 0.0 } else { map.radius / extent };
    for (node, v) in map.nodes.iter_mut().zip(p) { node.pos = (v - centre) * scale; }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::spec::{GraphEdge, GraphNode, Level, Physics};
    use std::collections::BTreeMap;

    fn spec(seed: u64) -> Session {
        // Two triangles joined by one edge.
        let nodes = (0..6).map(|i| GraphNode { id: format!("n{i}"), label: format!("N{i}"), kind: Some("Concept".into()) }).collect();
        let e = |a: usize, b: usize| GraphEdge { from: format!("n{a}"), to: format!("n{b}"), label: None };
        let edges = vec![e(0, 1), e(1, 2), e(2, 0), e(3, 4), e(4, 5), e(5, 3), e(2, 3)];
        Session { version: 1, seed, title: "t".into(), archetype: "concept_map".into(), level: Level::Intro, source: vec![], physics: Physics::default(),
            entities: vec![Entity::Graph { id: "g".into(), nodes, edges }], rules: vec![], params: vec![], bindings: BTreeMap::new(),
            interactions: vec![], steps: vec![], quizzes: vec![], labels: BTreeMap::new() }
    }

    #[test]
    fn layout_is_deterministic_and_keeps_linked_nodes_close() {
        let (a, b) = (layout(&spec(3)), layout(&spec(3)));
        assert!(a.nodes.iter().zip(&b.nodes).all(|(x, y)| x.pos == y.pos), "same seed, same picture");
        let d = |i: usize, j: usize| (a.nodes[i].pos - a.nodes[j].pos).length();
        let linked = [d(0, 1), d(1, 2), d(3, 4), d(4, 5)].iter().sum::<f64>() / 4.0;
        let apart = [d(0, 4), d(0, 5), d(1, 4), d(1, 5)].iter().sum::<f64>() / 4.0;
        assert!(linked < apart, "linked {linked:.2} should be closer than unlinked {apart:.2}");
        assert!(a.nodes.iter().all(|n| n.pos.length() <= a.radius + 1e-9));
        assert_eq!(a.nodes[2].degree, 3);
        assert!(radius_for(400) > radius_for(40) && radius_for(10) == RADIUS);
        assert_eq!(a.edges.len(), 7);
    }
}
