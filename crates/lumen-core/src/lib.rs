//! lumen-core: the Session Spec (PRD §8.6), its units and Validator, and the builder that turns a Spec
//! into a running `lumen-sim` scene.

pub mod build;
pub mod bundle;
pub mod correct;
pub mod equation;
pub mod expr;
pub mod graph;
pub mod model;
pub mod restricted;
pub mod spec;
pub mod units;
pub mod validate;

pub use build::{build, defaults, BuildError, ParamValue, Scene};
pub use spec::{json_schema, Session};
pub use validate::{validate, Validation};

#[cfg(test)]
mod tests;
