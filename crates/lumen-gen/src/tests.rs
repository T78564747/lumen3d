use crate::*;
use lumen_core::spec::{Rule, Trust};
use lumen_ingest::{ingest_csv, ingest_markdown};

fn md(text: &str) -> ConceptGraph { ingest_markdown("doc.md", text).unwrap().graph }

#[test]
fn manifests_load() {
    let names: Vec<String> = manifests().into_iter().map(|m| m.archetype).collect();
    assert_eq!(names, ["mechanics", "waves", "data_landscape", "electromagnetism", "thermodynamics", "circuits", "kinetics", "quantum"]);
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
fn interference_notes_generate_a_two_source_scene_with_the_stated_wavelength() {
    let g = md("# Interference\n\nTwo slits give bright fringes where $d \\sin\\theta = m \\lambda$. The **wavelength** sets the spacing, and $v = f \\lambda$.\n\nHere lambda = 600 nm and d = 0.2 mm.\n");
    let s = suggest(&g);
    assert_eq!(s[0].archetype, "waves", "{s:?}");
    let (spec, _) = generate_auto(&g).unwrap();
    let lumen_core::spec::Entity::Wave { setup, .. } = &spec.entities[0] else { panic!("expected a wave") };
    assert!(matches!(setup, lumen_core::spec::WaveSetup::TwoSource { wavelength, separation, .. } if (wavelength - 6e-7).abs() < 1e-15 && (separation - 2e-4).abs() < 1e-12), "{setup:?}");
    assert_eq!(spec.labels["wavelength"].trust, Trust::Sourced);
    assert!(spec.steps[0].text.contains("3.00 mm"), "fringe spacing λL/d predicted: {}", spec.steps[0].text);
    let scene = lumen_core::build(&spec, &lumen_core::defaults(&spec)).unwrap();
    assert_eq!(scene.grade, lumen_sim::report::Grade::VerifiedEngineering);
}

#[test]
fn refraction_and_string_notes_pick_their_setups() {
    let r = md("# Refraction\n\nSnell's law $n_1 \\sin\\theta_1 = n_2 \\sin\\theta_2$ governs light entering glass, refractive index n2 = 1.5.\n");
    let spec = generate(&r, "waves").unwrap();
    assert!(matches!(&spec.entities[0], lumen_core::spec::Entity::Wave { setup: lumen_core::spec::WaveSetup::Refraction { n2, .. }, .. } if *n2 == 1.5));
    let st = md("# Standing waves\n\nA string fixed at both ends has standing waves; the wave speed is v = 6 m/s.\n");
    let spec = generate(&st, "waves").unwrap();
    assert!(matches!(&spec.entities[0], lumen_core::spec::Entity::Wave { setup: lumen_core::spec::WaveSetup::String { speed, .. }, .. } if *speed == 6.0));
    lumen_core::build(&spec, &lumen_core::defaults(&spec)).unwrap();
}

#[test]
fn wide_datasets_select_data_landscape_and_plain_prose_falls_back() {
    let g = ingest_csv("m.csv", "x,y,z,label\n1,2,3,a\n4,5,6,b\n").unwrap().graph;
    assert_eq!(suggest(&g)[0].archetype, "data_landscape");
    let spec = generate(&g, "data_landscape").unwrap();
    assert!(matches!(&spec.entities[0], lumen_core::spec::Entity::Surface { source: lumen_core::spec::SurfaceSource::Dataset(p), .. } if p == "m.csv"));
    assert_eq!(spec.labels["data"].trust, Trust::Sourced);
    lumen_core::build(&spec, &lumen_core::defaults(&spec)).unwrap();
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

/// US1 (PRD §5): a 20-page text-layer PDF must reach a session in <= 60 s with no LLM. Ingest + select +
/// generate is timed here on a synthetic 20-page PDF (about 800 lines).
#[test]
fn twenty_page_pdf_reaches_a_spec_well_within_the_budget() {
    use lopdf::content::{Content, Operation};
    use lopdf::{dictionary, Object, Stream};
    let mut doc = lopdf::Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
    let resources = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font } });
    let kids: Vec<Object> = (0..20).map(|p| {
        let mut ops = vec![];
        let mut line = |size: f64, y: f64, text: String| {
            ops.extend([Operation::new("BT", vec![]), Operation::new("Tf", vec!["F1".into(), size.into()]),
                Operation::new("Td", vec![72.into(), y.into()]), Operation::new("Tj", vec![Object::string_literal(text)]), Operation::new("ET", vec![])]);
        };
        line(16.0, 780.0, format!("Section {}: projectile motion under gravity", p + 1));
        for k in 0..38 { line(11.0, 750.0 - 18.0 * k as f64, format!("Line {k} of page {}: the projectile keeps its horizontal velocity while gravity acts.", p + 1)); }
        line(11.0, 60.0, "R = v0^2 sin(2 theta)/g".into());
        let content = doc.add_object(Stream::new(dictionary! {}, Content { operations: ops }.encode().unwrap()));
        doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages_id, "Contents" => content }).into()
    }).collect();
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => 20, "Resources" => resources,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()] }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();

    let started = std::time::Instant::now();
    let graph = lumen_ingest::ingest_pdf("long.pdf", &bytes).unwrap().graph;
    let (spec, _) = generate_auto(&graph).unwrap();
    let elapsed = started.elapsed().as_secs_f64();
    assert_eq!(spec.archetype, "mechanics");
    assert!(graph.of_kind(NodeKind::Concept).count() == 20, "one heading per page");
    assert!(elapsed < 10.0, "took {elapsed:.2} s (debug build); the budget is 60 s");
}

/// The example interference notes are chosen as waves outright (score >= 0.6), not offered.
#[test]
fn interference_example_is_chosen_with_confidence() {
    let g = md(include_str!("../../../examples/interference-notes.md"));
    let Choice::Chosen(top) = select(&g) else { panic!("expected a confident choice, got {:?}", select(&g)) };
    assert_eq!(top.archetype, "waves");
    assert!(top.reasons.iter().any(|r| r.contains("2 equation(s)")), "{:?}", top.reasons);
}

#[test]
fn a_z_of_x_y_equation_becomes_a_surface() {
    let g = md("# Saddle\n\nThe saddle surface $z = x^2 - y^2$ has a minimum along one axis and a maximum along the other. A 3D plot shows it.\n");
    let spec = generate(&g, "data_landscape").unwrap();
    assert!(matches!(&spec.entities[0], lumen_core::spec::Entity::Surface { source: lumen_core::spec::SurfaceSource::Expr(l), .. } if l.contains("x^2")));
    let bad = lumen_core::spec::Session { entities: vec![lumen_core::spec::Entity::Surface { id: "s".into(), source: lumen_core::spec::SurfaceSource::Expr("z = x + t".into()) }], ..spec };
    assert!(lumen_core::validate(&bad).errors.iter().any(|e| e.message.contains("only x and y")));
}

#[test]
fn a_bare_table_is_chosen_as_a_data_landscape() {
    let g = ingest_csv("planets.csv", include_str!("../../../examples/planets.csv")).unwrap().graph;
    let Choice::Chosen(top) = select(&g) else { panic!("{:?}", suggest(&g)) };
    assert_eq!(top.archetype, "data_landscape");
    let notes = md("# Projectile\n\n$R = \\frac{v^2 \\sin 2\\theta}{g}$\n\n| a | b | c |\n|---|---|---|\n| 1 | 2 | 3 |\n");
    assert!(suggest(&notes).iter().all(|s| s.archetype != "data_landscape" || s.score < 0.35), "notes with equations keep the old weighting");
}

#[test]
fn pendulum_notes_build_a_rod_pendulum_with_the_stated_length() {
    let g = md("# Simple pendulum\n\nA pendulum of length L = 2 m has period $T = 2\\pi \\sqrt{\\frac{L}{g}}$ for small swings.\n");
    assert_eq!(suggest(&g)[0].archetype, "mechanics");
    let (spec, _) = generate_auto(&g).unwrap();
    assert!(spec.rules.iter().any(|r| matches!(r, lumen_core::spec::Rule::Rod { length, .. } if *length == 2.0)), "{:?}", spec.rules);
    assert_eq!(spec.labels["length"].trust, Trust::Sourced);
    assert!(spec.steps.iter().any(|s| s.text.contains("2.84 s")), "small-angle period 2π√(2/9.81): {:?}", spec.steps);
    let mut p = lumen_core::defaults(&spec);
    p.insert("amplitude".into(), lumen_core::build::ParamValue::Number(30.0));
    let scene = lumen_core::build(&spec, &p).unwrap();
    let bob = scene.world.body(scene.handle("bob").unwrap()).transform.position;
    assert!((bob.x - 2.0 * 30f64.to_radians().sin()).abs() < 1e-9, "amplitude slider sets the starting angle: {bob:?}");
}

/// Rolling balls never stop (no rolling resistance), so a wall keeps the ball on the floor after it lands.
#[test]
fn the_projectile_ball_stays_on_the_floor() {
    let g = md(include_str!("../../../examples/projectile-notes.md"));
    let (spec, _) = generate_auto(&g).unwrap();
    let mut s = lumen_core::build(&spec, &lumen_core::defaults(&spec)).unwrap();
    for _ in 0..600 { s.advance(1.0 / 60.0); }
    let p = s.world.body(s.handle("ball").unwrap()).transform.position;
    assert!(p.y > 0.0, "still on the floor after 10 s: {p:?}");
}

/// Stated values outside a template's slider range widen the range (corpus: Wikipedia's v0 = 0, n = 4).
#[test]
fn stated_values_outside_slider_ranges_widen_them() {
    let g = md("# Refraction\n\nSnell's law $n_1 \\sin\\theta_1 = n_2 \\sin\\theta_2$ where n2 = 4 for germanium.\n");
    let spec = generate(&g, "waves").unwrap();
    assert!(spec.params.iter().any(|p| matches!(p, lumen_core::spec::Param::Slider { name, range: (_, hi), default, .. } if name == "n2" && *default == 4.0 && *hi >= 4.0)), "{:?}", spec.params);
    lumen_core::build(&spec, &lumen_core::defaults(&spec)).unwrap();
}

/// The scenario follows what the document is mostly about (corpus: Wikipedia "Kinematics" mentions
/// "trajectory" 21 times and "pendulum" once, and used to get a pendulum).
#[test]
fn the_mechanics_scenario_follows_the_most_discussed_topic() {
    let text = format!("# Kinematics\n\n{}A pendulum is mentioned once in passing.\n", "The trajectory of a body is its path; each trajectory follows from the velocity. ".repeat(10));
    let spec = generate(&md(&text), "mechanics").unwrap();
    assert!(spec.entities.iter().any(|e| e.id() == "ball") && !spec.rules.iter().any(|r| matches!(r, lumen_core::spec::Rule::Rod { .. })), "projectile, not pendulum: {:?}", spec.entities.iter().map(|e| e.id()).collect::<Vec<_>>());
    let pendulum = generate(&md("# Pendulum\n\nA pendulum swings; the pendulum period depends on its length. Each pendulum here is simple.\n"), "mechanics").unwrap();
    assert!(pendulum.rules.iter().any(|r| matches!(r, lumen_core::spec::Rule::Rod { .. })));
}

/// PRD-3 §7: values read from a scan carry the visible lower OCR label, never Sourced.
#[test]
fn ocr_values_are_labelled_ocr() {
    let mut g = md("# Projectile motion\n\nA ball is launched at $v_0 = 12$ m/s and $\\theta = 45$ degrees; the range is $R = \\frac{v_0^2 \\sin 2\\theta}{g}$.\n");
    let sourced = generate(&g, "mechanics").unwrap();
    assert!(sourced.labels.values().any(|l| l.trust == lumen_core::spec::Trust::Sourced));
    g.ocr = true;
    let scanned = generate(&g, "mechanics").unwrap();
    assert!(!scanned.labels.values().any(|l| l.trust == lumen_core::spec::Trust::Sourced));
    assert!(scanned.labels.values().any(|l| l.trust == lumen_core::spec::Trust::Ocr));
}

/// PRD-3 §7: documents in Spanish, Portuguese, French, German and Italian select their archetype.
#[test]
fn non_english_documents_select_their_archetype() {
    let cases = [
        ("# Tiro parabólico\n\nUn proyectil lanzado con velocidad inicial sigue una trayectoria parabólica bajo la gravedad; la fricción del aire reduce el alcance. Lanzamiento a 45 grados.\n", "mechanics"),
        ("# Ondas estacionárias\n\nOndas sonoras em um tubo formam ondas estacionárias; a frequência depende do comprimento. Interferência e difração de ondas.\n", "waves"),
        ("# Le gaz parfait\n\nLa théorie cinétique explique la loi du gaz parfait : la température et la pression d'un gaz parfait. Thermodynamique et entropie.\n", "thermodynamics"),
        ("# Der RC-Stromkreis\n\nEin Widerstand und ein Kondensator in einem Stromkreis: der Kondensator lädt sich über den Widerstand auf. Eine Spule macht daraus einen Schwingkreis.\n", "circuits"),
        ("# Campo magnetico\n\nUna particella carica in un campo magnetico descrive un cerchio; il campo elettrico la accelera. Elettromagnetismo.\n", "electromagnetism"),
    ];
    for (md_text, want) in cases {
        let g = md(md_text);
        let got = match select(&g) { Choice::Chosen(s) => s.archetype, Choice::Offer(l) => l[0].archetype.clone(), Choice::ConceptMap => "concept_map".into() };
        assert_eq!(got, want, "{}", md_text.lines().next().unwrap());
    }
}

/// PRD §15.1: whatever the selector picks, a document ends in a session; an archetype that cannot be generated
/// from it (here a data landscape for a document with no dataset) falls back to the Concept Map.
#[test]
fn an_archetype_that_cannot_be_generated_falls_back_to_a_concept_map() {
    let g = md("# Notes\n\nSome words, no data.\n");
    assert!(generate(&g, "data_landscape").is_err());
    let (spec, choice) = generate_or_map(&g, "data_landscape", Choice::ConceptMap).unwrap();
    assert_eq!((spec.archetype.as_str(), choice), ("concept_map", Choice::ConceptMap));
}
