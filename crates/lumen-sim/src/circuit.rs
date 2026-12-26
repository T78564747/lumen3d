//! Electronics: SPICE-style circuit solver by modified nodal analysis (MNA).
//! Method: L. W. Nagel, "SPICE2" (UC Berkeley, 1975); Ho, Ruehli & Brennan, "The Modified Nodal
//! Approach to Network Analysis" (1975). Diode voltage limiting is SPICE3's `pnjlim`; the MOSFET is
//! SPICE's level 1 (Shichman & Hodges, IEEE JSSC 3, 1968).
//!
//! - DC operating point: Newton iteration (capacitors open, inductors shorted).
//! - Transient: trapezoidal rule (SPICE's default) after a backward-Euler start step, from capacitors
//!   at 0 V and inductors at 0 A (SPICE "UIC"). `transient` uses a fixed output step (halved when Newton
//!   fails); `transient_adaptive` controls the local error by step doubling and lands on PULSE corners.
//!
//! Limits: R, C, L, independent sources, diodes and level-1 MOSFETs (no BJTs, no body effect, no device
//! capacitances); no AC small-signal analysis. Validated against ngspice-47 netlists in
//! `tests/fixtures/ngspice` (see `ngspice_validation` tests).

use crate::linalg::{solve, Singular};
use crate::Decimal;

/// Node 0 is ground. Get other nodes from `Circuit::node`.
pub type Node = usize;
pub const GROUND: Node = 0;

/// kT/q at 27 °C, SPICE's default temperature.
pub const THERMAL_VOLTAGE: Decimal = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
/// SPICE defaults: conductance added across every junction, and Newton tolerances.
const GMIN: Decimal = 1e-12;
const RELTOL: Decimal = 1e-6;
const VNTOL: Decimal = 1e-9;
const ABSTOL: Decimal = 1e-12;
const MAX_NEWTON: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Waveform {
    Dc(Decimal),
    Sine { offset: Decimal, amplitude: Decimal, freq_hz: Decimal },
    /// SPICE PULSE(v1 v2 td tr tf pw per); `period` 0 means a single pulse.
    Pulse { v1: Decimal, v2: Decimal, delay: Decimal, rise: Decimal, fall: Decimal, width: Decimal, period: Decimal },
}

impl Waveform {
    fn at(self, t: Decimal) -> Decimal {
        match self {
            Waveform::Dc(v) => v,
            Waveform::Sine { offset, amplitude, freq_hz } => offset + amplitude * (std::f64::consts::TAU * freq_hz * t).sin(),
            Waveform::Pulse { v1, v2, delay, rise, fall, width, period } => {
                if t < delay { return v1; }
                let mut tt = t - delay;
                if period > 0.0 { tt %= period; }
                if tt < rise { v1 + (v2 - v1) * tt / rise }
                else if tt < rise + width { v2 }
                else if tt < rise + width + fall { v2 + (v1 - v2) * (tt - rise - width) / fall }
                else { v1 }
            }
        }
    }
    fn is_valid(self) -> bool {
        match self {
            Waveform::Dc(v) => v.is_finite(),
            Waveform::Sine { offset, amplitude, freq_hz } => offset.is_finite() && amplitude.is_finite() && freq_hz.is_finite(),
            Waveform::Pulse { v1, v2, delay, rise, fall, width, period } =>
                [v1, v2, delay, rise, fall, width, period].iter().all(|v| v.is_finite()) && rise > 0.0 && fall > 0.0
                    && delay >= 0.0 && width >= 0.0 && (period == 0.0 || period >= rise + width + fall),
        }
    }
    /// The first corner of a PULSE strictly after t (where the slope jumps), if any.
    fn next_corner(self, t: Decimal) -> Option<Decimal> {
        let Waveform::Pulse { delay, rise, fall, width, period, .. } = self else { return None };
        let corners = [0.0, rise, rise + width, rise + width + fall];
        let first_cycle = if period > 0.0 { ((t - delay) / period).floor().max(0.0) } else { 0.0 };
        let cycles = if period > 0.0 { 2 } else { 1 };
        (0..cycles).flat_map(|k| corners.iter().map(move |c| delay + (first_cycle + k as Decimal) * period + c))
            .filter(|&c| c > t * (1.0 + 1e-12) + 1e-18).fold(None, |m: Option<Decimal>, c| Some(m.map_or(c, |m| m.min(c))))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Polarity { N, P }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Element {
    Resistor { a: Node, b: Node, ohms: Decimal },
    Capacitor { a: Node, b: Node, farads: Decimal },
    Inductor { a: Node, b: Node, henries: Decimal },
    /// v(pos) - v(neg) = volts. Its current is positive flowing from `pos` through the source to `neg`
    /// (SPICE convention: a battery delivering power reports a negative current).
    VoltageSource { pos: Node, neg: Node, volts: Waveform },
    /// `amps` flow through the source from `from` to `to`, i.e. out of `to` into the circuit (SPICE convention).
    CurrentSource { from: Node, to: Node, amps: Waveform },
    /// Shockley diode: I = saturation_current * (exp(V / (ideality * THERMAL_VOLTAGE)) - 1).
    Diode { anode: Node, cathode: Node, saturation_current: Decimal, ideality: Decimal },
    /// Level-1 MOSFET, body tied to source. `vto` is the threshold voltage (negative for a usual PMOS),
    /// `kp` the transconductance parameter (A/V^2), `w`/`l` the channel size, `lambda` channel-length modulation.
    Mosfet { drain: Node, gate: Node, source: Node, polarity: Polarity, vto: Decimal, kp: Decimal, w: Decimal, l: Decimal, lambda: Decimal },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElementId(usize);

#[derive(Clone, Debug, PartialEq)]
pub enum CircuitError {
    InvalidElement(String),
    /// The equations have no unique solution: a floating node, a loop of voltage sources, ...
    Singular,
    NoConvergence { time: Decimal },
}

impl From<Singular> for CircuitError {
    fn from(_: Singular) -> Self { CircuitError::Singular }
}

/// Node voltages and branch currents at one instant.
#[derive(Clone, Debug, PartialEq)]
pub struct Solution {
    pub time: Decimal,
    /// Estimated local error of the step that produced this sample (volts), from `transient_adaptive`.
    pub error_estimate: Option<Decimal>,
    x: Vec<Decimal>,
}

impl Solution {
    pub fn voltage(&self, n: Node) -> Decimal { if n == GROUND { 0.0 } else { self.x[n - 1] } }
}

#[derive(Clone, Debug, Default)]
pub struct Circuit {
    nodes: usize,
    elements: Vec<Element>,
    /// Index of the extra MNA unknown (branch current) for voltage sources and inductors.
    branch: Vec<Option<usize>>,
    branches: usize,
}

/// What capacitors and inductors remember between time steps.
#[derive(Clone)]
struct History { v: Vec<Decimal>, i: Vec<Decimal> }

#[derive(Clone, Copy, PartialEq)]
enum Integration { BackwardEuler, Trapezoidal }

impl Circuit {
    pub fn new() -> Self { Self::default() }

    pub fn node(&mut self) -> Node {
        self.nodes += 1;
        self.nodes
    }

    pub fn add(&mut self, e: Element) -> Result<ElementId, CircuitError> {
        let bad = |what: &str| Err(CircuitError::InvalidElement(format!("{what}: {e:?}")));
        let pos = |v: Decimal| v.is_finite() && v > 0.0;
        let (n1, n2) = match e {
            Element::Resistor { a, b, ohms } => { if !pos(ohms) { return bad("resistance must be positive"); } (a, b) }
            Element::Capacitor { a, b, farads } => { if !pos(farads) { return bad("capacitance must be positive"); } (a, b) }
            Element::Inductor { a, b, henries } => { if !pos(henries) { return bad("inductance must be positive"); } (a, b) }
            Element::VoltageSource { pos: p, neg, volts } => { if !volts.is_valid() { return bad("invalid source waveform"); } (p, neg) }
            Element::CurrentSource { from, to, amps } => { if !amps.is_valid() { return bad("invalid source waveform"); } (from, to) }
            Element::Diode { anode, cathode, saturation_current, ideality } => {
                if !pos(saturation_current) || !pos(ideality) { return bad("diode parameters must be positive"); }
                (anode, cathode)
            }
            Element::Mosfet { drain, gate, source, vto, kp, w, l, lambda, .. } => {
                if !(pos(kp) && pos(w) && pos(l) && vto.is_finite() && lambda.is_finite() && lambda >= 0.0) {
                    return bad("MOSFET needs kp, w, l > 0 and lambda >= 0");
                }
                if gate > self.nodes { return bad("unknown node"); }
                (drain, source)
            }
        };
        if n1 > self.nodes || n2 > self.nodes { return bad("unknown node"); }
        if n1 == n2 { return bad("both terminals on the same node"); }
        let branch = matches!(e, Element::VoltageSource { .. } | Element::Inductor { .. }).then(|| {
            self.branches += 1;
            self.branches - 1
        });
        self.elements.push(e);
        self.branch.push(branch);
        Ok(ElementId(self.elements.len() - 1))
    }

    /// Current through a voltage source or inductor (see `Element` for the sign); None for other elements.
    pub fn current(&self, s: &Solution, id: ElementId) -> Option<Decimal> {
        self.branch[id.0].map(|k| s.x[self.nodes + k])
    }

    pub fn dc_operating_point(&self) -> Result<Solution, CircuitError> {
        let x = self.newton(vec![0.0; self.unknowns()], 0.0, None)?;
        Ok(Solution { time: 0.0, error_estimate: None, x })
    }

    /// Samples at t = h, 2h, ... up to t_end.
    pub fn transient(&self, h: Decimal, t_end: Decimal) -> Result<Vec<Solution>, CircuitError> {
        if !(h.is_finite() && h > 0.0 && t_end.is_finite() && t_end >= 0.0) {
            return Err(CircuitError::InvalidElement(format!("bad time step {h} or end time {t_end}")));
        }
        let n = self.elements.len();
        let mut hist = History { v: vec![0.0; n], i: vec![0.0; n] };
        let mut x = vec![0.0; self.unknowns()];
        let mut method = Integration::BackwardEuler;
        let mut out = Vec::new();
        let steps = (t_end / h).round() as usize;
        for k in 1..=steps {
            let (t0, t1) = ((k - 1) as Decimal * h, k as Decimal * h);
            let mut t = t0;
            let mut sub = t1 - t0;
            while t < t1 - 1e-12 * h {
                sub = sub.min(t1 - t);
                match self.newton(x.clone(), t + sub, Some((sub, method, &hist))) {
                    Ok(nx) => {
                        self.update_history(&nx, sub, method, &mut hist);
                        x = nx;
                        t += sub;
                        method = Integration::Trapezoidal;
                    }
                    Err(CircuitError::NoConvergence { .. }) if sub > h / 1024.0 => sub /= 2.0,
                    Err(e) => return Err(e),
                }
            }
            out.push(Solution { time: t1, error_estimate: None, x: x.clone() });
        }
        Ok(out)
    }

    /// Transient with automatic steps: each step is done once with h and again as two h/2 steps; the
    /// difference / 3 (Richardson, second order) estimates the local error, which must stay within
    /// `reltol * |v| + vntol` on every node. Steps land on PULSE corners and restart with backward Euler
    /// there, as SPICE does. Samples are at the accepted step times.
    pub fn transient_adaptive(&self, t_end: Decimal, h_max: Decimal, reltol: Decimal, vntol: Decimal) -> Result<Vec<Solution>, CircuitError> {
        if !([t_end, h_max, reltol, vntol].iter().all(|v| v.is_finite() && *v > 0.0)) {
            return Err(CircuitError::InvalidElement(format!("bad end time {t_end}, max step {h_max} or tolerances")));
        }
        let n = self.elements.len();
        let mut hist = History { v: vec![0.0; n], i: vec![0.0; n] };
        let mut x = vec![0.0; self.unknowns()];
        let mut method = Integration::BackwardEuler;
        let (mut t, mut h) = (0.0, h_max / 100.0);
        let h_min = t_end * 1e-12;
        let mut out = Vec::new();
        while t < t_end * (1.0 - 1e-12) {
            let corner = self.next_corner(t);
            let mut hs = h.min(h_max).min(t_end - t);
            let mut hit_corner = false;
            if let Some(c) = corner && t + hs >= c { hs = c - t; hit_corner = true; }
            let full = self.try_step(&x, &hist, method, t, hs);
            let half = self.try_step(&x, &hist, method, t, hs / 2.0)
                .and_then(|(xh, hh)| self.try_step(&xh, &hh, Integration::Trapezoidal, t + hs / 2.0, hs / 2.0));
            let (Ok((xf, _)), Ok((x2, h2))) = (full, half) else {
                if hs <= h_min { return Err(CircuitError::NoConvergence { time: t }); }
                h = hs / 4.0;
                continue;
            };
            let ratio = (0..self.nodes).map(|i| ((x2[i] - xf[i]).abs() / 3.0) / (reltol * x2[i].abs() + vntol)).fold(0.0, Decimal::max);
            if ratio <= 1.0 || hs <= h_min {
                let err = (0..self.nodes).map(|i| (x2[i] - xf[i]).abs() / 3.0).fold(0.0, Decimal::max);
                t += hs;
                x = x2;
                hist = h2;
                method = if hit_corner { Integration::BackwardEuler } else { Integration::Trapezoidal };
                out.push(Solution { time: t, error_estimate: Some(err), x: x.clone() });
                h = hs * (0.9 / ratio.max(1e-6).cbrt()).clamp(0.3, 2.0);
                if hit_corner { h = h.min(hs).max(h_max / 1000.0); }
            } else {
                h = hs * (0.9 / ratio.cbrt()).clamp(0.2, 0.9);
            }
        }
        Ok(out)
    }

    fn next_corner(&self, t: Decimal) -> Option<Decimal> {
        self.elements.iter().filter_map(|e| match *e {
            Element::VoltageSource { volts: w, .. } | Element::CurrentSource { amps: w, .. } => w.next_corner(t),
            _ => None,
        }).fold(None, |m: Option<Decimal>, c| Some(m.map_or(c, |m| m.min(c))))
    }

    fn try_step(&self, x: &[Decimal], hist: &History, method: Integration, t: Decimal, h: Decimal) -> Result<(Vec<Decimal>, History), CircuitError> {
        let nx = self.newton(x.to_vec(), t + h, Some((h, method, hist)))?;
        let mut nh = hist.clone();
        self.update_history(&nx, h, method, &mut nh);
        Ok((nx, nh))
    }

    fn unknowns(&self) -> usize { self.nodes + self.branches }

    fn v(&self, x: &[Decimal], n: Node) -> Decimal { if n == GROUND { 0.0 } else { x[n - 1] } }

    fn newton(&self, mut x: Vec<Decimal>, t: Decimal, tran: Option<(Decimal, Integration, &History)>) -> Result<Vec<Decimal>, CircuitError> {
        let nonlinear = self.elements.iter().any(|e| matches!(e, Element::Diode { .. } | Element::Mosfet { .. }));
        // Device voltages used for linearisation (diode: [v, 0]; MOSFET: [vgs, vds]), limited between iterations.
        let mut op: Vec<[Decimal; 2]> = self.elements.iter().map(|e| self.device_voltages(e, &x)).collect();
        for _ in 0..MAX_NEWTON {
            let (mut a, mut b) = self.stamp(&op, t, tran);
            solve(&mut a, &mut b)?;
            if !nonlinear { return Ok(b); }
            let mut converged = b.iter().zip(&x).enumerate().all(|(i, (new, old))| {
                let abs = if i < self.nodes { VNTOL } else { ABSTOL };
                (new - old).abs() <= RELTOL * new.abs().max(old.abs()) + abs
            });
            for (k, e) in self.elements.iter().enumerate() {
                let target = self.device_voltages(e, &b);
                let limited = match *e {
                    Element::Diode { saturation_current, ideality, .. } =>
                        [pnjlim(target[0], op[k][0], ideality * THERMAL_VOLTAGE, saturation_current), 0.0],
                    // Simple FET limiting: at most 0.5 V change in vgs and 2 V in vds per iteration.
                    Element::Mosfet { .. } => [op[k][0] + (target[0] - op[k][0]).clamp(-0.5, 0.5), op[k][1] + (target[1] - op[k][1]).clamp(-2.0, 2.0)],
                    _ => target,
                };
                // The solution b was computed at the old operating point: only converged if that point has settled too.
                if limited.iter().zip(&op[k]).any(|(n, o)| (n - o).abs() > RELTOL * n.abs().max(o.abs()) + VNTOL) { converged = false; }
                op[k] = limited;
            }
            x = b;
            if converged { return Ok(x); }
        }
        Err(CircuitError::NoConvergence { time: t })
    }

    fn device_voltages(&self, e: &Element, x: &[Decimal]) -> [Decimal; 2] {
        match *e {
            Element::Diode { anode, cathode, .. } => [self.v(x, anode) - self.v(x, cathode), 0.0],
            Element::Mosfet { drain, gate, source, .. } => [self.v(x, gate) - self.v(x, source), self.v(x, drain) - self.v(x, source)],
            _ => [0.0, 0.0],
        }
    }

    fn stamp(&self, op: &[[Decimal; 2]], t: Decimal, tran: Option<(Decimal, Integration, &History)>) -> (Vec<Vec<Decimal>>, Vec<Decimal>) {
        let n = self.unknowns();
        let mut a = vec![vec![0.0; n]; n];
        let mut b = vec![0.0; n];
        let idx = |node: Node| node.checked_sub(1);
        let conductance = |a: &mut Vec<Vec<Decimal>>, p: Node, q: Node, g: Decimal| {
            if let Some(i) = idx(p) { a[i][i] += g; }
            if let Some(j) = idx(q) { a[j][j] += g; }
            if let (Some(i), Some(j)) = (idx(p), idx(q)) { a[i][j] -= g; a[j][i] -= g; }
        };
        // A current `j` leaving node p and entering node q, moved to the right-hand side.
        let current = |b: &mut Vec<Decimal>, p: Node, q: Node, j: Decimal| {
            if let Some(i) = idx(p) { b[i] -= j; }
            if let Some(k) = idx(q) { b[k] += j; }
        };
        for (k, e) in self.elements.iter().enumerate() {
            match *e {
                Element::Resistor { a: p, b: q, ohms } => conductance(&mut a, p, q, 1.0 / ohms),
                Element::Capacitor { a: p, b: q, farads } => {
                    if let Some((h, method, hist)) = tran {
                        // Companion model: i = geq * v + j
                        let (geq, j) = match method {
                            Integration::BackwardEuler => (farads / h, -(farads / h) * hist.v[k]),
                            Integration::Trapezoidal => (2.0 * farads / h, -(2.0 * farads / h) * hist.v[k] - hist.i[k]),
                        };
                        conductance(&mut a, p, q, geq);
                        current(&mut b, p, q, j);
                    } // DC: open circuit
                }
                Element::Inductor { a: p, b: q, henries } => {
                    let br = self.nodes + self.branch[k].unwrap();
                    if let Some(i) = idx(p) { a[i][br] += 1.0; a[br][i] += 1.0; }
                    if let Some(j) = idx(q) { a[j][br] -= 1.0; a[br][j] -= 1.0; }
                    // Branch equation: v(p) - v(q) - r * i = rhs  (DC: a short, r = 0)
                    if let Some((h, method, hist)) = tran {
                        let (r, rhs) = match method {
                            Integration::BackwardEuler => (henries / h, -(henries / h) * hist.i[k]),
                            Integration::Trapezoidal => (2.0 * henries / h, -(2.0 * henries / h) * hist.i[k] - hist.v[k]),
                        };
                        a[br][br] -= r;
                        b[br] = rhs;
                    }
                }
                Element::VoltageSource { pos, neg, volts } => {
                    let br = self.nodes + self.branch[k].unwrap();
                    if let Some(i) = idx(pos) { a[i][br] += 1.0; a[br][i] += 1.0; }
                    if let Some(j) = idx(neg) { a[j][br] -= 1.0; a[br][j] -= 1.0; }
                    b[br] = volts.at(t);
                }
                Element::CurrentSource { from, to, amps } => current(&mut b, from, to, amps.at(t)),
                Element::Diode { anode, cathode, saturation_current, ideality } => {
                    let nvt = ideality * THERMAL_VOLTAGE;
                    let vd = op[k][0];
                    let e = (vd / nvt).min(700.0).exp(); // cap only guards against overflow
                    let gd = saturation_current / nvt * e + GMIN;
                    let id = saturation_current * (e - 1.0) + GMIN * vd;
                    conductance(&mut a, anode, cathode, gd);
                    current(&mut b, anode, cathode, id - gd * vd);
                }
                Element::Mosfet { drain, gate, source, polarity, vto, kp, w, l, lambda } => {
                    let p = if polarity == Polarity::N { 1.0 } else { -1.0 };
                    let [vgs, vds] = op[k];
                    // Work in NMOS terms; the device is symmetric, so swap drain and source when vds < 0.
                    let (swap, vgs_n, vds_n) = if p * vds >= 0.0 { (false, p * vgs, p * vds) } else { (true, p * (vgs - vds), -p * vds) };
                    let (d, s) = if swap { (source, drain) } else { (drain, source) };
                    let (id, gm, gds) = level1(vgs_n, vds_n, p * vto, kp * w / l, lambda);
                    // Current from d to s: i = p id(p vgs', p vds'); its derivatives are gm and gds.
                    let (vgs0, vds0) = if swap { (vgs - vds, -vds) } else { (vgs, vds) };
                    let ieq = p * id - gm * vgs0 - gds * vds0;
                    let ix = |n: Node| idx(n);
                    for (row, sign) in [(ix(d), 1.0), (ix(s), -1.0)] {
                        let Some(r) = row else { continue };
                        if let Some(g) = ix(gate) { a[r][g] += sign * gm; }
                        if let Some(c) = ix(d) { a[r][c] += sign * gds; }
                        if let Some(c) = ix(s) { a[r][c] -= sign * (gm + gds); }
                    }
                    current(&mut b, d, s, ieq);
                    conductance(&mut a, d, s, GMIN);
                }
            }
        }
        (a, b)
    }

    fn update_history(&self, x: &[Decimal], h: Decimal, method: Integration, hist: &mut History) {
        for (k, e) in self.elements.iter().enumerate() {
            match *e {
                Element::Capacitor { a, b, farads } => {
                    let v = self.v(x, a) - self.v(x, b);
                    hist.i[k] = match method {
                        Integration::BackwardEuler => farads / h * (v - hist.v[k]),
                        Integration::Trapezoidal => 2.0 * farads / h * (v - hist.v[k]) - hist.i[k],
                    };
                    hist.v[k] = v;
                }
                Element::Inductor { a, b, .. } => {
                    hist.v[k] = self.v(x, a) - self.v(x, b);
                    hist.i[k] = x[self.nodes + self.branch[k].unwrap()];
                }
                _ => {}
            }
        }
    }
}

/// Level-1 drain current and its derivatives for an NMOS with vds >= 0: (id, d id/d vgs, d id/d vds).
fn level1(vgs: Decimal, vds: Decimal, vto: Decimal, beta: Decimal, lambda: Decimal) -> (Decimal, Decimal, Decimal) {
    let vov = vgs - vto;
    if vov <= 0.0 { return (0.0, 0.0, 0.0); } // cut off
    let clm = 1.0 + lambda * vds;
    if vds < vov {
        let core = vov * vds - 0.5 * vds * vds;
        (beta * core * clm, beta * vds * clm, beta * (vov - vds) * clm + beta * core * lambda)
    } else {
        (0.5 * beta * vov * vov * clm, beta * vov * clm, 0.5 * beta * vov * vov * lambda)
    }
}

/// SPICE3 junction voltage limiting: stops Newton from jumping far up the exponential.
fn pnjlim(vnew: Decimal, vold: Decimal, nvt: Decimal, is: Decimal) -> Decimal {
    let vcrit = nvt * (nvt / (std::f64::consts::SQRT_2 * is)).ln();
    if vnew > vcrit && (vnew - vold).abs() > 2.0 * nvt {
        if vold > 0.0 {
            let arg = 1.0 + (vnew - vold) / nvt;
            if arg > 0.0 { vold + nvt * arg.ln() } else { vcrit }
        } else {
            nvt * (vnew / nvt).ln()
        }
    } else {
        vnew
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Element::*;

    fn rc(r: Decimal, c: Decimal, source: Waveform) -> (Circuit, Node) {
        let mut ckt = Circuit::new();
        let (n1, n2) = (ckt.node(), ckt.node());
        ckt.add(VoltageSource { pos: n1, neg: GROUND, volts: source }).unwrap();
        ckt.add(Resistor { a: n1, b: n2, ohms: r }).unwrap();
        ckt.add(Capacitor { a: n2, b: GROUND, farads: c }).unwrap();
        (ckt, n2)
    }

    #[test]
    fn voltage_divider_and_source_current() {
        let mut ckt = Circuit::new();
        let (n1, n2) = (ckt.node(), ckt.node());
        let v = ckt.add(VoltageSource { pos: n1, neg: GROUND, volts: Waveform::Dc(10.0) }).unwrap();
        ckt.add(Resistor { a: n1, b: n2, ohms: 1e3 }).unwrap();
        ckt.add(Resistor { a: n2, b: GROUND, ohms: 3e3 }).unwrap();
        let s = ckt.dc_operating_point().unwrap();
        assert!((s.voltage(n2) - 7.5).abs() < 1e-12);
        assert!((ckt.current(&s, v).unwrap() + 2.5e-3).abs() < 1e-15, "SPICE sign: delivering source is negative");
    }

    #[test]
    fn diode_operating_point_matches_independent_solution() {
        let (is, r, vs) = (1e-14, 1e3, 5.0);
        let mut ckt = Circuit::new();
        let (n1, n2) = (ckt.node(), ckt.node());
        ckt.add(VoltageSource { pos: n1, neg: GROUND, volts: Waveform::Dc(vs) }).unwrap();
        ckt.add(Resistor { a: n1, b: n2, ohms: r }).unwrap();
        ckt.add(Diode { anode: n2, cathode: GROUND, saturation_current: is, ideality: 1.0 }).unwrap();
        let vd = ckt.dc_operating_point().unwrap().voltage(n2);
        // Bisection on KCL: (vs - v) / r = is (e^(v/vt) - 1) + GMIN v
        let f = |v: Decimal| (vs - v) / r - is * ((v / THERMAL_VOLTAGE).exp() - 1.0) - GMIN * v;
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..200 { let m = 0.5 * (lo + hi); if f(m) > 0.0 { lo = m } else { hi = m } }
        assert!((vd - lo).abs() < 1e-8, "{vd} vs {lo}");
        assert!((0.6..0.8).contains(&vd));
    }

    #[test]
    fn rc_charging_matches_exponential_with_second_order_convergence() {
        let (r, c) = (1e3, 1e-6);
        let tau = r * c;
        let err_at_tau = |h: Decimal| {
            let (ckt, out) = rc(r, c, Waveform::Dc(1.0));
            let sol = ckt.transient(h, tau).unwrap();
            (sol.last().unwrap().voltage(out) - (1.0 - (-1.0_f64).exp())).abs()
        };
        let (e1, e2, e3) = (err_at_tau(tau / 50.0), err_at_tau(tau / 100.0), err_at_tau(tau / 200.0));
        assert!(e2 < 1e-4, "error {e2}");
        for ratio in [e1 / e2, e2 / e3] { assert!((3.5..4.5).contains(&ratio), "ratio {ratio} ({e1:e} {e2:e} {e3:e})"); }
    }

    #[test]
    fn rlc_ringing_matches_analytic() {
        let (r, l, c) = (10.0, 1e-3, 1e-6);
        let mut ckt = Circuit::new();
        let (n1, n2, n3) = (ckt.node(), ckt.node(), ckt.node());
        ckt.add(VoltageSource { pos: n1, neg: GROUND, volts: Waveform::Dc(1.0) }).unwrap();
        ckt.add(Resistor { a: n1, b: n2, ohms: r }).unwrap();
        ckt.add(Inductor { a: n2, b: n3, henries: l }).unwrap();
        ckt.add(Capacitor { a: n3, b: GROUND, farads: c }).unwrap();
        let (alpha, w0) = (r / (2.0 * l), 1.0 / (l * c).sqrt());
        let wd = (w0 * w0 - alpha * alpha).sqrt();
        let exact = |t: Decimal| 1.0 - (-alpha * t).exp() * ((wd * t).cos() + alpha / wd * (wd * t).sin());
        for s in ckt.transient(1e-7, 1e-3).unwrap() {
            assert!((s.voltage(n3) - exact(s.time)).abs() < 2e-4, "t={} {} vs {}", s.time, s.voltage(n3), exact(s.time));
        }
    }

    #[test]
    fn rc_low_pass_at_corner_frequency_passes_one_over_root_two() {
        let (r, c) = (1e3, 1e-6);
        let f = 1.0 / (std::f64::consts::TAU * r * c);
        let (ckt, out) = rc(r, c, Waveform::Sine { offset: 0.0, amplitude: 1.0, freq_hz: f });
        let period = 1.0 / f;
        let sol = ckt.transient(period / 2000.0, 12.0 * period).unwrap();
        let peak = sol.iter().filter(|s| s.time > 11.0 * period).map(|s| s.voltage(out).abs()).fold(0.0, Decimal::max);
        assert!((peak - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-3, "peak {peak}");
    }

    #[test]
    fn half_wave_rectifier_converges_and_never_exceeds_input() {
        let mut ckt = Circuit::new();
        let (n1, n2) = (ckt.node(), ckt.node());
        let src = Waveform::Sine { offset: 0.0, amplitude: 5.0, freq_hz: 50.0 };
        ckt.add(VoltageSource { pos: n1, neg: GROUND, volts: src }).unwrap();
        ckt.add(Diode { anode: n1, cathode: n2, saturation_current: 1e-14, ideality: 1.0 }).unwrap();
        ckt.add(Resistor { a: n2, b: GROUND, ohms: 1e3 }).unwrap();
        let sol = ckt.transient(1e-5, 0.04).unwrap();
        for s in &sol {
            let vin = s.voltage(n1);
            assert!(s.voltage(n2) <= vin.max(0.0) + 1e-9 && s.voltage(n2) >= -1e-6);
        }
        let peak = sol.iter().map(|s| s.voltage(n2)).fold(0.0, Decimal::max);
        assert!((4.2..4.5).contains(&peak), "peak {peak}: 5 V minus about one diode drop");
    }

    #[test]
    fn floating_node_and_bad_values_are_errors() {
        let mut ckt = Circuit::new();
        let (n1, n2) = (ckt.node(), ckt.node());
        ckt.add(VoltageSource { pos: n1, neg: GROUND, volts: Waveform::Dc(1.0) }).unwrap();
        ckt.add(Capacitor { a: n1, b: n2, farads: 1e-6 }).unwrap(); // n2 floats at DC
        assert_eq!(ckt.dc_operating_point(), Err(CircuitError::Singular));
        assert!(ckt.add(Resistor { a: n1, b: GROUND, ohms: -5.0 }).is_err());
        assert!(ckt.add(Resistor { a: n1, b: 7, ohms: 5.0 }).is_err());
    }
}

#[cfg(test)]
mod device_tests {
    use super::*;
    use Element::*;

    fn nmos(drain: Node, gate: Node, source: Node, vto: Decimal, kp: Decimal, lambda: Decimal) -> Element {
        Mosfet { drain, gate, source, polarity: Polarity::N, vto, kp, w: 10e-6, l: 10e-6, lambda }
    }

    /// Common-source stage: Vdd 5 V, Rd 4k, beta 1 mA/V^2, Vg = 2 V (1 V overdrive), lambda 0.02.
    /// Saturation: vd = 5 - 4000 * 0.5e-3 * (1 + 0.02 vd)  =>  vd = 3 / 1.04.
    #[test]
    fn nmos_in_saturation_matches_hand_solution() {
        let mut c = Circuit::new();
        let (g, d, vdd) = (c.node(), c.node(), c.node());
        c.add(VoltageSource { pos: vdd, neg: GROUND, volts: Waveform::Dc(5.0) }).unwrap();
        c.add(VoltageSource { pos: g, neg: GROUND, volts: Waveform::Dc(2.0) }).unwrap();
        c.add(Resistor { a: vdd, b: d, ohms: 4e3 }).unwrap();
        c.add(nmos(d, g, GROUND, 1.0, 1e-3, 0.02)).unwrap();
        let vd = c.dc_operating_point().unwrap().voltage(d);
        assert!((vd - 3.0 / 1.04).abs() < 1e-6, "vd = {vd}");
    }

    #[test]
    fn cmos_inverter_switches_and_is_symmetric() {
        let out_for = |vin: Decimal| {
            let mut c = Circuit::new();
            let (i, o, vdd) = (c.node(), c.node(), c.node());
            c.add(VoltageSource { pos: vdd, neg: GROUND, volts: Waveform::Dc(3.3) }).unwrap();
            c.add(VoltageSource { pos: i, neg: GROUND, volts: Waveform::Dc(vin) }).unwrap();
            c.add(Mosfet { drain: o, gate: i, source: vdd, polarity: Polarity::P, vto: -0.7, kp: 1e-4, w: 10e-6, l: 10e-6, lambda: 0.01 }).unwrap();
            c.add(nmos(o, i, GROUND, 0.7, 1e-4, 0.01)).unwrap();
            c.dc_operating_point().unwrap().voltage(o)
        };
        assert!(out_for(0.0) > 3.29 && out_for(3.3) < 0.01);
        assert!((out_for(1.65) - 1.65).abs() < 1e-3, "matched devices switch at Vdd/2: {}", out_for(1.65));
    }

    #[test]
    fn pulse_waveform_shape() {
        let p = Waveform::Pulse { v1: 0.0, v2: 1.0, delay: 1.0, rise: 0.5, fall: 0.5, width: 2.0, period: 5.0 };
        for (t, v) in [(0.5, 0.0), (1.25, 0.5), (2.0, 1.0), (3.75, 0.5), (4.5, 0.0), (6.25, 0.5)] {
            assert!((p.at(t) - v).abs() < 1e-12, "t={t}: {} vs {v}", p.at(t));
        }
        assert_eq!(p.next_corner(1.2), Some(1.5));
        assert_eq!(p.next_corner(4.2), Some(6.0));
    }

    /// RC driven by a pulse: the adaptive solver must stay within its tolerance of the exact exponential,
    /// land a sample exactly on the pulse edge, and need far fewer steps than a fixed step of the same accuracy.
    #[test]
    fn adaptive_transient_meets_tolerance_and_lands_on_corners() {
        let (r, cap, td) = (1e3, 1e-6, 1e-3);
        let mut c = Circuit::new();
        let (n1, n2) = (c.node(), c.node());
        c.add(VoltageSource { pos: n1, neg: GROUND, volts: Waveform::Pulse { v1: 0.0, v2: 1.0, delay: td, rise: 1e-9, fall: 1e-9, width: 1.0, period: 0.0 } }).unwrap();
        c.add(Resistor { a: n1, b: n2, ohms: r }).unwrap();
        c.add(Capacitor { a: n2, b: GROUND, farads: cap }).unwrap();
        let sol = c.transient_adaptive(6e-3, 1e-4, 1e-6, 1e-7).unwrap();
        assert!(sol.iter().any(|s| (s.time - td).abs() < 1e-15), "a sample at the pulse start");
        let tau = r * cap;
        let max_err = sol.iter().filter(|s| s.time > td + 2e-9).map(|s| (s.voltage(n2) - (1.0 - (-(s.time - td - 1e-9) / tau).exp())).abs()).fold(0.0, Decimal::max);
        assert!(max_err < 1e-4, "max error {max_err:e}");
        assert!(sol.len() < 1000, "{} steps", sol.len());
        assert!(sol.iter().all(|s| s.error_estimate.is_some()));
    }
}

#[cfg(test)]
mod ngspice_validation {
    //! PRD §6.8 validation: the same netlists run in ngspice-47 (`tests/fixtures/ngspice`, regenerate with
    //! `generate.sh`). Tolerances are absolute volts.
    use super::*;
    use Element::*;

    fn fixture(text: &str) -> Vec<(Decimal, Decimal)> {
        text.lines().filter(|l| !l.trim().is_empty()).map(|l| {
            let mut it = l.split_whitespace().map(|v| v.parse::<Decimal>().unwrap());
            (it.next().unwrap(), it.next().unwrap())
        }).collect()
    }

    /// Our fixed-step samples (step h) at the fixture's times, which are multiples of h.
    fn compare_transient(sol: &[Solution], node: Node, h: Decimal, reference: &[(Decimal, Decimal)]) -> Decimal {
        reference.iter().filter(|(t, _)| *t > 0.0).map(|&(t, v)| {
            let k = (t / h).round() as usize;
            assert!((sol[k - 1].time - t).abs() < 1e-12 * t.max(1.0));
            (sol[k - 1].voltage(node) - v).abs()
        }).fold(0.0, Decimal::max)
    }

    #[test]
    fn rc_pulse_matches_ngspice() {
        let mut c = Circuit::new();
        let (n1, n2) = (c.node(), c.node());
        c.add(VoltageSource { pos: n1, neg: GROUND, volts: Waveform::Pulse { v1: 0.0, v2: 1.0, delay: 0.1e-3, rise: 1e-6, fall: 1e-6, width: 2e-3, period: 4e-3 } }).unwrap();
        c.add(Resistor { a: n1, b: n2, ohms: 1e3 }).unwrap();
        c.add(Capacitor { a: n2, b: GROUND, farads: 1e-6 }).unwrap();
        let h = 0.5e-6;
        let err = compare_transient(&c.transient(h, 8e-3).unwrap(), n2, h, &fixture(include_str!("../tests/fixtures/ngspice/rc_pulse.txt")));
        assert!(err < 1e-5, "max difference {err:e} V");
    }

    #[test]
    fn rlc_step_matches_ngspice() {
        let mut c = Circuit::new();
        let (n1, n2, n3) = (c.node(), c.node(), c.node());
        c.add(VoltageSource { pos: n1, neg: GROUND, volts: Waveform::Pulse { v1: 0.0, v2: 1.0, delay: 0.0, rise: 1e-6, fall: 1e-6, width: 1.0, period: 0.0 } }).unwrap();
        c.add(Resistor { a: n1, b: n2, ohms: 10.0 }).unwrap();
        c.add(Inductor { a: n2, b: n3, henries: 1e-3 }).unwrap();
        c.add(Capacitor { a: n3, b: GROUND, farads: 1e-6 }).unwrap();
        let h = 0.05e-6;
        let err = compare_transient(&c.transient(h, 1e-3).unwrap(), n3, h, &fixture(include_str!("../tests/fixtures/ngspice/rlc_step.txt")));
        assert!(err < 1e-4, "max difference {err:e} V");
    }

    #[test]
    fn diode_rectifier_matches_ngspice() {
        let mut c = Circuit::new();
        let (n1, n2) = (c.node(), c.node());
        c.add(VoltageSource { pos: n1, neg: GROUND, volts: Waveform::Sine { offset: 0.0, amplitude: 5.0, freq_hz: 50.0 } }).unwrap();
        c.add(Diode { anode: n1, cathode: n2, saturation_current: 1e-14, ideality: 1.0 }).unwrap();
        c.add(Resistor { a: n2, b: GROUND, ohms: 1e3 }).unwrap();
        let h = 5e-6;
        let err = compare_transient(&c.transient(h, 40e-3).unwrap(), n2, h, &fixture(include_str!("../tests/fixtures/ngspice/diode_rectifier.txt")));
        assert!(err < 1e-3, "max difference {err:e} V");
    }

    #[test]
    fn nmos_common_source_sweep_matches_ngspice() {
        let mut worst: Decimal = 0.0;
        for (vg, v_ref) in fixture(include_str!("../tests/fixtures/ngspice/nmos_common_source.txt")) {
            let mut c = Circuit::new();
            let (g, d, vdd) = (c.node(), c.node(), c.node());
            c.add(VoltageSource { pos: vdd, neg: GROUND, volts: Waveform::Dc(5.0) }).unwrap();
            c.add(VoltageSource { pos: g, neg: GROUND, volts: Waveform::Dc(vg) }).unwrap();
            c.add(Resistor { a: vdd, b: d, ohms: 4e3 }).unwrap();
            c.add(Mosfet { drain: d, gate: g, source: GROUND, polarity: Polarity::N, vto: 1.0, kp: 1e-3, w: 10e-6, l: 10e-6, lambda: 0.02 }).unwrap();
            worst = worst.max((c.dc_operating_point().unwrap().voltage(d) - v_ref).abs());
        }
        assert!(worst < 1e-6, "max difference {worst:e} V");
    }

    #[test]
    fn cmos_inverter_transfer_matches_ngspice() {
        let mut worst: Decimal = 0.0;
        for (vin, v_ref) in fixture(include_str!("../tests/fixtures/ngspice/cmos_inverter.txt")) {
            let mut c = Circuit::new();
            let (i, o, vdd) = (c.node(), c.node(), c.node());
            c.add(VoltageSource { pos: vdd, neg: GROUND, volts: Waveform::Dc(3.3) }).unwrap();
            c.add(VoltageSource { pos: i, neg: GROUND, volts: Waveform::Dc(vin) }).unwrap();
            c.add(Mosfet { drain: o, gate: i, source: vdd, polarity: Polarity::P, vto: -0.7, kp: 1e-4, w: 10e-6, l: 10e-6, lambda: 0.01 }).unwrap();
            c.add(Mosfet { drain: o, gate: i, source: GROUND, polarity: Polarity::N, vto: 0.7, kp: 1e-4, w: 10e-6, l: 10e-6, lambda: 0.01 }).unwrap();
            worst = worst.max((c.dc_operating_point().unwrap().voltage(o) - v_ref).abs());
        }
        assert!(worst < 1e-4, "max difference {worst:e} V");
    }
}
