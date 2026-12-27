//! Quizzes for generated sessions (PRD-3 §7 learning tools): a question whose answer is computed from the session's
//! own values, or a predict-then-reveal practical.

use lumen_core::spec::{Param, Quiz, Session};
use lumen_core::units;

/// A slider's default in SI units.
fn si(spec: &Session, name: &str) -> Option<f64> {
    spec.params.iter().find_map(|p| match p { Param::Slider { name: n, unit, default, .. } if n == name => Some(default * units::parse(unit)?.1), _ => None })
}

fn first_slider(spec: &Session) -> Option<String> { spec.params.iter().find(|p| matches!(p, Param::Slider { .. })).map(|p| p.name().to_string()) }

fn predict(setup: String, observable: &str) -> Quiz { Quiz::PredictOutcome { setup, observable: observable.into() } }

fn choice(question: &str, options: &[&str], answer: usize) -> Quiz {
    Quiz::MultipleChoice { question: question.into(), options: options.iter().map(|s| s.to_string()).collect(), answer }
}

pub fn for_spec(spec: &Session) -> Vec<Quiz> {
    let mut q = Vec::new();
    match spec.archetype.as_str() {
        "mechanics" => {
            if let Some(p) = first_slider(spec) { q.push(predict(format!("Before you press Run: what will change if you double {p}?"), "where and when the motion ends")); }
        }
        "waves" => {
            if let Some(p) = first_slider(spec) { q.push(predict(format!("Predict how the pattern changes when you increase {p}."), "the spacing of the peaks and nodes")); }
        }
        "electromagnetism" => {
            if let (Some(m), Some(v), Some(c), Some(b)) = (si(spec, "mass"), si(spec, "speed"), si(spec, "charge"), si(spec, "B")) {
                let r = m * v / (c * b);
                q.push(Quiz::Numeric { question: "With the values shown, what radius (m) will the charge circle at? Measure it with the ruler to check.".into(), answer: r, tolerance: 0.05 * r });
            }
            q.push(choice("If you double the magnetic field, the time for one circle...", &["doubles", "stays the same", "halves"], 2));
        }
        "thermodynamics" => q.push(choice("At a fixed volume, doubling the temperature makes the pressure...", &["halve", "stay the same", "double", "quadruple"], 2)),
        "circuits" => {
            if let (Some(r), Some(c)) = (si(spec, "R"), si(spec, "C")) {
                q.push(Quiz::Numeric { question: "What is the time constant RC, in seconds? Time the curve to 63% with the stopwatch to check.".into(), answer: r * c, tolerance: 0.02 * r * c });
            }
        }
        "kinetics" => {
            if let (Some(k1), Some(k2)) = (si(spec, "k1"), si(spec, "k2")) && (k1 - k2).abs() > 1e-9 {
                let t = (k1 / k2).ln() / (k1 - k2);
                q.push(Quiz::Numeric { question: "When (in s) does [B] reach its peak?".into(), answer: t, tolerance: 0.05 * t });
            }
        }
        "quantum" => q.push(choice("Make the wave packet narrower. It now spreads...", &["more slowly", "at the same rate", "faster"], 2)),
        "equation" => {
            if let Some(p) = first_slider(spec) { q.push(predict(format!("Predict how the solution changes if you double {p}."), "the plotted curves")); }
        }
        _ => {}
    }
    q
}
