//! Session Spec, schema v1 (PRD §8.6). JSON is canonical; RON is accepted for authoring and maps onto
//! the same types (enums are externally tagged, so `Sphere(0.1)` in RON is `{"Sphere": 0.1}` in JSON).
//! Unknown fields are rejected everywhere (PRD §9.3).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn yes() -> bool { true }

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Session {
    /// Schema version; drives migrations. Only 1 exists.
    pub version: u32,
    /// Seed for every random choice in the session (PRD §6.2.5).
    pub seed: u64,
    pub title: String,
    pub archetype: String,
    pub level: Level,
    #[serde(default)]
    pub source: Vec<Provenance>,
    #[serde(default)]
    pub physics: Physics,
    #[serde(default)]
    pub entities: Vec<Entity>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub params: Vec<Param>,
    /// Param name -> property path, e.g. `"angle": "ball.launch_angle"` or `"g": "world.gravity"`.
    #[serde(default)]
    pub bindings: BTreeMap<String, String>,
    #[serde(default)]
    pub interactions: Vec<Interaction>,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub quizzes: Vec<Quiz>,
    /// Trust label per element: an entity id, a graph node id, a param name, or a rule kind (e.g. "Drag").
    #[serde(default)]
    pub labels: BTreeMap<String, Label>,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level { Intro, Intermediate, Advanced }

/// Where an element came from (PRD §8.5).
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub doc: String,
    pub locator: Locator,
    #[serde(default)]
    pub quote: String,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum Locator {
    Page { n: u32, #[serde(default)] bbox: Option<[f64; 4]> },
    Line { file: String, line: u32 },
    /// Markdown: heading path and 1-based line (PRD §6.1).
    Heading { path: Vec<String>, #[serde(default)] line: u32 },
    Cell { idx: u32, line: u32 },
    Row { row: u64, col: String },
    Dom { path: String },
    Pointer { json_pointer: String },
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Physics {
    /// Chosen by the Spec Builder; when absent the Validator picks `rapier` if the scene has contacts.
    #[serde(default)]
    pub solver: Option<SolverChoice>,
    /// World master switches (PRD §6.8). All on when absent.
    #[serde(default)]
    pub settings: Option<WorldSwitches>,
    #[serde(default)]
    pub fields: Option<Fields>,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SolverChoice {
    Native,
    Rapier,
    /// An external engineering backend, by name.
    Backend(String),
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorldSwitches {
    #[serde(default = "yes")] pub gravity: bool,
    #[serde(default = "yes")] pub drag: bool,
    #[serde(default = "yes")] pub damping: bool,
    #[serde(default = "yes")] pub collisions: bool,
    #[serde(default = "yes")] pub electromagnetism: bool,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Fields {
    /// Uniform electric field, V/m.
    #[serde(default)] pub electric: [f64; 3],
    /// Uniform magnetic field, T.
    #[serde(default)] pub magnetic: [f64; 3],
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum Entity {
    Body(Body),
    Particles { id: String, count: u32, emitter: Emitter },
    Field { id: String, kind: FieldKind, expr: String },
    Surface { id: String, source: SurfaceSource },
    /// A node-link diagram (the Concept Map, or a graph a paper defines). Node ids may carry trust labels.
    Graph { id: String, nodes: Vec<GraphNode>, edges: Vec<GraphEdge> },
    Molecule { id: String, source: MoleculeSource },
    Label { id: String, text: String, anchor: String },
    /// A waves & optics demonstration (PRD §6.2.3), run on lumen-sim's verified wave and optics solvers.
    Wave { id: String, setup: WaveSetup },
    /// Differential equations from a document, run only through the restricted evaluator (PRD-3 §7).
    Equation { id: String, system: EquationSystem },
    /// A model run on one of lumen-sim's verified solvers: a gas, a circuit, reactions or a quantum wave packet.
    Model { id: String, setup: ModelSetup },
}

/// Bind params to the fields by name, e.g. `"gas.temperature"`, `"rc.ohms"`, `"reactor.k1"`, `"reactor.A_0"`.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum ModelSetup {
    /// An ideal monatomic gas in a cubic box (argon atoms): particle count, temperature (K), box side (m).
    /// lumen-sim's gas: pressure against PV = NkT.
    Gas { particles: u32, temperature: f64, box_size: f64 },
    /// A series circuit switched onto a DC source at t = 0: resistor (ohm), capacitor (F), inductor (H; 0 for an
    /// RC circuit), source (V). lumen-sim's circuit solver (checked against ngspice).
    Circuit { volts: f64, ohms: f64, farads: f64, henries: f64 },
    /// Mass-action reactions over named species, from initial concentrations (mol/m^3). lumen-sim's stiff
    /// kinetics solver (checked against Cantera).
    Reaction { species: Vec<String>, reactions: Vec<ReactionSpec>, initial: Vec<f64> },
    /// A Gaussian wave packet in a 1-D box with hard walls, in natural units (hbar = m = 1): box length, mean
    /// momentum, initial width. lumen-sim's Crank-Nicolson Schrodinger solver.
    WavePacket { box_length: f64, momentum: f64, width: f64 },
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ReactionSpec { pub reactants: Vec<(String, u32)>, pub products: Vec<(String, u32)>, pub k: f64 }

/// Bind params to constants and initial values by name, e.g. `"motion.k"` or `"motion.x_0"`.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum EquationSystem {
    /// d state[i] / dt = rhs[i], each rhs in the LaTeX subset over the states, `t` and the constants, starting
    /// from `initial` (one value per state). Integrated by RK4 with time and step limits.
    Ode { state: Vec<String>, rhs: Vec<String>, #[serde(default)] constants: BTreeMap<String, f64>, initial: Vec<f64> },
    /// du/dt = coeff d²u/dx² on [0, length] with u = 0 at both ends, from a pulse in the middle (lumen-sim's
    /// verified Crank-Nicolson solver).
    Diffusion { coeff: f64, length: f64 },
}

/// Bind params to the fields by name, e.g. `"string.mode"` or `"slits.wavelength"`.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum WaveSetup {
    /// Standing wave on a string with fixed ends: length (m), mode number (1, 2, ...), wave speed (m/s).
    String { length: f64, mode: f64, speed: f64 },
    /// Two equal in-phase sources: wavelength (m), separation (m), distance to the screen (m).
    TwoSource { wavelength: f64, separation: f64, screen: f64 },
    /// A ray going from refractive index n1 into n2 at this angle of incidence (degrees).
    Refraction { n1: f64, n2: f64, angle_deg: f64 },
}

impl Entity {
    pub fn id(&self) -> &str {
        match self {
            Entity::Body(b) => &b.id,
            Entity::Particles { id, .. } | Entity::Field { id, .. } | Entity::Surface { id, .. }
            | Entity::Graph { id, .. } | Entity::Molecule { id, .. } | Entity::Label { id, .. } | Entity::Wave { id, .. } | Entity::Equation { id, .. } | Entity::Model { id, .. } => id,
        }
    }
}

/// A rigid body. Fields beyond PRD v0.5's `{id, shape, mass, material}` give its starting state and the
/// per-object physics switches (PRD §6.8).
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub id: String,
    pub shape: ShapeSpec,
    /// kg. Ignored for fixed bodies.
    pub mass: f64,
    #[serde(default)] pub material: Option<String>,
    /// Starting position, m.
    #[serde(default)] pub position: [f64; 3],
    /// Starting velocity, m/s.
    #[serde(default)] pub velocity: [f64; 3],
    /// Never moves (floors, walls).
    #[serde(default)] pub fixed: bool,
    /// Bounciness 0..=1; defaults to the `Collision` rule's value.
    #[serde(default)] pub restitution: Option<f64>,
    /// Friction coefficient; defaults to the `Collision` rule's value.
    #[serde(default)] pub friction: Option<f64>,
    /// Electric charge, C.
    #[serde(default)] pub charge: f64,
    #[serde(default)] pub settings: Option<BodySwitches>,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum ShapeSpec {
    /// Radius, m.
    Sphere(f64),
    /// Edge lengths (x, y, z), m. RON: `Box(1, 2, 3)`; JSON: `{"Box": [1, 2, 3]}`.
    Box([f64; 3]),
    /// Along y: radius and cylinder length (excluding the caps), m.
    Capsule { radius: f64, length: f64 },
    /// A mesh asset (rendering only; no collision shape yet).
    Mesh(String),
}

/// Per-object physics switches (PRD §6.8). All on when absent.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BodySwitches {
    #[serde(default = "yes")] pub simulate: bool,
    #[serde(default = "yes")] pub gravity: bool,
    #[serde(default = "yes")] pub drag: bool,
    #[serde(default = "yes")] pub damping: bool,
    #[serde(default = "yes")] pub rotation: bool,
    #[serde(default = "yes")] pub gyroscopic: bool,
    #[serde(default = "yes")] pub external_forces: bool,
    #[serde(default = "yes")] pub collisions: bool,
    #[serde(default = "yes")] pub electromagnetism: bool,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GraphNode {
    pub id: String,
    pub label: String,
    /// Kind of node, e.g. "Concept" or "Equation" (sets its colour).
    #[serde(default)] pub kind: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GraphEdge {
    pub from: String,
    pub to: String,
    #[serde(default)] pub label: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum Emitter { Point([f64; 3]), Box { min: [f64; 3], max: [f64; 3] } }

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind { Vector, Scalar }

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum SurfaceSource { Expr(String), Dataset(String) }

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum MoleculeSource { Smiles(String), Pdb(String) }

/// Whitelisted physics rules; no code (PRD §8.6, §9.3).
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum Rule {
    /// Downward gravitational acceleration, m/s^2.
    Gravity(f64),
    /// Quadratic air drag with this drag coefficient on every movable body.
    Drag { coeff: f64 },
    /// Spring between two bodies: stiffness k (N/m), rest length (m).
    Spring { a: String, b: String, k: f64, rest: f64 },
    /// A rigid massless rod holding two bodies a fixed distance apart (m), e.g. a pendulum.
    Rod { a: String, b: String, length: f64 },
    /// Coulomb force between charged bodies, with this constant (N m^2 / C^2).
    Coulomb { k: f64 },
    /// Bodies collide (contacts; selects the rapier solver), with these default coefficients.
    Collision { restitution: f64, friction: f64 },
    Ode { state: Vec<String>, rhs: Vec<String> },
    Wave { speed: f64, damping: f64 },
    Diffusion { coeff: f64 },
}

impl Rule {
    /// The rule's kind name, as used in `labels`.
    pub fn kind(&self) -> &'static str {
        match self {
            Rule::Gravity(_) => "Gravity", Rule::Drag { .. } => "Drag", Rule::Spring { .. } => "Spring", Rule::Rod { .. } => "Rod",
            Rule::Coulomb { .. } => "Coulomb", Rule::Collision { .. } => "Collision", Rule::Ode { .. } => "Ode",
            Rule::Wave { .. } => "Wave", Rule::Diffusion { .. } => "Diffusion",
        }
    }
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum Param {
    Slider { name: String, #[serde(default)] unit: String, range: (f64, f64), default: f64, #[serde(default)] step: f64 },
    Toggle { name: String, default: bool },
    Choice { name: String, options: Vec<String>, #[serde(default)] default: usize },
}

impl Param {
    pub fn name(&self) -> &str {
        match self { Param::Slider { name, .. } | Param::Toggle { name, .. } | Param::Choice { name, .. } => name }
    }
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum Interaction { DragToThrow(String), Drag(String), Orbit, Scrub, SlicePlane, BrushSelect }

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub text: String,
    #[serde(default)] pub highlight: Option<String>,
    #[serde(default)] pub set_params: BTreeMap<String, f64>,
    #[serde(default)] pub camera: Option<CameraSpec>,
    #[serde(default)] pub wait_for: Option<Event>,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CameraSpec { pub target: [f64; 3], pub yaw_deg: f64, pub pitch_deg: f64, pub distance: f64 }

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum Event { Click(String), ParamChanged(String), Seconds(f64) }

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum Quiz {
    MultipleChoice { question: String, options: Vec<String>, answer: usize },
    Numeric { question: String, answer: f64, tolerance: f64 },
    PredictOutcome { setup: String, observable: String },
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Label {
    pub trust: Trust,
    #[serde(default)] pub provenance: Vec<Provenance>,
}

/// PRD §6.2.7 trust labels.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust { Sourced, Template, Assumed, AiGenerated, /** Read from a scan by OCR: check against the page. */ Ocr }

#[derive(Debug)]
pub enum ParseError { Json(serde_json::Error), Ron(ron::error::SpannedError) }

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self { ParseError::Json(e) => write!(f, "JSON: {e}"), ParseError::Ron(e) => write!(f, "RON: {e}") }
    }
}

impl Session {
    pub fn from_json(text: &str) -> Result<Self, ParseError> { serde_json::from_str(text).map_err(ParseError::Json) }
    /// RON with newtype variants unwrapped, so `Body(id: "ball", ...)` reads as PRD §8.6 writes it.
    pub fn from_ron(text: &str) -> Result<Self, ParseError> {
        ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES)
            .from_str(text)
            .map_err(ParseError::Ron)
    }
    pub fn to_json(&self) -> String { serde_json::to_string_pretty(self).expect("a Session always serialises") }
    /// RON in the same dialect `from_ron` reads.
    pub fn to_ron(&self) -> String {
        let ext = ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES;
        ron::Options::default().with_default_extension(ext)
            .to_string_pretty(self, ron::ser::PrettyConfig::new().extensions(ext)).expect("a Session always serialises")
    }
}

/// The published JSON Schema for the Spec (PRD §6.4.1, §8.6).
pub fn json_schema() -> String {
    schema_text(schemars::schema_for!(Session))
}

/// A published schema as text, keys sorted: the files must not change with the build's serde_json features
/// (`preserve_order` is turned on when the whole workspace is built).
pub fn schema_text(schema: schemars::Schema) -> String {
    let mut v = schema.to_value();
    v.sort_all_objects();
    serde_json::to_string_pretty(&v).expect("schema serialises") + "\n"
}
