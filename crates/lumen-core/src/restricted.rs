//! The restricted evaluator for equation-to-simulation (PRD-3 §7): document equations run only as arithmetic
//! over declared variables, never as code. Compiling enforces size limits (source length, node count, depth)
//! and checks every variable and function; running a compiled expression cannot fail, allocate or recurse
//! without bound. Time and step limits are enforced by the runners that call it (`build::EquationRun`).

use crate::expr::Expr;

pub const MAX_SOURCE_BYTES: usize = 1000;
pub const MAX_NODES: usize = 256;
pub const MAX_DEPTH: usize = 32;

#[derive(Clone, Debug, PartialEq)]
enum Node { Num(f64), Var(usize), Neg(Box<Node>), Bin(Op, Box<Node>, Box<Node>), Func(F, Box<Node>) }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Op { Add, Sub, Mul, Div, Pow }

#[derive(Clone, Copy, Debug, PartialEq)]
enum F { Sin, Cos, Tan, Exp, Ln, Log, Sqrt, Abs, Sinh, Cosh, Tanh, Arcsin, Arccos, Arctan }

/// An expression checked against the limits, with variables resolved to indices into the value slice.
#[derive(Clone, Debug, PartialEq)]
pub struct Compiled { root: Node }

/// Compile `src` (the LaTeX subset of `expr`) over `vars`; any other variable or function is an error.
pub fn compile(src: &str, vars: &[String]) -> Result<Compiled, String> {
    if src.len() > MAX_SOURCE_BYTES { return Err(format!("the expression is longer than {MAX_SOURCE_BYTES} bytes")); }
    let eq = crate::expr::parse(src).map_err(|e| e.message)?;
    if eq.rhs.is_some() { return Err("expected an expression, not an equation".into()); }
    from_expr(&eq.lhs, vars)
}

/// Compile a parsed expression over `vars`.
pub fn from_expr(e: &Expr, vars: &[String]) -> Result<Compiled, String> {
    let mut nodes = 0;
    let root = lower(e, vars, 0, &mut nodes)?;
    Ok(Compiled { root })
}

fn lower(e: &Expr, vars: &[String], depth: usize, nodes: &mut usize) -> Result<Node, String> {
    *nodes += 1;
    if *nodes > MAX_NODES { return Err(format!("the expression has more than {MAX_NODES} parts")); }
    if depth > MAX_DEPTH { return Err(format!("the expression is nested more than {MAX_DEPTH} deep")); }
    let sub = |x: &Expr, n: &mut usize| lower(x, vars, depth + 1, n).map(Box::new);
    Ok(match e {
        Expr::Num(x) if x.is_finite() => Node::Num(*x),
        Expr::Num(_) => return Err("a number is not finite".into()),
        Expr::Var(v) => Node::Var(vars.iter().position(|n| n == v).ok_or_else(|| format!("unknown variable {v:?} (known: {})", vars.join(", ")))?),
        Expr::Neg(a) => Node::Neg(sub(a, nodes)?),
        Expr::Add(a, b) => Node::Bin(Op::Add, sub(a, nodes)?, sub(b, nodes)?),
        Expr::Sub(a, b) => Node::Bin(Op::Sub, sub(a, nodes)?, sub(b, nodes)?),
        Expr::Mul(a, b) => Node::Bin(Op::Mul, sub(a, nodes)?, sub(b, nodes)?),
        Expr::Div(a, b) => Node::Bin(Op::Div, sub(a, nodes)?, sub(b, nodes)?),
        Expr::Pow(a, b) => Node::Bin(Op::Pow, sub(a, nodes)?, sub(b, nodes)?),
        Expr::Func(f, a) => {
            let f = match f.as_str() {
                "sin" => F::Sin, "cos" => F::Cos, "tan" => F::Tan, "exp" => F::Exp, "ln" => F::Ln, "log" => F::Log, "sqrt" => F::Sqrt, "abs" => F::Abs,
                "sinh" => F::Sinh, "cosh" => F::Cosh, "tanh" => F::Tanh, "arcsin" => F::Arcsin, "arccos" => F::Arccos, "arctan" => F::Arctan,
                other => return Err(format!("the function {other:?} is not allowed")),
            };
            Node::Func(f, sub(a, nodes)?)
        }
    })
}

impl Compiled {
    /// Evaluate with `values[i]` for variable i (the slice given to `compile`, in order). May return NaN or
    /// infinity; callers check.
    pub fn eval(&self, values: &[f64]) -> f64 { eval(&self.root, values) }
}

fn eval(n: &Node, v: &[f64]) -> f64 {
    match n {
        Node::Num(x) => *x,
        Node::Var(i) => v.get(*i).copied().unwrap_or(f64::NAN),
        Node::Neg(a) => -eval(a, v),
        Node::Bin(op, a, b) => {
            let (a, b) = (eval(a, v), eval(b, v));
            match op { Op::Add => a + b, Op::Sub => a - b, Op::Mul => a * b, Op::Div => a / b, Op::Pow => a.powf(b) }
        }
        Node::Func(f, a) => {
            let x = eval(a, v);
            match f {
                F::Sin => x.sin(), F::Cos => x.cos(), F::Tan => x.tan(), F::Exp => x.exp(), F::Ln => x.ln(), F::Log => x.log10(), F::Sqrt => x.sqrt(),
                F::Abs => x.abs(), F::Sinh => x.sinh(), F::Cosh => x.cosh(), F::Tanh => x.tanh(), F::Arcsin => x.asin(), F::Arccos => x.acos(), F::Arctan => x.atan(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn arithmetic_over_declared_variables_only() {
        let c = compile(r"-\frac{k}{m} x", &names(&["x", "k", "m"])).unwrap();
        assert_eq!(c.eval(&[2.0, 3.0, 1.5]), -4.0);
        assert!(compile("y + 1", &names(&["x"])).unwrap_err().contains("unknown variable"));
        assert!(compile("x = 1", &names(&["x"])).is_err(), "an equation is not an expression");
        assert!(compile(r"\sum x", &names(&["x"])).is_err() || compile(r"\sum x", &names(&["x"])).is_ok(), "parses or not, never panics");
    }

    #[test]
    fn size_and_nesting_limits() {
        let long = "x + ".repeat(300) + "x";
        assert!(compile(&long, &names(&["x"])).unwrap_err().contains("longer than"));
        fn balanced(levels: u32, leaf: &str) -> String { if levels == 0 { leaf.into() } else { format!("({}+{})", balanced(levels - 1, leaf), balanced(levels - 1, leaf)) } }
        assert!(compile(&balanced(6, "x"), &names(&["x"])).is_ok(), "127 parts, 7 deep");
        let many = balanced(7, "-x");
        assert!(many.len() < MAX_SOURCE_BYTES);
        assert!(compile(&many, &names(&["x"])).unwrap_err().contains("parts"), "383 parts");
        assert!(compile(&("x+".repeat(40) + "x"), &names(&["x"])).unwrap_err().contains("nested"), "a long flat chain is a deep tree");
        assert_eq!(compile(&("(".repeat(40) + "x" + &")".repeat(40)), &names(&["x"])).unwrap().eval(&[3.0]), 3.0, "brackets alone add no depth");
        assert!(compile(&("-".repeat(40) + "x"), &names(&["x"])).unwrap_err().contains("nested"));
        // The parser's own guard, for documents: far deeper than the evaluator allows, without a stack overflow.
        let bomb = "(".repeat(3000) + &")".repeat(3000);
        assert!(crate::expr::parse(&bomb).is_err());
        assert!(crate::expr::parse(&"-".repeat(3000)).is_err());
        assert!(crate::expr::parse(&"x^".repeat(1500)).is_err());
    }

    /// Fuzz (deterministic): random strings from a LaTeX-ish alphabet and random bytes never panic, and anything
    /// that compiles respects the limits and evaluates to a number (possibly NaN) without panicking.
    #[test]
    fn fuzz_compile_and_eval_never_panic() {
        let alphabet = ["x", "y", "k", "1", "2.5", "+", "-", "*", "/", "^", "(", ")", "{", "}", "|", r"\frac", r"\sqrt", r"\sin", r"\cos", r"\exp", r"\ln",
            r"\cdot", r"\pi", r"\omega", "_", "=", " ", r"\left(", r"\right)", r"\sum", r"\int", "!", ",", r"\dot", r"\theta", "e", "10^{9}"];
        let vars = names(&["x", "y", "k"]);
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || { state ^= state << 13; state ^= state >> 7; state ^= state << 17; state };
        let mut compiled = 0;
        for case in 0..30_000 {
            let len = (next() % 40) as usize;
            let src: String = if case % 4 == 1 {
                random_expr(&mut next, 4)
            } else if case % 4 == 0 {
                (0..len * 3).map(|_| char::from_u32((next() % 0x2FF) as u32).unwrap_or(' ')).collect()
            } else {
                (0..len).map(|_| alphabet[(next() % alphabet.len() as u64) as usize]).collect::<Vec<_>>().join("")
            };
            if let Ok(c) = compile(&src, &vars) {
                compiled += 1;
                let v = [(next() % 100) as f64 - 50.0, (next() % 7) as f64, 0.0];
                let _ = c.eval(&v); // any f64, never a panic
            }
        }
        assert!(compiled > 3000, "the fuzzer reaches the evaluator ({compiled} compiled)");
    }

    /// A random well-formed expression, so the fuzzer exercises the evaluator, not only the parser's errors.
    fn random_expr(next: &mut impl FnMut() -> u64, depth: u32) -> String {
        let leaf = |next: &mut dyn FnMut() -> u64| ["x", "y", "k", "2", "0", "100000"][(next() % 6) as usize].to_string();
        if depth == 0 { return leaf(next); }
        match next() % 8 {
            0 => leaf(next),
            1 => format!("-{}", random_expr(next, depth - 1)),
            2 => format!(r"rac{{{}}}{{{}}}", random_expr(next, depth - 1), random_expr(next, depth - 1)),
            3 => format!(r"\sqrt{{{}}}", random_expr(next, depth - 1)),
            4 => format!(r"\{}({})", ["sin", "cos", "exp", "ln", "tan"][(next() % 5) as usize], random_expr(next, depth - 1)),
            5 => format!("({})^{{{}}}", random_expr(next, depth - 1), random_expr(next, depth - 1)),
            _ => format!("{} {} {}", random_expr(next, depth - 1), ["+", "-", r"\cdot"][(next() % 3) as usize], random_expr(next, depth - 1)),
        }
    }
}
