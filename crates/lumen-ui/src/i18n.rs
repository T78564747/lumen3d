//! UI strings from Fluent (PRD §6.6). English (en-US) and Spanish (es, M4) are built in; `tr!("id", name = value)`
//! looks one up in the current language, falling back to English. The app picks the language at start
//! (`LUMEN_LANG`, else the system's); the Display panel switches it.

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource};
use std::sync::LazyLock;
#[cfg(not(test))]
use std::sync::atomic::{AtomicUsize, Ordering};

pub const EN_US: &str = include_str!("../locales/en-US/main.ftl");
pub const ES: &str = include_str!("../locales/es/main.ftl");

/// The interface languages: code and name in that language.
pub const LANGUAGES: [(&str, &str); 2] = [("en-US", "English"), ("es", "Español")];

fn bundle(lang: &str, ftl: &str) -> FluentBundle<FluentResource> {
    let res = FluentResource::try_new(ftl.to_string()).expect("main.ftl parses (checked by a test)");
    let mut b = FluentBundle::new_concurrent(vec![lang.parse().expect("valid language id")]);
    b.set_use_isolating(false); // no Unicode isolation marks around values: egui shows them as boxes
    b.add_resource(res).expect("no duplicate message ids (checked by a test)");
    b
}

static BUNDLES: LazyLock<[FluentBundle<FluentResource>; 2]> = LazyLock::new(|| [bundle("en-US", EN_US), bundle("es", ES)]);
#[cfg(not(test))]
static CURRENT: AtomicUsize = AtomicUsize::new(0);
#[cfg(not(test))]
fn current() -> usize { CURRENT.load(Ordering::Relaxed) }
#[cfg(not(test))]
fn set_current(i: usize) { CURRENT.store(i, Ordering::Relaxed) }
// Tests run in parallel threads: each keeps its own language, so one switching to Spanish never changes another's.
#[cfg(test)]
thread_local! { static CURRENT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
#[cfg(test)]
fn current() -> usize { CURRENT.with(|c| c.get()) }
#[cfg(test)]
fn set_current(i: usize) { CURRENT.with(|c| c.set(i)) }

/// Switch the interface language by code ("es", "es-MX", "en-GB", …); unknown languages give English.
pub fn set_language(code: &str) {
    let base = code.split(['-', '_', '.']).next().unwrap_or_default().to_ascii_lowercase();
    set_current(LANGUAGES.iter().position(|(c, _)| c.split('-').next() == Some(base.as_str())).unwrap_or(0));
}

/// The current language's code.
pub fn language() -> &'static str { LANGUAGES[current()].0 }

/// The message `id` with its arguments in the current language (English if that language lacks it); the id
/// itself if no language has it (a test forbids that).
pub fn t(id: &str, args: &[(&str, String)]) -> String {
    let bundles = &*BUNDLES;
    let here = &bundles[current()];
    let (b, pattern) = match here.get_message(id).and_then(|m| m.value()) {
        Some(p) => (here, p),
        None => match bundles[0].get_message(id).and_then(|m| m.value()) { Some(p) => (&bundles[0], p), None => return id.to_string() },
    };
    let mut fa = FluentArgs::new();
    for (k, v) in args { fa.set(*k, v.clone()); }
    let mut errors = Vec::new();
    b.format_pattern(pattern, Some(&fa), &mut errors).into_owned()
}

/// The words formulas are spoken with in the scene description, in the current language.
pub fn math_words() -> lumen_core::expr::MathWords {
    lumen_core::expr::MathWords { plus: t("math-plus", &[]), minus: t("math-minus", &[]), over: t("math-over", &[]), squared: t("math-squared", &[]), cubed: t("math-cubed", &[]),
        power: t("math-power", &[]), sqrt: t("math-sqrt", &[]), of: t("math-of", &[]), sub: t("math-sub", &[]), pi: t("math-pi", &[]) }
}

#[macro_export]
macro_rules! tr {
    ($id:literal) => { $crate::i18n::t($id, &[]) };
    ($id:literal, $($k:ident = $v:expr),+ $(,)?) => { $crate::i18n::t($id, &[$((stringify!($k), ($v).to_string())),+]) };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Message id -> the variables its value uses (`{ $name }`), from Fluent source.
    fn messages(ftl: &str) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
        let mut out: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = std::collections::BTreeMap::new();
        let mut current: Option<String> = None;
        for line in ftl.lines() {
            if let Some((id, _)) = line.split_once(" = ").filter(|(id, _)| !id.starts_with([' ', '#']) && !id.is_empty()) { current = Some(id.to_string()); out.insert(id.to_string(), Default::default()); }
            if line.trim_start().starts_with('#') { continue; }
            if let Some(id) = &current {
                for (i, _) in line.match_indices("{ $") { out.get_mut(id).unwrap().insert(line[i + 3..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect()); }
            }
        }
        out
    }

    #[test]
    fn the_ftl_parses_and_every_id_the_code_uses_exists() {
        assert!(FluentResource::try_new(EN_US.to_string()).is_ok(), "main.ftl has syntax errors");
        let src = [include_str!("lib.rs"), include_str!("landscape.rs"), include_str!("video.rs")].concat();
        let mut missing = Vec::new();
        for (i, _) in src.match_indices("tr!(\"") {
            if src[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') { continue; } // e.g. include_str!(
            let id: String = src[i + 5..].chars().take_while(|c| *c != '"').collect();
            if BUNDLES[0].get_message(&id).is_none() { missing.push(id); }
        }
        assert!(missing.is_empty(), "missing from main.ftl: {missing:?}");
        assert_eq!(t("step-of", &[("k", "2".into()), ("n", "5".into())]), "Step 2 of 5");
        assert_eq!(crate::tr!("landscape-bins", n = 7), " in 7 bins");
    }

    /// PRD-3 §8: Spanish has every English message, with the same variables, and no stray ones.
    #[test]
    fn spanish_matches_english_message_for_message() {
        assert!(FluentResource::try_new(ES.to_string()).is_ok(), "es/main.ftl has syntax errors");
        let (en, es) = (messages(EN_US), messages(ES));
        let missing: Vec<&String> = en.keys().filter(|k| !es.contains_key(*k)).collect();
        let extra: Vec<&String> = es.keys().filter(|k| !en.contains_key(*k)).collect();
        assert!(missing.is_empty() && extra.is_empty(), "missing in es: {missing:?}; not in en-US: {extra:?}");
        let vars: Vec<String> = en.iter().filter(|(k, v)| es[*k] != **v).map(|(k, v)| format!("{k}: en {v:?}, es {:?}", es[k])).collect();
        assert!(vars.is_empty(), "variables differ: {vars:#?}");
    }

    #[test]
    fn switching_language_and_falling_back() {
        set_language("es_MX.UTF-8");
        assert_eq!(language(), "es");
        assert_eq!(t("step-of", &[("k", "2".into()), ("n", "5".into())]), "Paso 2 de 5");
        assert_eq!(crate::tr!("describe-rising", v = "3.00"), "subiendo a 3.00 m/s");
        assert_eq!(lumen_core::expr::speak_in(r"\frac{dx}{dt} = -\gamma y + \delta x y", &math_words()), "dx/dt = menos gamma y más delta x y");
        assert_eq!(lumen_core::expr::speak_in(r"T = 2\pi\sqrt{L/g}", &math_words()), "T = 2 pi raíz cuadrada de L sobre g");
        set_language("fr-FR");
        assert_eq!(language(), "en-US", "unknown languages give English");
        set_language("en");
        assert_eq!(t("step-of", &[("k", "2".into()), ("n", "5".into())]), "Step 2 of 5");
    }
}
