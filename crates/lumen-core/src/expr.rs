//! Equations from documents: a parser for a LaTeX subset into an expression tree, and an evaluator
//! (PRD §8.2 "own expression parser"; Concept Graph `equation.ast`, PRD §8.5).
//!
//! Supported: numbers, identifiers with subscripts (`v_0`, `E_{k}`), Greek letters (`\omega`, `\ell`), `+ - * /`,
//! `\cdot`, `\times`, `\pm`, `^` (also `^\circ` degrees), implicit multiplication (`m a`, `2\pi r`), parentheses,
//! brackets and braces, `\left( \right)`, `|x|`, `\frac`/`\tfrac`/`\dfrac`, `{a \over b}`, `\sqrt{x}`, functions
//! (`\sin^2 x` too), accents and font commands (`\mathbf{v}`, `\dot x`, `\hat x`: the letter is kept), `n!`, and
//! chains of relations (`a = b = c`; `\approx`, `:=`, `\le` and the like count as relations).
//! Sums, products, integrals and limits parse (their bounds are skipped) but do not evaluate.
//! Before parsing, `normalize` maps Unicode maths (𝑑, θ, −, ±, ², ˙x) to LaTeX and drops trailing punctuation
//! and equation numbers, as found in PDFs and wiki text.
//! Limits: `f(x)` reads as `f * x` (no user functions); no derivatives or matrices.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Var(String),
    Neg(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Div(Box<Expr>, Box<Expr>),
    Pow(Box<Expr>, Box<Expr>),
    /// sin, cos, tan, exp, ln, log, sqrt
    Func(String, Box<Expr>),
}

/// `lhs = rhs`, or just an expression when the source has no `=`; `also` holds further parts of a chain
/// `lhs = rhs = also[0] = ...`.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub struct Equation {
    pub lhs: Expr,
    pub rhs: Option<Expr>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<Expr>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParseError { pub at: usize, pub message: String }

const FUNCS: &[&str] = &["sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "exp", "ln", "log", "sqrt"];
/// Big operators: bounds (`_{..}^{..}`) are skipped and the operand kept.
const BIG_OPS: &[&str] = &["sum", "prod", "int", "iint", "iiint", "oint", "lim", "max", "min", "sup", "inf"];
/// Accents and font commands: the letter or group inside is what counts.
const WRAPPERS: &[&str] = &["mathbf", "boldsymbol", "bm", "vec", "hat", "widehat", "tilde", "widetilde", "bar", "overline", "dot", "ddot", "dddot",
    "mathcal", "mathsf", "mathit", "mathbb", "mathfrak", "mathtt", "operatorname", "underline", "check", "breve", "acute", "grave", "textbf", "textit"];
/// Letter-like constants and symbols kept as variables.
const SYMBOLS: &[&str] = &["ell", "hbar", "partial", "infty", "nabla", "imath", "jmath"];
const GREEK: &[&str] = &["alpha", "beta", "gamma", "delta", "epsilon", "varepsilon", "zeta", "eta", "theta", "vartheta", "iota", "kappa",
    "lambda", "mu", "nu", "xi", "rho", "sigma", "tau", "upsilon", "phi", "varphi", "chi", "psi", "omega",
    "Gamma", "Delta", "Theta", "Lambda", "Xi", "Sigma", "Phi", "Psi", "Omega"];
/// Commands that only affect spacing or sizing.
const IGNORED: &[&str] = &["left", "right", ",", ";", ":", "!", " ", "quad", "qquad", "displaystyle", "textstyle", "big", "Big", "bigg", "Bigg",
    "bigl", "bigr", "Bigl", "Bigr", "biggl", "biggr", "mathrm", "text", "rm", "limits", "nolimits", "mathop", "ldots", "cdots", "dots", "prime"];
/// Relations that join the parts of a chain like `=`.
const RELATIONS: &[&str] = &["approx", "equiv", "simeq", "cong", "propto", "sim", "le", "leq", "ge", "geq", "ll", "gg", "ne", "neq",
    "Rightarrow", "Leftrightarrow", "implies", "iff", "lesssim", "gtrsim", "doteq"];

/// Map Unicode maths and common PDF/wiki debris to the LaTeX subset: mathematical italic and bold letters
/// (𝑑, 𝜃), Greek letters, − – ± × · ∆ √ ∞ ² ³ °, dot accents written before the letter (`m¨x` in PDF text),
/// combining arrows; drop alignment `&`, `~`, trailing punctuation and a trailing equation number `(12)`.
pub fn normalize(src: &str) -> String {
    const GREEK_UNI: &[(char, &str)] = &[('α', "alpha"), ('β', "beta"), ('γ', "gamma"), ('δ', "delta"), ('ε', "epsilon"), ('ϵ', "epsilon"), ('ζ', "zeta"),
        ('η', "eta"), ('θ', "theta"), ('ϑ', "theta"), ('ι', "iota"), ('κ', "kappa"), ('λ', "lambda"), ('μ', "mu"), ('µ', "mu"), ('ν', "nu"), ('ξ', "xi"),
        ('π', "pi"), ('ρ', "rho"), ('σ', "sigma"), ('τ', "tau"), ('υ', "upsilon"), ('φ', "phi"), ('ϕ', "phi"), ('χ', "chi"), ('ψ', "psi"), ('ω', "omega"),
        ('Γ', "Gamma"), ('Δ', "Delta"), ('∆', "Delta"), ('Θ', "Theta"), ('Λ', "Lambda"), ('Ξ', "Xi"), ('Σ', "Sigma"), ('Φ', "Phi"), ('Ψ', "Psi"),
        ('Ω', "Omega"), ('Ω', "Omega"), ('ℓ', "ell"), ('ℏ', "hbar"), ('∂', "partial"), ('∞', "infty"), ('∇', "nabla")];
    // Mathematical alphanumeric letters (U+1D400 block): 13 Latin alphabets of 52, then Greek.
    let math_letter = |c: char| -> Option<String> {
        let u = c as u32;
        if (0x1D400..0x1D6A4).contains(&u) {
            let k = (u - 0x1D400) % 52;
            return Some(((if k < 26 { b'A' + k as u8 } else { b'a' + (k - 26) as u8 }) as char).to_string());
        }
        if (0x1D6A8..0x1D7CC).contains(&u) {
            const G: &str = "ABΓΔEZHΘIKΛMNΞOΠPΘΣTΥΦXΨΩ∇αβγδεζηθικλμνξοπρςστυφχψω∂ϵϑϰϕϱϖ";
            let k = ((u - 0x1D6A8) % 58) as usize;
            return G.chars().nth(k).map(|g| GREEK_UNI.iter().find(|(c, _)| *c == g).map_or(g.to_string(), |(_, n)| format!("\\{n} ")));
        }
        if (0x1D7CE..=0x1D7FF).contains(&u) { return Some(((b'0' + ((u - 0x1D7CE) % 10) as u8) as char).to_string()); }
        None
    };
    let mut out = String::with_capacity(src.len());
    let mut bra = false;
    for c in src.chars() {
        if let Some(m) = math_letter(c) { out.push_str(&m); continue; }
        if let Some((_, n)) = GREEK_UNI.iter().find(|(g, _)| *g == c) { out.push_str(&format!("\\{n} ")); continue; }
        match c {
            '−' | '–' | '—' => out.push('-'),
            '±' => out.push_str("\\pm "),
            '×' => out.push_str("\\times "),
            '·' | '⋅' => out.push_str("\\cdot "),
            '√' => out.push_str("\\sqrt "),
            '²' => out.push_str("^2"), '³' => out.push_str("^3"), '¹' => out.push_str("^1"),
            '°' => out.push_str("^\\circ "),
            '≈' => out.push_str("\\approx "), '≤' => out.push_str("\\le "), '≥' => out.push_str("\\ge "), '≠' => out.push_str("\\ne "),
            '∝' => out.push_str("\\propto "), '≡' => out.push_str("\\equiv "), '→' => out.push_str("\\to "), '⇒' => out.push_str("\\Rightarrow "),
            '˙' | '¨' | 'ˆ' | '˜' | '¯' | '\u{20D7}' | '\u{0307}' | '\u{0308}' | '\u{0302}' | '\u{0303}' | '\u{0304}' | '\'' | '′' | '″' | '&' => {}
            '~' | '\u{00A0}' | '\u{2009}' | '\u{200A}' | '\u{2061}' | '\u{2062}' => out.push(' '),
            '[' => out.push('('), ']' => out.push(')'),
            // Kets and bras become brackets (|v> -> (v), <u| -> (u)): bars would be ambiguous with absolute values.
            '⟩' | '〉' => { if let Some(i) = out.rfind('|') { out.replace_range(i..i + 1, "("); } out.push(')'); }
            '⟨' | '〈' => { out.push('('); bra = true; }
            '|' if bra => { out.push(')'); bra = false; }
            // Small circles (composition, PDF bullets) read as spaces.
            '◦' | '∘' | '•' => out.push(' '),
            '∥' | '∣' | '‖' => out.push('|'),
            // A conjugate or adjoint star carries no symbol of its own; big operators by name.
            '∗' | '†' => {}
            '∑' => out.push_str("\\sum "), '∏' => out.push_str("\\prod "), '∫' => out.push_str("\\int "), '∮' => out.push_str("\\oint "),
            _ => out.push(c),
        }
    }
    // Scripts left empty once primes are dropped (`\alpha^{′′}` -> `\alpha^{}`) mean nothing.
    while out.contains("^{}") || out.contains("_{}") { out = out.replace("^{}", "").replace("_{}", ""); }
    // Empty brackets left where a PDF's fraction pieces were lifted out, and leading punctuation, mean nothing.
    while out.contains("()") || out.contains("( )") { out = out.replace("( )", "").replace("()", ""); }
    // A norm drawn as doubled bars (‖x‖ as ||x||) reads as one pair; a root whose argument was lost is dropped.
    while out.contains("||") { out = out.replace("||", "|"); }
    for junk in ["\\sqrt ,", "\\sqrt )", "\\sqrt .", "\\sqrt  ,"] { out = out.replace(junk, &junk["\\sqrt".len()..]); }
    let out = out.trim_start_matches([',', ';', '.', ' ']).to_string();
    let mut s = out.replace("\\tfrac", "\\frac").replace("\\dfrac", "\\frac").replace("\\left|", "|").replace("\\right|", "|")
        .replace("\\|", "|").replace("\\lvert", "|").replace("\\rvert", "|").replace("\\lVert", "|").replace("\\rVert", "|").replace(":=", "=")
        .replace("\\left[", "(").replace("\\right]", ")").replace("\\left\\{", "(").replace("\\right\\}", ")").replace("\\left.", "").replace("\\right.", "")
        .replace("\\left\\langle", "(").replace("\\right\\rangle", ")").replace("\\langle", "(").replace("\\rangle", ")")
        .replace("\\left\\vert", "|").replace("\\right\\vert", "|").replace("\\vert", "|").replace("\\Vert", "|");
    // Function names written as plain words (PDF text: "2d sin θ = nλ") become commands.
    for f in ["arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "sin", "cos", "tan", "exp", "ln", "log"] {
        let mut out = String::with_capacity(s.len());
        let mut rest = s.as_str();
        while let Some(i) = rest.find(f) {
            let before = rest[..i].chars().next_back();
            let after = rest[i + f.len()..].chars().next();
            let standalone = !before.is_some_and(|c| c.is_alphabetic() || c == '\\') && !after.is_some_and(|c| c.is_alphabetic());
            out.push_str(&rest[..i]);
            out.push_str(if standalone { "\\" } else { "" });
            out.push_str(f);
            if standalone { out.push(' '); }
            rest = &rest[i + f.len()..];
        }
        out.push_str(rest);
        s = out;
    }
    // Trailing punctuation, spacing and an equation number like "(12)" or ", (3a)".
    loop {
        let t = s.trim_end();
        let t = match ["\\,", "\\;", "\\ ", "\\quad", "\\!"].iter().find_map(|sfx| t.strip_suffix(sfx)) {
            Some(rest) => rest,
            // one punctuation mark at a time, never the comma of a `\,`
            None if t.ends_with([',', '.', ';', ':']) && !t[..t.len() - 1].ends_with('\\') => &t[..t.len() - 1],
            None => t,
        };
        let t = match t.rfind('(') {
            Some(i) if t.ends_with(')') && i > 0 && t[i + 1..t.len() - 1].chars().all(|c| c.is_ascii_alphanumeric()) && t[i + 1..].starts_with(|c: char| c.is_ascii_digit())
                && t[..i].ends_with([' ', ',']) => t[..i].trim_end(),
            _ => t,
        };
        if t.len() == s.len() { break; }
        s = t.to_string();
    }
    // A whole equation in parentheses: "(g = g_0)".
    if s.starts_with('(') && s.ends_with(')') && s.contains('=') {
        let inner = &s[1..s.len() - 1];
        let mut depth = 0i32;
        if inner.chars().all(|c| { depth += (c == '(') as i32 - (c == ')') as i32; depth >= 0 }) && depth == 0 { s = inner.to_string(); }
    }
    s
}

#[derive(Clone, Debug, PartialEq)]
enum Tok { Num(f64), Ident(String), Cmd(String), Op(char) }

fn tokenize(src: &str) -> Result<Vec<(usize, Tok)>, ParseError> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() { i += 1; continue; }
        if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let start = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') { i += 1; }
            let s: String = c[start..i].iter().collect();
            out.push((start, Tok::Num(s.parse().map_err(|_| ParseError { at: start, message: format!("bad number {s:?}") })?)));
        } else if ch.is_alphabetic() {
            out.push((i, Tok::Ident(ch.to_string())));
            i += 1;
        } else if ch == '\\' {
            let start = i;
            i += 1;
            let name: String = if c.get(i).is_some_and(|x| x.is_alphabetic()) {
                let s = i;
                while i < c.len() && c[i].is_alphabetic() { i += 1; }
                c[s..i].iter().collect()
            } else {
                i += 1;
                c.get(i - 1).map(|x| x.to_string()).unwrap_or_default()
            };
            out.push((start, Tok::Cmd(name)));
        } else if "+-*/^_=(){}|!<>,".contains(ch) {
            out.push((i, Tok::Op(ch)));
            i += 1;
        } else {
            return Err(ParseError { at: i, message: format!("unsupported character {ch:?}") });
        }
    }
    Ok(out)
}

struct Parser { toks: Vec<(usize, Tok)>, pos: usize, depth: usize, /** Open |...| pairs: inside one a bar closes it. */ abs: usize }

/// Input limits: documents are untrusted, and the parser and evaluator are recursive.
pub const MAX_SOURCE_BYTES: usize = 4000;
const MAX_NESTING: usize = 200;

impl Parser {
    fn peek(&self) -> Option<&Tok> { self.toks.get(self.pos).map(|t| &t.1) }
    fn at(&self) -> usize { self.toks.get(self.pos).map(|t| t.0).unwrap_or(usize::MAX) }
    fn err<T>(&self, message: impl Into<String>) -> Result<T, ParseError> { Err(ParseError { at: self.at(), message: message.into() }) }
    fn eat(&mut self, op: char) -> bool {
        if self.peek() == Some(&Tok::Op(op)) { self.pos += 1; true } else { false }
    }
    fn expect(&mut self, op: char) -> Result<(), ParseError> {
        if self.eat(op) { Ok(()) } else { self.err(format!("expected '{op}'")) }
    }
    fn skip_ignored(&mut self) {
        while let Some(Tok::Cmd(c)) = self.peek() {
            if !IGNORED.contains(&c.as_str()) { break; }
            let is_text = c == "mathrm" || c == "text";
            self.pos += 1;
            if is_text && self.peek() == Some(&Tok::Op('{')) {
                // \mathrm{d} and \text{...}: keep the letters as an identifier group, handled by the caller.
                break;
            }
        }
    }

    fn relation(&mut self) -> bool {
        match self.peek() {
            Some(Tok::Op('=' | '<' | '>')) => { self.pos += 1; self.eat('='); true }
            Some(Tok::Cmd(c)) if RELATIONS.contains(&c.as_str()) => { self.pos += 1; true }
            _ => false,
        }
    }

    fn equation(&mut self) -> Result<Equation, ParseError> {
        let lhs = self.expr()?;
        let mut parts = Vec::new();
        while self.relation() { parts.push(self.expr()?); }
        // `x = 0, \pm 1, \pm 2, \ldots` or `a = b, c = d`: keep the first relation, ignore the list after the comma.
        if self.peek() == Some(&Tok::Op(',')) { self.pos = self.toks.len(); }
        if self.pos < self.toks.len() { return self.err("unexpected input after the expression"); }
        let mut parts = parts.into_iter();
        Ok(Equation { lhs, rhs: parts.next(), also: parts.collect() })
    }

    fn expr(&mut self) -> Result<Expr, ParseError> {
        let mut e = if matches!(self.peek(), Some(Tok::Cmd(c)) if c == "pm" || c == "mp") { self.pos += 1; self.term()? } else { self.term()? };
        loop {
            self.skip_ignored();
            if self.eat('+') { e = Expr::Add(Box::new(e), Box::new(self.term()?)); }
            else if self.eat('-') { e = Expr::Sub(Box::new(e), Box::new(self.term()?)); }
            else if matches!(self.peek(), Some(Tok::Cmd(c)) if c == "pm" || c == "mp") { self.pos += 1; e = Expr::Add(Box::new(e), Box::new(self.term()?)); } // ± reads as + (one branch)
            else if matches!(self.peek(), Some(Tok::Cmd(c)) if c == "over") { self.pos += 1; return Ok(Expr::Div(Box::new(e), Box::new(self.expr()?))); }
            else { return Ok(e); }
        }
    }

    fn starts_factor(&self) -> bool {
        match self.peek() {
            Some(Tok::Num(_) | Tok::Ident(_)) | Some(Tok::Op('(' | '{')) => true,
            // Outside an absolute value a bar can only open one (`r^3 |R_2 - R_1|`).
            Some(Tok::Op('|')) => self.abs == 0,
            Some(Tok::Cmd(c)) => !matches!(c.as_str(), "cdot" | "times" | "over" | "pm" | "mp") && !RELATIONS.contains(&c.as_str()),
            _ => false,
        }
    }

    fn term(&mut self) -> Result<Expr, ParseError> {
        let mut e = self.unary()?;
        loop {
            self.skip_ignored();
            let explicit = match self.peek() {
                Some(Tok::Op('*')) => Some(true),
                Some(Tok::Op('/')) => Some(false),
                Some(Tok::Cmd(c)) if c == "cdot" || c == "times" => Some(true),
                _ => None,
            };
            if let Some(mul) = explicit {
                self.pos += 1;
                let r = self.unary()?;
                e = if mul { Expr::Mul(Box::new(e), Box::new(r)) } else { Expr::Div(Box::new(e), Box::new(r)) };
            } else if self.starts_factor() {
                e = Expr::Mul(Box::new(e), Box::new(self.power()?)); // implicit multiplication
            } else {
                return Ok(e);
            }
        }
    }

    /// Run a recursive step, refusing input nested more than MAX_NESTING deep (a stack-overflow guard).
    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, ParseError>) -> Result<T, ParseError> {
        self.depth += 1;
        if self.depth > MAX_NESTING { return Err(ParseError { at: self.pos, message: format!("nested more than {MAX_NESTING} deep") }); }
        let r = f(self);
        self.depth -= 1;
        r
    }

    fn unary(&mut self) -> Result<Expr, ParseError> {
        self.nested(|p| {
            if p.eat('-') { return Ok(Expr::Neg(Box::new(p.unary()?))); }
            if p.eat('+') { return p.unary(); }
            p.power()
        })
    }

    fn power(&mut self) -> Result<Expr, ParseError> {
        let mut base = self.primary()?;
        if self.eat('!') { base = Expr::Func("factorial".into(), Box::new(base)); }
        if self.eat('^') {
            if matches!(self.peek(), Some(Tok::Cmd(c)) if c == "circ") { self.pos += 1; return Ok(Expr::Mul(Box::new(base), Box::new(Expr::Num(std::f64::consts::PI / 180.0)))); }
            if self.peek() == Some(&Tok::Op('{')) && matches!(self.toks.get(self.pos + 1).map(|t| &t.1), Some(Tok::Cmd(c)) if c == "circ") {
                self.pos += 3; return Ok(Expr::Mul(Box::new(base), Box::new(Expr::Num(std::f64::consts::PI / 180.0)))); // ^{\circ}
            }
            let exponent = self.group_or_atom()?;
            // `x^{2}_{i}`: a subscript after the power belongs to the base, as in `x_{i}^{2}`.
            if self.peek() == Some(&Tok::Op('_')) {
                self.pos += 1;
                let sub = self.subscript()?;
                if let Expr::Var(v) = &mut base && !v.contains('_') { v.push('_'); v.push_str(&sub); }
            }
            return Ok(Expr::Pow(Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    /// Skip `_{..}` and `^{..}` bounds after a big operator.
    fn skip_bounds(&mut self) -> Result<(), ParseError> {
        while self.eat('_') || self.eat('^') { self.subscript()?; }
        Ok(())
    }

    /// The argument of `^`, `_`, `\frac`, `\sqrt`: a braced group or a single atom.
    fn group_or_atom(&mut self) -> Result<Expr, ParseError> {
        if self.eat('{') { let e = self.expr()?; self.expect('}')?; Ok(e) }
        else if self.eat('-') { Ok(Expr::Neg(Box::new(self.primary()?))) }
        else { self.primary() }
    }

    /// Subscript text, e.g. `_0`, `_{max}`, `_{k}`.
    fn subscript(&mut self) -> Result<String, ParseError> {
        let mut s = String::new();
        if self.eat('{') {
            while let Some(t) = self.peek().cloned() {
                match t {
                    Tok::Op('}') => { self.pos += 1; return Ok(s); }
                    Tok::Num(n) => s.push_str(&fmt_num(n)),
                    Tok::Ident(c) => s.push_str(&c),
                    Tok::Cmd(c) => s.push_str(&c),
                    Tok::Op(o) => s.push(o),
                }
                self.pos += 1;
            }
            self.err("unclosed subscript")
        } else {
            match self.peek().cloned() {
                Some(Tok::Num(n)) => { self.pos += 1; Ok(fmt_num(n)) }
                Some(Tok::Ident(c)) => { self.pos += 1; Ok(c) }
                // `k_\mathsf{B}`, `P_\text{mech}`: the font command's group is the subscript
                Some(Tok::Cmd(c)) if WRAPPERS.contains(&c.as_str()) || c == "mathrm" || c == "text" || c == "rm" => { self.pos += 1; self.subscript() }
                Some(Tok::Cmd(c)) => { self.pos += 1; Ok(c) }
                _ => self.err("expected a subscript"),
            }
        }
    }

    fn primary(&mut self) -> Result<Expr, ParseError> { self.nested(|p| p.primary_inner()) }

    fn primary_inner(&mut self) -> Result<Expr, ParseError> {
        self.skip_ignored();
        // A script with no base (its base was lost, e.g. in a PDF's text layer): skip it and read what follows.
        while matches!(self.peek(), Some(Tok::Op('^' | '_'))) && matches!(self.toks.get(self.pos + 1).map(|t| &t.1), Some(Tok::Op('{')) | Some(Tok::Num(_)) | Some(Tok::Ident(_))) {
            self.pos += 1;
            self.subscript()?;
            self.skip_ignored();
        }
        let Some(t) = self.peek().cloned() else { return self.err("unexpected end of input") };
        self.pos += 1;
        let mut e = match t {
            Tok::Num(n) => return Ok(Expr::Num(n)),
            // Groups may carry a subscript, e.g. `(\partial U / \partial S)_{V,N}`: it is skipped below.
            Tok::Op('(') => {
                // `W(x, t)`: argument lists are kept as a product so every symbol counts (they do not evaluate as calls).
                let mut e = self.expr()?;
                while self.eat(',') { e = Expr::Mul(Box::new(e), Box::new(self.expr()?)); }
                self.skip_ignored(); self.expect(')')?; e
            }
            Tok::Op('|') => { self.abs += 1; let e = self.expr(); self.abs -= 1; let e = e?; self.skip_ignored(); self.expect('|')?; Expr::Func("abs".into(), Box::new(e)) }
            Tok::Op('{') => { let e = self.expr()?; self.expect('}')?; e }
            Tok::Ident(name) => Expr::Var(name),
            Tok::Cmd(c) if c == "frac" => {
                let (n, d) = (self.group_or_atom()?, self.group_or_atom()?);
                return Ok(Expr::Div(Box::new(n), Box::new(d)));
            }
            Tok::Cmd(c) if c == "pi" => return Ok(Expr::Num(std::f64::consts::PI)),
            Tok::Cmd(c) if FUNCS.contains(&c.as_str()) => {
                if c == "sqrt" && self.eat_optional_index() { /* \sqrt[n]{x}: the index is skipped */ }
                // \sin^2 x = (\sin x)^2
                let exponent = if c != "sqrt" && self.eat('^') { Some(self.group_or_atom()?) } else { None };
                let arg = if c == "sqrt" { self.group_or_atom()? } else { self.power()? };
                let f = Expr::Func(c, Box::new(arg));
                return Ok(match exponent { Some(p) => Expr::Pow(Box::new(f), Box::new(p)), None => f });
            }
            Tok::Cmd(c) if BIG_OPS.contains(&c.as_str()) => {
                self.skip_bounds()?;
                return Ok(Expr::Func(c, Box::new(self.power()?)));
            }
            Tok::Cmd(c) if WRAPPERS.contains(&c.as_str()) => self.group_or_atom()?,
            Tok::Cmd(c) if GREEK.contains(&c.as_str()) || SYMBOLS.contains(&c.as_str()) => Expr::Var(c),
            Tok::Cmd(c) => { self.pos -= 1; return self.err(format!("unsupported command \\{c}")); }
            Tok::Op(o) => { self.pos -= 1; return self.err(format!("unexpected '{o}'")); }
        };
        if self.eat('_') {
            let sub = self.subscript()?;
            if let Expr::Var(name) = &mut e { *name = format!("{name}_{sub}"); }
        }
        Ok(e)
    }

    /// `[n]` after `\sqrt` (brackets arrive as parentheses after `normalize`).
    fn eat_optional_index(&mut self) -> bool {
        if self.peek() != Some(&Tok::Op('(')) { return false; }
        let save = self.pos;
        self.pos += 1;
        if self.expr().is_ok() && self.eat(')') && self.peek() == Some(&Tok::Op('{')) { true } else { self.pos = save; false }
    }
}

fn fmt_num(n: f64) -> String { if n.fract() == 0.0 { format!("{}", n as i64) } else { n.to_string() } }

/// The words a formula is spoken with, in the interface language.
#[derive(Clone, Debug)]
pub struct MathWords { pub plus: String, pub minus: String, pub over: String, pub squared: String, pub cubed: String, pub power: String, pub sqrt: String, pub of: String, pub sub: String, pub pi: String }

impl MathWords {
    pub fn english() -> Self {
        let w = |s: &str| s.to_string();
        Self { plus: w("plus"), minus: w("minus"), over: w("over"), squared: w("squared"), cubed: w("cubed"), power: w("to the power"), sqrt: w("square root of"), of: w("of"), sub: w("sub"), pi: w("pi") }
    }
}

/// An equation read aloud (screen readers say "backslash alpha" for raw LaTeX): `\frac{dx}{dt} = \alpha x - \beta x y`
/// -> "dx/dt = alpha x minus beta x y". Unparsable sources lose their backslashes and braces instead.
pub fn speak(src: &str) -> String { speak_in(src, &MathWords::english()) }

/// [`speak`] with the words of another language.
pub fn speak_in(src: &str, w: &MathWords) -> String {
    let Ok(eq) = parse(src) else {
        let plain: String = src.chars().filter(|c| !matches!(c, '\\' | '{' | '}' | '$')).collect();
        return plain.split_whitespace().collect::<Vec<_>>().join(" ");
    };
    std::iter::once(&eq.lhs).chain(&eq.rhs).chain(&eq.also).map(|e| say(e, w)).collect::<Vec<_>>().join(" = ")
}

/// Text with `$...$` / `$$...$$` maths in it, each formula spoken as by [`speak`].
pub fn speak_text(text: &str) -> String { speak_text_in(text, &MathWords::english()) }

pub fn speak_text_in(text: &str, w: &MathWords) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(start) = rest.find('$') {
        out.push_str(&rest[..start]);
        let delim = if rest[start..].starts_with("$$") { "$$" } else { "$" };
        let body = &rest[start + delim.len()..];
        let Some(end) = body.find(delim) else { return out + &rest[start..]; }; // an unclosed `$` (a price): keep the text
        out.push_str(&speak_in(body[..end].trim(), w));
        rest = &body[end + delim.len()..];
    }
    out + rest
}

fn say(e: &Expr, w: &MathWords) -> String {
    let group = |x: &Expr| match x { Expr::Add(..) | Expr::Sub(..) => format!("({})", say(x, w)), _ => say(x, w) };
    match e {
        Expr::Num(n) if (n - std::f64::consts::PI).abs() < 1e-12 => w.pi.clone(),
        Expr::Num(n) if (n - std::f64::consts::E).abs() < 1e-12 => "e".into(),
        Expr::Num(n) => fmt_num(*n),
        Expr::Var(v) => match v.split_once('_') { Some((base, sub)) => format!("{base} {} {sub}", w.sub), None => v.clone() },
        Expr::Neg(x) => format!("{} {}", w.minus, group(x)),
        Expr::Add(a, b) => format!("{} {} {}", say(a, w), w.plus, say(b, w)),
        Expr::Sub(a, b) => format!("{} {} {}", say(a, w), w.minus, group(b)),
        Expr::Mul(a, b) => format!("{} {}", group(a), group(b)),
        Expr::Div(a, b) => {
            // A derivative `dx/dt` keeps its usual spoken form; anything else is "a over b".
            let d = |x: &Expr| match x { Expr::Mul(p, q) if **p == Expr::Var("d".into()) => match &**q { Expr::Var(v) => Some(v.clone()), _ => None }, _ => None };
            match (d(a), d(b)) { (Some(x), Some(t)) => format!("d{x}/d{t}"), _ => format!("{} {} {}", group(a), w.over, group(b)) }
        }
        Expr::Pow(b, p) => match &**p {
            Expr::Num(n) if *n == 2.0 => format!("{} {}", group(b), w.squared),
            Expr::Num(n) if *n == 3.0 => format!("{} {}", group(b), w.cubed),
            _ => format!("{} {} {}", group(b), w.power, group(p)),
        },
        Expr::Func(f, x) if f == "sqrt" => format!("{} {}", w.sqrt, group(x)),
        Expr::Func(f, x) => format!("{f} {} {}", w.of, group(x)),
    }
}

pub fn parse(src: &str) -> Result<Equation, ParseError> {
    if src.len() > MAX_SOURCE_BYTES { return Err(ParseError { at: 0, message: format!("longer than {MAX_SOURCE_BYTES} bytes") }); }
    let toks = tokenize(&normalize(src))?;
    if toks.is_empty() { return Err(ParseError { at: 0, message: "empty expression".into() }); }
    Parser { toks, pos: 0, depth: 0, abs: 0 }.equation()
}

/// The symbols of an equation the parser cannot read (garbled text layers): single letters and Greek, symbol and
/// function names, outside subscripts (as the parsed form would give them, subscripts dropped). Never used to
/// simulate or plot; it lets an unparsed equation still link to its variables.
pub fn lenient_symbols(src: &str) -> BTreeSet<String> {
    let c: Vec<char> = normalize(src).chars().collect();
    let mut out = BTreeSet::new();
    let mut i = 0;
    // Skip a script: a braced group (balanced) or one token.
    let skip = |i: &mut usize| {
        if c.get(*i) == Some(&'{') {
            let mut depth = 0;
            while *i < c.len() { match c[*i] { '{' => depth += 1, '}' => { depth -= 1; if depth == 0 { *i += 1; return; } } _ => {} } *i += 1; }
        } else if c.get(*i) == Some(&'\\') {
            *i += 1;
            while *i < c.len() && c[*i].is_alphabetic() { *i += 1; }
        } else { *i += 1; }
    };
    while i < c.len() {
        match c[i] {
            '_' => { i += 1; skip(&mut i); }
            '\\' => {
                i += 1;
                let start = i;
                while i < c.len() && c[i].is_alphabetic() { i += 1; }
                let name: String = c[start..i].iter().collect();
                if GREEK.contains(&name.as_str()) || SYMBOLS.contains(&name.as_str()) || FUNCS.contains(&name.as_str()) { out.insert(name); }
                if i == start { i += 1; }
            }
            ch if ch.is_alphabetic() => { out.insert(ch.to_string()); i += 1; }
            _ => i += 1,
        }
    }
    out
}

impl Expr {
    /// Every variable name used.
    pub fn variables(&self, out: &mut BTreeSet<String>) {
        match self {
            Expr::Num(_) => {}
            Expr::Var(v) => { out.insert(v.clone()); }
            Expr::Neg(a) | Expr::Func(_, a) => a.variables(out),
            Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => { a.variables(out); b.variables(out); }
        }
    }

    /// Evaluate with these variable values.
    pub fn eval(&self, vars: &BTreeMap<String, f64>) -> Result<f64, String> {
        Ok(match self {
            Expr::Num(n) => *n,
            Expr::Var(v) => *vars.get(v).ok_or_else(|| format!("no value for {v}"))?,
            Expr::Neg(a) => -a.eval(vars)?,
            Expr::Add(a, b) => a.eval(vars)? + b.eval(vars)?,
            Expr::Sub(a, b) => a.eval(vars)? - b.eval(vars)?,
            Expr::Mul(a, b) => a.eval(vars)? * b.eval(vars)?,
            Expr::Div(a, b) => a.eval(vars)? / b.eval(vars)?,
            Expr::Pow(a, b) => a.eval(vars)?.powf(b.eval(vars)?),
            Expr::Func(f, a) => {
                let x = a.eval(vars)?;
                match f.as_str() {
                    "sin" => x.sin(), "cos" => x.cos(), "tan" => x.tan(), "cot" => 1.0 / x.tan(), "sec" => 1.0 / x.cos(), "csc" => 1.0 / x.sin(),
                    "arcsin" => x.asin(), "arccos" => x.acos(), "arctan" => x.atan(), "sinh" => x.sinh(), "cosh" => x.cosh(), "tanh" => x.tanh(),
                    "exp" => x.exp(), "ln" => x.ln(), "log" => x.log10(), "sqrt" => x.sqrt(), "abs" => x.abs(),
                    _ => return Err(format!("cannot evaluate {f}")),
                }
            }
        })
    }
}

impl Equation {
    pub fn variables(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        self.lhs.variables(&mut out);
        if let Some(r) = &self.rhs { r.variables(&mut out); }
        for e in &self.also { e.variables(&mut out); }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> { pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect() }
    fn rhs(src: &str) -> Expr { parse(src).unwrap().rhs.unwrap() }

    /// Screen readers read raw LaTeX symbol by symbol, so the scene description speaks formulas in words.
    #[test]
    fn formulas_are_spoken_in_words() {
        assert_eq!(speak(r"\frac{dx}{dt} = \alpha x - \beta x y,"), "dx/dt = alpha x minus beta x y");
        assert_eq!(speak(r"-\gamma y + \delta x y"), "minus gamma y plus delta x y");
        assert_eq!(speak(r"T = 2\pi\sqrt{L/g}"), "T = 2 pi square root of L over g");
        assert_eq!(speak(r"x = x_0 + v_{0} t + \frac{1}{2} a t^2"), "x = x sub 0 plus v sub 0 t plus 1 over 2 a t squared");
        assert_eq!(speak(r"F = -k (x - x_0)"), "F = minus k (x minus x sub 0)");
        assert_eq!(speak(r"\oops{"), "oops", "unparsable: backslashes and braces dropped");
        assert_eq!(speak_text(r"This runs $\frac{dx}{dt} = \alpha x$ and $$E = m c^2$$ here; costs $5"), "This runs dx/dt = alpha x and E = m c squared here; costs $5");
        for s in [speak_text(r"$\frac{dx}{dt} = \alpha x - \beta x y,$"), speak(r"\sin(\omega t)^3")] { assert!(!s.contains(['\\', '{', '}', '$']), "{s}"); }
    }

    #[test]
    fn scripts_in_either_order_empty_scripts_and_lost_bases() {
        assert_eq!(parse("K q_{i} = Ω^{2}_{i} q_{i}").unwrap().variables(), ["K", "Omega_i", "q_i"].iter().map(|s| s.to_string()).collect());
        assert!(parse(r"L = \alpha^{′′} (\omega - Ω)").is_ok(), "an empty script after dropping primes");
        assert!(parse(r"^{2}\nabla^{2} u = 0").is_ok(), "a script whose base was lost");
        assert!(parse("ω |v⟩ = H |v⟩").is_ok(), "kets");
        assert!(parse("Q◦ = 4 k a U_0").is_ok());
        assert!(parse("P = r^3 ‖R_2 - R_1‖").is_ok(), "{:?}", parse("P = r^3 ‖R_2 - R_1‖"));
        assert!(parse("j = \\frac{2U}{a} \\sqrt , ").is_ok(), "{:?}", parse("j = \\frac{2U}{a} \\sqrt , "));
        assert!(parse("S^{T} a_{n}^{∗} = s_n a_n").is_ok() && parse("V = ∑ F_i ⋅ r_i").is_ok());
        assert!(parse(", D_s = \\frac{G L}{3}").is_ok() && parse("R = \\frac{E}{k} ( ) F").is_ok() && parse("r = ‖R_2 - R_1‖").is_ok());
    }

    #[test]
    fn newtons_second_law_and_kinematics() {
        let e = parse("F = m a").unwrap();
        assert_eq!(e.lhs, Expr::Var("F".into()));
        assert_eq!(e.variables(), ["F", "a", "m"].iter().map(|s| s.to_string()).collect());
        assert_eq!(rhs("v = v_0 + a t").eval(&vars(&[("v_0", 2.0), ("a", 3.0), ("t", 4.0)])).unwrap(), 14.0);
    }

    #[test]
    fn fractions_powers_and_precedence() {
        let ke = rhs(r"E_{k} = \frac{1}{2} m v^2");
        assert_eq!(ke.eval(&vars(&[("m", 2.0), ("v", 3.0)])).unwrap(), 9.0);
        assert_eq!(rhs("y = 2 + 3 * 4 ^ 2").eval(&BTreeMap::new()).unwrap(), 50.0);
        assert_eq!(rhs("y = -x^2").eval(&vars(&[("x", 3.0)])).unwrap(), -9.0, "power binds tighter than minus");
        assert_eq!(rhs(r"y = 2^{1+2}").eval(&BTreeMap::new()).unwrap(), 8.0);
    }

    #[test]
    fn greek_functions_and_spacing_commands() {
        let x = rhs(r"x = A \cos\left(\omega t + \phi\right)");
        let v = x.eval(&vars(&[("A", 2.0), ("omega", std::f64::consts::PI), ("t", 1.0), ("phi", 0.0)])).unwrap();
        assert!((v + 2.0).abs() < 1e-12);
        let period = rhs(r"T = 2\pi \sqrt{\frac{L}{g}}");
        assert!((period.eval(&vars(&[("L", 9.81), ("g", 9.81)])).unwrap() - 2.0 * std::f64::consts::PI).abs() < 1e-12);
        assert_eq!(rhs(r"p = m \cdot v").eval(&vars(&[("m", 2.0), ("v", 5.0)])).unwrap(), 10.0);
    }

    #[test]
    fn errors_point_at_the_problem() {
        let e = parse(r"x = \mathscr f").unwrap_err();
        assert!(e.message.contains("\\mathscr"), "{e:?}");
        assert!(parse("x = (a + b").is_err());
        assert!(parse("").is_err());
        assert!(parse("a = b +").is_err());
    }

    fn syms(src: &str) -> Vec<String> { parse(src).unwrap_or_else(|e| panic!("{src}: {}", e.message)).variables().into_iter().collect() }

    /// Forms found in the eval corpus (Wikipedia LaTeX and PDF text layers).
    #[test]
    fn real_world_latex_from_the_corpus() {
        assert_eq!(syms(r"\sin\theta_i + \sin\theta_m = \frac{m\lambda}{d},"), ["d", "lambda", "m", "theta_i", "theta_m"], "trailing comma");
        let chain = parse(r"\frac{\sin\theta_1}{\sin\theta_2} =\frac{v_1}{v_2}=\frac{n_2}{n_1} \,.").unwrap();
        assert_eq!(chain.also.len(), 1, "a = b = c keeps every part");
        assert!(chain.variables().contains("n_1"));
        assert_eq!(syms(r"\mathbf{v}_0 = v_{0x}\mathbf{\hat x} + v_{0y}\mathbf{\hat y}"), ["v_0", "v_0x", "v_0y", "x", "y"]);
        assert_eq!(syms(r"\frac{d^2\theta}{dt^2}+\frac{g}{\ell} \theta=0."), ["d", "ell", "g", "t", "theta"]);
        assert_eq!(syms(r"W_1 + W_2 = A[\cos(kx - \omega t) + \cos(kx - \omega t + \varphi)]."), ["A", "W_1", "W_2", "k", "omega", "t", "varphi", "x"]);
        assert_eq!(syms(r"\left|\cos(\varphi/2)\right| = 1"), ["varphi"]);
        assert_eq!(syms("x' = x - ut."), ["t", "u", "x"]);
        assert_eq!(syms(r"v_0 = \sqrt{{x^2 g} \over {x \sin 2\theta - 2y \cos^2\theta}}"), ["g", "theta", "v_0", "x", "y"]);
        assert_eq!(syms(r"t = \frac{v_{0y} \pm \sqrt{v_{0y}^2 + 2 g y_0}}{g}"), ["g", "t", "v_0y", "y_0"]);
        assert!((rhs(r"x = 90^\circ").eval(&BTreeMap::new()).unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12, "degrees");
        assert_eq!(rhs(r"y = \sin^2 x").eval(&vars(&[("x", 0.5)])).unwrap(), 0.5f64.sin().powi(2));
        assert_eq!(syms(r"T := {\left( \frac{\partial U}{\partial S} \right)}_{V, N}"), ["S", "T", "U", "partial"]);
        assert_eq!(syms(r"\sum_{n=0}^{N-1} A e^{i \varphi_n} = 0"), ["A", "e", "i", "varphi_n"]);
        assert_eq!(syms(r"(g=g_0)"), ["g", "g_0"]);
        assert!(parse(r"E \approx m c^2").unwrap().rhs.is_some(), "approx is a relation");
        // PDF text layer
        assert_eq!(syms("2𝑑 sin 𝜃 = 𝑛𝜆"), ["d", "lambda", "n", "theta"], "maths italic letters, and 'sin' written as a word");
        assert_eq!(syms(r"x = \sin t + \sinh s + basin"), ["a", "b", "i", "n", "s", "t", "x"], "only standalone words become functions");
        assert_eq!(syms("m¨x = -mk ˙x, (1)"), ["k", "m", "x"], "dot accents and the equation number");
        assert_eq!(syms("a = –5.038,"), ["a"], "en dash minus");
        assert_eq!(syms("T = 2π√(L/g)"), ["L", "T", "g"]);
        assert_eq!(syms(r"W_1(x,t) = A\cos(kx - \omega t)"), ["A", "W_1", "k", "omega", "t", "x"], "argument lists");
        assert_eq!(syms(r"\frac {x \sin \theta} {\lambda} = 0, \pm 1, \pm 2, \ldots ,"), ["lambda", "theta", "x"], "enumerated values");
        assert_eq!(syms(r"S = - k_\mathsf{B} \left\langle \ln{p} \right\rangle"), ["S", "k_B", "p"]);
    }
}

