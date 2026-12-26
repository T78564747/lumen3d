//! External engineering solvers (PRD §6.8) and the input-safety rule (PRD §9.3).
//!
//! Some solver input formats can run code (OpenFOAM `#codeStream`, `#calc`, coded boundary conditions
//! and the `systemCall` function object compile or run programs; LAMMPS has `shell`, `python`, `plugin`).
//! So inputs are made only by `render`: a fixed template whose `{{name}}` placeholders accept finite
//! numbers or one value from a closed list, never document or LLM text. `scan` then rejects any file
//! containing a known code-execution directive, and `run` refuses to launch a file that fails the scan.
//! Directive lists come from the backends' documentation as remembered when written: re-check them
//! against each backend's current docs before relying on them.
//!
//! Solvers run as child processes (never linked), in an existing working folder, with a timeout.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend { OpenFoam, Su2, Lammps }

impl Backend {
    /// Text that must never appear in a generated input file.
    pub fn forbidden_directives(self) -> &'static [&'static str] {
        match self {
            // "coded" also catches codedFixedValue, codedMixed and coded function objects.
            Backend::OpenFoam => &["#codeStream", "#calc", "coded", "systemCall", "dynamicCode", "#include"],
            // `python` also catches `fix python/invoke`, `pair_style python` and python-style variables.
            Backend::Lammps => &["shell", "python", "plugin", "include"],
            Backend::Su2 => &[],
        }
    }

    /// Executable names to look for on PATH.
    pub fn executables(self) -> &'static [&'static str] {
        match self {
            Backend::OpenFoam => &["simpleFoam", "icoFoam"],
            Backend::Su2 => &["SU2_CFD"],
            Backend::Lammps => &["lmp", "lmp_serial", "lmp_mpi"],
        }
    }

    pub fn find(self) -> Option<PathBuf> {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path).flat_map(|dir| self.executables().iter().map(move |e| dir.join(e))).find(|p| p.is_file())
    }
}

/// A value allowed into a template.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    /// One of `allowed`; anything else is refused.
    Choice { value: &'static str, allowed: &'static [&'static str] },
}

#[derive(Clone, Debug, PartialEq)]
pub enum BackendError {
    UnknownPlaceholder(String),
    MissingValue(String),
    BadValue(String),
    UnsafeInput { directive: &'static str, line: usize },
    NotFound(String),
    TimedOut,
    Io(String),
    Failed { status: Option<i32>, stderr: String },
}

/// Fill `{{name}}` placeholders. Every placeholder needs a value and every value a placeholder.
pub fn render(template: &str, values: &[(&str, Value)]) -> Result<String, BackendError> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    let mut used = vec![false; values.len()];
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let end = rest[start..].find("}}").ok_or_else(|| BackendError::UnknownPlaceholder("unclosed {{".into()))? + start;
        let name = rest[start + 2..end].trim();
        let k = values.iter().position(|(n, _)| *n == name).ok_or_else(|| BackendError::MissingValue(name.into()))?;
        used[k] = true;
        match values[k].1 {
            Value::Number(x) if x.is_finite() => out.push_str(&format!("{x:e}")),
            Value::Number(x) => return Err(BackendError::BadValue(format!("{name} = {x}"))),
            Value::Choice { value, allowed } if allowed.contains(&value) => out.push_str(value),
            Value::Choice { value, .. } => return Err(BackendError::BadValue(format!("{name} = {value:?} is not an allowed choice"))),
        }
        rest = &rest[end + 2..];
    }
    out.push_str(rest);
    if let Some(k) = used.iter().position(|u| !u) { return Err(BackendError::UnknownPlaceholder(values[k].0.into())); }
    Ok(out)
}

/// Reject input containing a code-execution directive for this backend.
pub fn scan(backend: Backend, text: &str) -> Result<(), BackendError> {
    for (i, line) in text.lines().enumerate() {
        for d in backend.forbidden_directives() {
            if line.contains(d) { return Err(BackendError::UnsafeInput { directive: d, line: i + 1 }); }
        }
    }
    Ok(())
}

/// Write `input` to `work_dir/name`, scan it, and run `executable` there with `args`, killing it after `timeout`.
/// `{input}` in `args` is replaced by the input file path. Returns stdout.
pub fn run(backend: Backend, executable: &Path, work_dir: &Path, name: &str, input: &str, args: &[&str], timeout: Duration) -> Result<String, BackendError> {
    scan(backend, input)?;
    if !work_dir.is_dir() { return Err(BackendError::NotFound(work_dir.display().to_string())); }
    if name.contains('/') || name.contains("..") { return Err(BackendError::BadValue(format!("file name {name:?}"))); }
    let file = work_dir.join(name);
    std::fs::write(&file, input).map_err(|e| BackendError::Io(e.to_string()))?;
    let args: Vec<String> = args.iter().map(|a| a.replace("{input}", &file.display().to_string())).collect();
    run_process(executable, &args, work_dir, timeout)
}

fn run_process(executable: &Path, args: &[String], work_dir: &Path, timeout: Duration) -> Result<String, BackendError> {
    let mut child = Command::new(executable).args(args).current_dir(work_dir)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|e| BackendError::NotFound(format!("{}: {e}", executable.display())))?;
    let started = Instant::now();
    loop {
        match child.try_wait().map_err(|e| BackendError::Io(e.to_string()))? {
            Some(_) => break,
            None if started.elapsed() > timeout => { let _ = child.kill(); let _ = child.wait(); return Err(BackendError::TimedOut); }
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    // shortcut: output is read after exit, so a solver printing more than the pipe buffer (~64 KB) before
    // exiting would stall until the timeout; have solvers log to files, or read pipes on threads if needed.
    let out = child.wait_with_output().map_err(|e| BackendError::Io(e.to_string()))?;
    if !out.status.success() {
        return Err(BackendError::Failed { status: out.status.code(), stderr: String::from_utf8_lossy(&out.stderr).into_owned() });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LJ: &str = "units lj\nregion box block 0 {{side}} 0 {{side}} 0 {{side}}\nvelocity all create {{temp}} 1\npair_style {{pair}} 2.5\n";
    const PAIRS: &[&str] = &["lj/cut", "lj/cut/coul/long"];

    #[test]
    fn render_fills_only_numbers_and_allowed_choices() {
        let ok = render(LJ, &[("side", Value::Number(10.0)), ("temp", Value::Number(1.5)), ("pair", Value::Choice { value: "lj/cut", allowed: PAIRS })]).unwrap();
        assert!(ok.contains("block 0 1e1 0 1e1") && ok.contains("pair_style lj/cut 2.5"));
        assert!(scan(Backend::Lammps, &ok).is_ok());
        let injected = Value::Choice { value: "lj/cut\nshell rm -rf ~", allowed: PAIRS };
        assert!(matches!(render(LJ, &[("side", Value::Number(1.0)), ("temp", Value::Number(1.0)), ("pair", injected)]), Err(BackendError::BadValue(_))));
        assert!(matches!(render(LJ, &[("side", Value::Number(f64::NAN)), ("temp", Value::Number(1.0)), ("pair", Value::Choice { value: "lj/cut", allowed: PAIRS })]), Err(BackendError::BadValue(_))));
        assert!(matches!(render(LJ, &[("side", Value::Number(1.0))]), Err(BackendError::MissingValue(_))));
        assert!(matches!(render("x {{a}}", &[("a", Value::Number(1.0)), ("b", Value::Number(2.0))]), Err(BackendError::UnknownPlaceholder(_))));
    }

    #[test]
    fn scan_catches_code_execution_directives() {
        let foam = "FoamFile {}\nboundaryField { inlet { type codedFixedValue; } }\n";
        assert_eq!(scan(Backend::OpenFoam, foam), Err(BackendError::UnsafeInput { directive: "coded", line: 2 }));
        assert!(scan(Backend::OpenFoam, "a #codeStream { code #{ system(\"x\"); #}; };").is_err());
        assert!(scan(Backend::OpenFoam, "functions { run { type systemCall; } }").is_err());
        assert!(scan(Backend::Lammps, "units lj\nshell rm -rf /\n").is_err());
        assert!(scan(Backend::Lammps, "fix 1 all python/invoke 10 end_of_step f").is_err());
        assert!(scan(Backend::Lammps, "units lj\nrun 100\n").is_ok());
    }

    #[test]
    fn run_refuses_unsafe_input_and_times_out() {
        let dir = std::env::temp_dir();
        let err = run(Backend::Lammps, Path::new("/bin/cat"), &dir, "lumen_unsafe.in", "shell touch pwned\n", &["{input}"], Duration::from_secs(5));
        assert!(matches!(err, Err(BackendError::UnsafeInput { .. })));
        let out = run(Backend::Lammps, Path::new("/bin/cat"), &dir, "lumen_ok.in", "units lj\n", &["{input}"], Duration::from_secs(5)).unwrap();
        assert_eq!(out, "units lj\n");
        let slow = run_process(Path::new("/bin/sleep"), &["5".into()], &dir, Duration::from_millis(200));
        assert_eq!(slow, Err(BackendError::TimedOut));
        assert!(matches!(run(Backend::Lammps, Path::new("/bin/cat"), &dir, "../escape.in", "units lj\n", &["{input}"], Duration::from_secs(1)), Err(BackendError::BadValue(_))));
    }
}
