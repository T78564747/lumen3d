//! UI strings from Fluent (PRD §6.6). English (en-US) is built in; `tr!("id", name = value)` looks one up.

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource};
use std::sync::LazyLock;

pub const EN_US: &str = include_str!("../locales/en-US/main.ftl");

static BUNDLE: LazyLock<FluentBundle<FluentResource>> = LazyLock::new(|| {
    let res = FluentResource::try_new(EN_US.to_string()).expect("en-US/main.ftl parses (checked by a test)");
    let mut b = FluentBundle::new_concurrent(vec!["en-US".parse().expect("valid language id")]);
    b.set_use_isolating(false); // no Unicode isolation marks around values: egui shows them as boxes
    b.add_resource(res).expect("no duplicate message ids (checked by a test)");
    b
});

/// The message `id` with its arguments; the id itself if the message is missing (a test forbids that).
pub fn t(id: &str, args: &[(&str, String)]) -> String {
    let Some(pattern) = BUNDLE.get_message(id).and_then(|m| m.value()) else { return id.to_string() };
    let mut fa = FluentArgs::new();
    for (k, v) in args { fa.set(*k, v.clone()); }
    let mut errors = Vec::new();
    BUNDLE.format_pattern(pattern, Some(&fa), &mut errors).into_owned()
}

#[macro_export]
macro_rules! tr {
    ($id:literal) => { $crate::i18n::t($id, &[]) };
    ($id:literal, $($k:ident = $v:expr),+ $(,)?) => { $crate::i18n::t($id, &[$((stringify!($k), ($v).to_string())),+]) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ftl_parses_and_every_id_the_code_uses_exists() {
        assert!(FluentResource::try_new(EN_US.to_string()).is_ok(), "main.ftl has syntax errors");
        let src = [include_str!("lib.rs"), include_str!("landscape.rs")].concat();
        let mut missing = Vec::new();
        for (i, _) in src.match_indices("tr!(\"") {
            if src[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') { continue; } // e.g. include_str!(
            let id: String = src[i + 5..].chars().take_while(|c| *c != '"').collect();
            if BUNDLE.get_message(&id).is_none() { missing.push(id); }
        }
        assert!(missing.is_empty(), "missing from main.ftl: {missing:?}");
        assert_eq!(t("step-of", &[("k", "2".into()), ("n", "5".into())]), "Step 2 of 5");
        assert_eq!(crate::tr!("landscape-bins", n = 7), " in 7 bins");
    }
}
