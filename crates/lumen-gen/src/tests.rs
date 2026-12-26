use crate::*;
use lumen_core::spec::{Rule, Trust};
use lumen_ingest::{ingest_csv, ingest_markdown};

fn md(text: &str) -> ConceptGraph { ingest_markdown("doc.md", text).unwrap().graph }

#[test]
fn manifests_load() {
    let names: Vec<String> = manifests().into_iter().map(|m| m.archetype).collect();
    assert_eq!(names, ["mechanics", "waves", "data_landscape"]);
}

/// End to end: the example notes -> graph -> mechanics Spec -> simulation. The document's own table says a
/// 45 degree launch at 12 m/s lands at 14.7 m; the generated scene must agree.
#[test]
fn projectile_notes_generate_a_spec_whose_range_matches_the_document() {
    let g = md(include_str!("../../../examples/projectile-notes.md"));
    let choice = select(&g);
    let Choice::Chosen(top) = &choice else { panic!("expected mechanics to be chosen, got {choice:?}") };
    assert_eq!(top.archetype, "mechanics");
    assert!(top.score >= CHOOSE_AT, "{top:?}");
    assert!(top.reasons.iter().any(|r| r.contains("equation")), "{:?}", top.reasons);

    let (spec, _) = generate_auto(&g).unwrap();
    assert!(spec.rules.contains(&Rule::Gravity(9.81)));
    assert!(!spec.rules.iter().any(|r| matches!(r, Rule::Drag { .. })), "the notes never mention drag");
    assert_eq!(spec.labels["Gravity"].trust, Trust::Sourced, "g came from the document");
    assert_eq!(spec.labels["speed"].trust, Trust::Sourced);
    assert_eq!(spec.labels["angle"].trust, Trust::Template, "no angle value is stated, so 45 is a default");
    assert!(spec.steps.iter().any(|s| s.text.contains("line 9 of doc.md")), "steps cite equation lines: {:?}", spec.steps);

    let mut scene = lumen_core::build(&spec, &lumen_core::defaults(&spec)).unwrap();
    let ball = scene.handle("ball").unwrap();
    let mut t = 0.0;
    while t < 0.3 || scene.world.body(ball).transform.position.y > 0.21 { scene.step(1.0 / 480.0); t += 1.0 / 480.0; assert!(t < 10.0); }
    let x = scene.world.body(ball).transform.position.x;
    assert!((x - 14.7).abs() < 0.3, "landed at {x:.2} m; the document's table says 14.7 m");
}

#[test]
fn spring_and_free_fall_notes_pick_their_scenarios() {
    let spring = md("# Springs\n\nA mass on a **spring** obeys $F = -k x$ with $k = 50$ N/m and $m = 2$ kg.\n");
    let s = generate(&spring, "mechanics").unwrap();
    assert!(s.rules.iter().any(|r| matches!(r, Rule::Spring { k, .. } if *k == 50.0)));
    let scene = lumen_core::build(&s, &lumen_core::defaults(&s)).unwrap();
    assert_eq!(scene.world.body(scene.handle("mass").unwrap()).mass(), 2.0);
    assert_eq!(scene.grade, lumen_sim::report::Grade::VerifiedEngineering, "contact-free spring scene is Verified");

    let fall = md("# Free fall\n\nAn object dropped from rest falls $h = \\frac{1}{2} g t^2$. Here h = 20 m.\n");
    let f = generate(&fall, "mechanics").unwrap();
    let scene = lumen_core::build(&f, &lumen_core::defaults(&f)).unwrap();
    assert_eq!(scene.world.body(scene.handle("ball").unwrap()).transform.position.y, 20.0, "height from the text");
}

#[test]
fn waves_notes_select_waves_and_say_it_is_not_built_yet() {
    let g = md("# Interference\n\nTwo slits give bright fringes where $d \\sin\\theta = m \\lambda$. The **wavelength** sets the spacing, and $v = f \\lambda$.\n");
    let s = suggest(&g);
    assert_eq!(s[0].archetype, "waves", "{s:?}");
    assert_eq!(generate_auto(&g).err(), Some(GenError::NotImplemented("waves".into())));
}

#[test]
fn wide_datasets_select_data_landscape_and_plain_prose_falls_back() {
    let g = ingest_csv("m.csv", "x,y,z,label\n1,2,3,a\n4,5,6,b\n").unwrap().graph;
    assert_eq!(suggest(&g)[0].archetype, "data_landscape");
    let prose = md("# Poetry\n\nRoses are red.\n");
    assert_eq!(select(&prose), Choice::ConceptMap);
}

/// PRD §15.1: a document that matches no archetype yields a Concept Map session, never an error.
#[test]
fn unmatched_documents_open_as_a_concept_map_with_provenance_on_every_node() {
    let g = md("# Poetry\n\nRoses are **red**.\n\n## Form\n\nA sonnet has fourteen lines.\n");
    let (spec, choice) = generate_auto(&g).unwrap();
    assert_eq!(choice, Choice::ConceptMap);
    assert_eq!(spec.archetype, "concept_map");
    let lumen_core::spec::Entity::Graph { nodes, edges, .. } = &spec.entities[0] else { panic!("expected a graph") };
    assert_eq!(nodes.len(), g.nodes.len());
    assert_eq!(edges.len(), g.edges.len());
    for n in nodes { assert!(!spec.labels[&n.id].provenance.is_empty(), "node {} has a source", n.id); }
    lumen_core::build(&spec, &lumen_core::defaults(&spec)).expect("a concept map builds (nothing to simulate)");

    let empty = md("just text");
    let (spec, _) = generate_auto(&empty).unwrap();
    assert!(matches!(&spec.entities[0], lumen_core::spec::Entity::Graph { nodes, .. } if nodes.len() == 1), "even an empty document opens");
}
