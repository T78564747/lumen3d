//! Equations from documents: a parser for a LaTeX subset into an expression tree, and an evaluator
//! (PRD §8.2 "own expression parser"; Concept Graph `equation.ast`, PRD §8.5).
//!
//! Supported: numbers, identifiers with subscripts (`v_0`, `E_{k}`), Greek letters (`\omega`), `+ - * /`,
//! `\cdot`, `\times`, `^`, implicit multiplication (`m a`, `2\pi r`), parentheses and braces, `\left( \right)`,
//! `\frac{a}{b}`, `\sqrt{x}`, `\sin \cos \tan \exp \ln \log`, `\pi`, and one `=` (an equation).
//! Limits: `f(x)` reads as `f * x` (no user functions); no sums, integrals, derivatives or matrices.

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

/// `lhs = rhs`, or just an expression when the source has no `=`.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub struct Equation { pub lhs: Expr, pub rhs: Option<Expr> }

#[derive(Clone, Debug, PartialEq)]
pub struct ParseError { pub at: usize, pub message: String }

const FUNCS: &[&str] = &["sin", "cos", "tan", "exp", "ln", "log", "sqrt"];
const GREEK: &[&str] = &["alpha", "beta", "gamma", "delta", "epsilon", "varepsilon", "zeta", "eta", "theta", "vartheta", "iota", "kappa",
    "lambda", "mu", "nu", "xi", "rho", "sigma", "tau", "upsilon", "phi", "varphi", "chi", "psi", "omega",
    "Gamma", "Delta", "Theta", "Lambda", "Xi", "Sigma", "Phi", "Psi", "Omega"];
/// Commands that only affect spacing or sizing.
const IGNORED: &[&str] = &["left", "right", ",", ";", ":", "!", "quad", "qquad", "displaystyle", "big", "Big", "mathrm", "text"];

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
        } else if "+-*/^_=(){}".contains(ch) {
            out.push((i, Tok::Op(ch)));
            i += 1;
        } else {
            return Err(ParseError { at: i, message: format!("unsupported character {ch:?}") });
        }
    }
    Ok(out)
}

struct Parser { toks: Vec<(usize, Tok)>, pos: usize }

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

    fn equation(&mut self) -> Result<Equation, ParseError> {
        let lhs = self.expr()?;
        let rhs = if self.eat('=') { Some(self.expr()?) } else { None };
        if self.pos < self.toks.len() { return self.err("unexpected input after the expression"); }
        Ok(Equation { lhs, rhs })
    }

    fn expr(&mut self) -> Result<Expr, ParseError> {
        let mut e = self.term()?;
        loop {
            if self.eat('+') { e = Expr::Add(Box::new(e), Box::new(self.term()?)); }
            else if self.eat('-') { e = Expr::Sub(Box::new(e), Box::new(self.term()?)); }
            else { return Ok(e); }
        }
    }

    fn starts_factor(&self) -> bool {
        match self.peek() {
            Some(Tok::Num(_) | Tok::Ident(_)) | Some(Tok::Op('(' | '{')) => true,
            Some(Tok::Cmd(c)) => !matches!(c.as_str(), "cdot" | "times") ,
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

    fn unary(&mut self) -> Result<Expr, ParseError> {
        if self.eat('-') { return Ok(Expr::Neg(Box::new(self.unary()?))); }
        if self.eat('+') { return self.unary(); }
        self.power()
    }

    fn power(&mut self) -> Result<Expr, ParseError> {
        let base = self.primary()?;
        if self.eat('^') { Ok(Expr::Pow(Box::new(base), Box::new(self.group_or_atom()?))) } else { Ok(base) }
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
                Some(Tok::Cmd(c)) => { self.pos += 1; Ok(c) }
                _ => self.err("expected a subscript"),
            }
        }
    }

    fn primary(&mut self) -> Result<Expr, ParseError> {
        self.skip_ignored();
        let Some(t) = self.peek().cloned() else { return self.err("unexpected end of input") };
        self.pos += 1;
        let mut e = match t {
            Tok::Num(n) => return Ok(Expr::Num(n)),
            Tok::Op('(') => { let e = self.expr()?; self.skip_ignored(); self.expect(')')?; return Ok(e); }
            Tok::Op('{') => { let e = self.expr()?; self.expect('}')?; return Ok(e); }
            Tok::Ident(name) => Expr::Var(name),
            Tok::Cmd(c) if c == "frac" => {
                let (n, d) = (self.group_or_atom()?, self.group_or_atom()?);
                return Ok(Expr::Div(Box::new(n), Box::new(d)));
            }
            Tok::Cmd(c) if c == "pi" => return Ok(Expr::Num(std::f64::consts::PI)),
            Tok::Cmd(c) if FUNCS.contains(&c.as_str()) => {
                let arg = if c == "sqrt" { self.group_or_atom()? } else { self.power()? };
                return Ok(Expr::Func(c, Box::new(arg)));
            }
            Tok::Cmd(c) if GREEK.contains(&c.as_str()) => Expr::Var(c),
            Tok::Cmd(c) => { self.pos -= 1; return self.err(format!("unsupported command \\{c}")); }
            Tok::Op(o) => { self.pos -= 1; return self.err(format!("unexpected '{o}'")); }
        };
        if self.eat('_') {
            let sub = self.subscript()?;
            if let Expr::Var(name) = &mut e { *name = format!("{name}_{sub}"); }
        }
        Ok(e)
    }
}

fn fmt_num(n: f64) -> String { if n.fract() == 0.0 { format!("{}", n as i64) } else { n.to_string() } }

pub fn parse(src: &str) -> Result<Equation, ParseError> {
    let toks = tokenize(src)?;
    if toks.is_empty() { return Err(ParseError { at: 0, message: "empty expression".into() }); }
    Parser { toks, pos: 0 }.equation()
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
                match f.as_str() { "sin" => x.sin(), "cos" => x.cos(), "tan" => x.tan(), "exp" => x.exp(), "ln" => x.ln(), "log" => x.log10(), "sqrt" => x.sqrt(), _ => return Err(format!("unknown function {f}")) }
            }
        })
    }
}

impl Equation {
    pub fn variables(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        self.lhs.variables(&mut out);
        if let Some(r) = &self.rhs { r.variables(&mut out); }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> { pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect() }
    fn rhs(src: &str) -> Expr { parse(src).unwrap().rhs.unwrap() }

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
        let e = parse(r"x = \int f").unwrap_err();
        assert!(e.message.contains("\\int"), "{e:?}");
        assert!(parse("x = (a + b").is_err());
        assert!(parse("").is_err());
        assert!(parse("a = b = c").is_err(), "one equals sign only");
    }
}
