//! Session editor (PRD-2 §6.3.4, PRD-3 §7): edit a draft of the Spec in a form or as raw JSON. Every change
//! re-checks the draft (validator, then a test build); Apply and Save are refused while it fails.

use crate::trust_name;
use eframe::egui;
use lumen_core::build::{build, defaults};
use lumen_core::correct::{Correction, Fix};
use lumen_core::graph::ConceptGraph;
use lumen_core::spec::{Param, Quiz, Session, Trust};

#[derive(Clone, Copy, PartialEq)]
enum Tab { Form, Json, Source }

/// What the user asked for this frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action { None, Apply, ApplyAndSave, SaveCorrections, Close }

pub struct Editor {
    draft: Session,
    json: String,
    /// Set while the JSON text does not parse; the draft is then the last version that did.
    json_error: Option<String>,
    issues: Vec<String>,
    tab: Tab,
    /// For a document: what was extracted (corrections applied) and the corrections to save beside it.
    source: Option<(ConceptGraph, Vec<Correction>)>,
}

impl Editor {
    pub fn new(spec: Session) -> Self {
        let mut e = Self { json: spec.to_json(), draft: spec, json_error: None, issues: Vec::new(), tab: Tab::Form, source: None };
        e.check();
        e
    }

    pub fn draft(&self) -> &Session { &self.draft }
    #[cfg(test)]
    pub fn issues(&self) -> &[String] { &self.issues }
    pub fn is_valid(&self) -> bool { self.json_error.is_none() && self.issues.is_empty() }

    fn check(&mut self) {
        let v = lumen_core::validate(&self.draft);
        self.issues = v.errors.iter().map(|i| if i.path.is_empty() { i.message.clone() } else { format!("{}: {}", i.path, i.message) }).collect();
        if self.issues.is_empty() && let Err(e) = build(&self.draft, &defaults(&self.draft)) { self.issues.push(e.to_string()); }
    }

    /// Offer the Source tab: the document's extracted graph and its saved corrections.
    pub fn set_source(&mut self, graph: ConceptGraph, corrections: Vec<Correction>) { self.source = Some((graph, corrections)); }

    pub fn corrections(&self) -> &[Correction] { self.source.as_ref().map(|s| s.1.as_slice()).unwrap_or_default() }

    /// Record a correction, replacing an earlier one of the same kind for the same node (a variable's fields merge).
    pub fn correct(&mut self, c: Correction) {
        let Some((_, list)) = &mut self.source else { return };
        let same = |a: &Fix, b: &Fix| std::mem::discriminant(a) == std::mem::discriminant(b)
            && !matches!((a, b), (Fix::Source { index: i, .. }, Fix::Source { index: j, .. }) if i != j);
        if let Some(old) = list.iter_mut().find(|o| o.node == c.node && same(&o.fix, &c.fix)) {
            match (&mut old.fix, c.fix) {
                (Fix::Variable { symbol, unit, value }, Fix::Variable { symbol: s, unit: u, value: v }) => {
                    if s.is_some() { *symbol = s; }
                    if u.is_some() { *unit = u; }
                    if v.is_some() { *value = v; }
                }
                (f, new) => *f = new,
            }
        } else {
            list.push(c);
        }
    }

    /// Replace the raw JSON (as typed in the Spec JSON tab).
    pub fn set_json(&mut self, text: String) {
        self.json = text;
        match Session::from_json(&self.json) {
            Ok(s) => { self.draft = s; self.json_error = None; self.check(); }
            Err(e) => self.json_error = Some(e.to_string()),
        }
    }

    /// Change the draft through code (as the form does), then re-check it.
    pub fn edit(&mut self, f: impl FnOnce(&mut Session)) {
        f(&mut self.draft);
        self.json = self.draft.to_json();
        self.json_error = None;
        self.check();
    }

    pub fn ui(&mut self, ctx: &egui::Context) -> Action {
        let mut action = Action::None;
        let mut open = true;
        egui::Window::new(tr!("editor-title")).open(&mut open).default_size([520.0, 620.0]).vscroll(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Form, tr!("editor-form"));
                ui.selectable_value(&mut self.tab, Tab::Json, tr!("editor-json"));
                if self.source.is_some() { ui.selectable_value(&mut self.tab, Tab::Source, tr!("editor-source-tab")); }
            });
            ui.separator();
            egui::ScrollArea::vertical().max_height(ui.available_height() - 110.0).show(ui, |ui| match self.tab {
                Tab::Form if self.json_error.is_some() => { ui.label(tr!("editor-fix-json-first")); }
                Tab::Form => {
                    let mut d = self.draft.clone();
                    if form(ui, &mut d) { self.edit(|s| *s = d); }
                }
                Tab::Source => {
                    let mut fixes = Vec::new();
                    let mut undo = None;
                    if let Some((graph, list)) = &self.source { source_tab(ui, graph, list, &mut fixes, &mut undo); }
                    for c in fixes { self.correct(c); }
                    if let (Some(i), Some((_, list))) = (undo, &mut self.source) { list.remove(i); }
                }
                Tab::Json => {
                    let mut text = self.json.clone();
                    let r = ui.add(egui::TextEdit::multiline(&mut text).code_editor().desired_width(f32::INFINITY).desired_rows(24));
                    if r.changed() { self.set_json(text); }
                }
            });
            ui.separator();
            match (&self.json_error, self.issues.is_empty()) {
                (Some(e), _) => { ui.colored_label(ui.visuals().error_fg_color, tr!("editor-json-error", error = e)); }
                (None, false) => {
                    ui.colored_label(ui.visuals().error_fg_color, tr!("editor-invalid"));
                    for i in self.issues.iter().take(6) { ui.colored_label(ui.visuals().error_fg_color, format!("• {i}")); }
                }
                (None, true) => { ui.label(tr!("editor-valid")); }
            }
            if self.tab == Tab::Source {
                ui.label(tr!("editor-source-note"));
                if ui.add_enabled(!self.corrections().is_empty(), egui::Button::new(tr!("editor-save-corrections"))).clicked() { action = Action::SaveCorrections; }
                return;
            }
            ui.horizontal(|ui| {
                let ok = self.is_valid();
                if ui.add_enabled(ok, egui::Button::new(tr!("editor-apply"))).clicked() { action = Action::Apply; }
                if ui.add_enabled(ok, egui::Button::new(tr!("editor-apply-save"))).clicked() { action = Action::ApplyAndSave; }
                if ui.button(tr!("editor-close")).clicked() { action = Action::Close; }
            });
        });
        if !open { action = Action::Close; }
        action
    }
}

/// A labelled one-line text field; true when changed.
fn text(ui: &mut egui::Ui, label: &str, value: &mut String) -> bool {
    ui.horizontal(|ui| { let l = ui.label(label); ui.add(egui::TextEdit::singleline(value).desired_width(260.0)).labelled_by(l.id).changed() }).inner
}

fn number(ui: &mut egui::Ui, label: &str, value: &mut f64) -> bool {
    let l = ui.label(label);
    ui.add(egui::DragValue::new(value).speed(0.1)).labelled_by(l.id).changed()
}

/// The form; true when anything changed.
fn form(ui: &mut egui::Ui, d: &mut Session) -> bool {
    let mut changed = text(ui, &tr!("editor-session-title"), &mut d.title);
    if !d.params.is_empty() {
        ui.heading(tr!("editor-params"));
        for p in &mut d.params {
            ui.horizontal_wrapped(|ui| match p {
                Param::Slider { name, unit, range, default, .. } => {
                    ui.strong(name.as_str());
                    changed |= number(ui, &tr!("editor-min"), &mut range.0);
                    changed |= number(ui, &tr!("editor-max"), &mut range.1);
                    changed |= number(ui, &tr!("editor-default"), default);
                    let l = ui.label(tr!("editor-unit"));
                    changed |= ui.add(egui::TextEdit::singleline(unit).desired_width(60.0)).labelled_by(l.id).changed();
                }
                Param::Toggle { name, default } => { changed |= ui.checkbox(default, format!("{name} ({})", tr!("editor-default"))).changed(); }
                Param::Choice { name, options, default } => {
                    ui.strong(name.as_str());
                    egui::ComboBox::from_id_salt(name.as_str()).selected_text(options.get(*default).cloned().unwrap_or_default()).show_ui(ui, |ui| {
                        for (i, o) in options.iter().enumerate() { changed |= ui.selectable_value(default, i, o).changed(); }
                    });
                }
            });
        }
    }
    if !d.steps.is_empty() {
        ui.heading(tr!("editor-steps"));
        for (i, s) in d.steps.iter_mut().enumerate() {
            let l = ui.label(tr!("editor-step", n = i + 1));
            changed |= ui.add(egui::TextEdit::multiline(&mut s.text).desired_rows(2).desired_width(f32::INFINITY)).labelled_by(l.id).changed();
        }
    }
    if !d.quizzes.is_empty() {
        ui.heading(tr!("editor-quizzes"));
        for q in &mut d.quizzes {
            ui.group(|ui| match q {
                Quiz::MultipleChoice { question, options, answer } => {
                    changed |= text(ui, &tr!("editor-question"), question);
                    for (i, o) in options.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            changed |= ui.radio_value(answer, i, "").on_hover_text(tr!("editor-answer")).changed();
                            changed |= ui.add(egui::TextEdit::singleline(o).desired_width(240.0)).changed();
                        });
                    }
                }
                Quiz::Numeric { question, answer, tolerance } => {
                    changed |= text(ui, &tr!("editor-question"), question);
                    ui.horizontal(|ui| { changed |= number(ui, &tr!("editor-answer"), answer); changed |= number(ui, &tr!("editor-tolerance"), tolerance); });
                }
                Quiz::PredictOutcome { setup, observable } => {
                    changed |= text(ui, &tr!("editor-setup"), setup);
                    changed |= text(ui, &tr!("editor-observable"), observable);
                }
            });
        }
    }
    if !d.labels.is_empty() {
        ui.heading(tr!("editor-labels"));
        for (element, label) in &mut d.labels {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.strong(element.as_str());
                    egui::ComboBox::from_id_salt(("trust", element.as_str())).selected_text(trust_name(label.trust)).show_ui(ui, |ui| {
                        for t in [Trust::Sourced, Trust::Ocr, Trust::Template, Trust::Assumed, Trust::AiGenerated] { changed |= ui.selectable_value(&mut label.trust, t, trust_name(t)).changed(); }
                    });
                });
                let mut remove = None;
                for (i, p) in label.provenance.iter_mut().enumerate() {
                    changed |= text(ui, &tr!("editor-source"), &mut p.doc);
                    changed |= text(ui, &tr!("editor-quote"), &mut p.quote);
                    if ui.button(tr!("editor-remove-link")).clicked() { remove = Some(i); }
                }
                if let Some(i) = remove { label.provenance.remove(i); changed = true; }
            });
        }
    }
    changed
}

/// The Source tab: extracted equations and variables, and their sources, to correct. Edits become corrections
/// (pushed to `fixes`); `undo` is set to the index of a saved correction to drop.
fn source_tab(ui: &mut egui::Ui, g: &ConceptGraph, list: &[Correction], fixes: &mut Vec<Correction>, undo: &mut Option<usize>) {
    let current = |id: &str, f: fn(&Fix) -> bool| list.iter().rev().find(|c| c.node == id && f(&c.fix)).map(|c| c.fix.clone());
    for n in &g.nodes {
        if n.equation.is_none() && n.variable.is_none() { continue; }
        ui.group(|ui| {
            let corr = |fix| Correction { node: n.id.clone(), was: n.label.clone(), fix };
            ui.horizontal(|ui| {
                ui.strong(format!("{} ({})", n.id, n.label));
                if ui.small_button(tr!("editor-remove-node")).clicked() { fixes.push(corr(Fix::Remove)); }
            });
            if let Some(eq) = &n.equation {
                let mut latex = eq.latex.clone();
                if text(ui, &tr!("editor-latex"), &mut latex) { fixes.push(corr(Fix::Equation(latex))); }
                if eq.ast.is_none() { ui.small(tr!("editor-latex-unparsed")); }
            }
            if let Some(v) = &n.variable {
                let mut symbol = v.symbol.clone();
                if text(ui, &tr!("editor-symbol"), &mut symbol) { fixes.push(corr(Fix::Variable { symbol: Some(symbol), unit: None, value: None })); }
                let (mut unit, mut value) = match current(&n.id, |f| matches!(f, Fix::Variable { .. })) {
                    Some(Fix::Variable { unit, value, .. }) => (unit.unwrap_or_default(), value.map(|x| x.to_string()).unwrap_or_default()),
                    _ => (String::new(), String::new()),
                };
                ui.horizontal(|ui| {
                    let l = ui.label(tr!("editor-unit"));
                    if ui.add(egui::TextEdit::singleline(&mut unit).hint_text(v.unit.map(|d| format!("{d:?}")).unwrap_or_default()).desired_width(80.0)).labelled_by(l.id).changed() {
                        fixes.push(corr(Fix::Variable { symbol: None, unit: Some(unit.clone()).filter(|u| !u.trim().is_empty()), value: None }));
                    }
                    let l = ui.label(tr!("editor-value"));
                    if ui.add(egui::TextEdit::singleline(&mut value).hint_text(v.value.map(|x| format!("{x} (SI)")).unwrap_or_default()).desired_width(110.0)).labelled_by(l.id).changed()
                        && let Ok(x) = value.trim().parse::<f64>() {
                        fixes.push(corr(Fix::Variable { symbol: None, unit: None, value: Some(x) }));
                    }
                });
            }
            if let Some(p) = n.provenance.first() {
                let mut quote = p.quote.clone();
                if text(ui, &tr!("editor-quote"), &mut quote) { fixes.push(corr(Fix::Source { index: 0, quote, locator: None })); }
            }
        });
    }
    if !list.is_empty() {
        ui.heading(tr!("editor-saved-corrections"));
        for (i, c) in list.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}: {:?}", c.node, c.fix));
                if ui.small_button(tr!("editor-undo")).clicked() { *undo = Some(i); }
            });
        }
    }
}
