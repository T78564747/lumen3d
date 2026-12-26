//! Data landscapes and equation surfaces (PRD §6.2.3, US3): a table's first three numeric columns as a 3D
//! scatter (a fourth colours it), or z = f(x, y) sampled on a grid. Hovering a point names its row (or x, y, z).

use eframe::egui::Color32;
use lumen_sim::Vec3;
use std::collections::BTreeMap;

/// Up to this many rows are drawn one point per row; bigger tables are binned (PRD §6.2.3 LOD).
pub const MAX_POINTS: usize = 20_000;
/// Bins per axis for big tables (at most 40³ = 64,000 cells, most of them empty in real data).
const BINS: usize = 40;
const GRID: usize = 41;

pub struct Point { pub pos: Vec3, pub color: Color32, pub info: String }

pub struct Landscape {
    pub points: Vec<Point>,
    /// Column names (or x, y, z) on the world x, y (up) and z axes.
    pub axes: [String; 3],
    pub summary: String,
    pub surface: bool,
}

/// Blue (low) to yellow (high).
fn ramp(t: f64) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb((40.0 + 215.0 * t) as u8, (80.0 + 150.0 * t) as u8, (200.0 - 150.0 * t) as u8)
}

fn span(v: impl Iterator<Item = f64>) -> (f64, f64) {
    let (lo, hi) = v.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
    (lo, if hi > lo { hi } else { lo + 1.0 })
}

pub fn from_expr(latex: &str) -> Result<Landscape, String> {
    let eq = lumen_core::expr::parse(latex).map_err(|e| e.message)?;
    let f = eq.rhs.as_ref().unwrap_or(&eq.lhs);
    let mut samples = Vec::with_capacity(GRID * GRID);
    for i in 0..GRID {
        for j in 0..GRID {
            let (x, y) = (-2.0 + 4.0 * i as f64 / (GRID - 1) as f64, -2.0 + 4.0 * j as f64 / (GRID - 1) as f64);
            let z = f.eval(&BTreeMap::from([("x".to_string(), x), ("y".to_string(), y)]))?;
            if z.is_finite() { samples.push((x, y, z)); }
        }
    }
    if samples.is_empty() { return Err(tr!("no-finite-values", latex = latex)); }
    let (lo, hi) = span(samples.iter().map(|s| s.2));
    let points = samples.into_iter().map(|(x, y, z)| {
        let t = (z - lo) / (hi - lo);
        Point { pos: Vec3::new(x * 2.0, t * 4.0, y * 2.0), color: ramp(t), info: format!("x = {x:.2}, y = {y:.2}, z = {z:.3}") }
    }).collect();
    Ok(Landscape { points, axes: ["x".into(), "z".into(), "y".into()], summary: tr!("surface-summary", latex = format!("${latex}$"), lo = format!("{lo:.3}"), hi = format!("{hi:.3}")), surface: true })
}

/// Plot an equation from a Concept Map (PRD §6.2.2): `y = f(a)` as a curve or `z = f(a, b)` as a surface, with
/// its free variables over [0.05, 4] (physical quantities are mostly positive; undefined points are skipped).
pub fn from_function(latex: &str) -> Result<Landscape, String> {
    let eq = lumen_core::expr::parse(latex).map_err(|e| e.message)?;
    let (name, f) = match (&eq.lhs, &eq.rhs) {
        (lumen_core::expr::Expr::Var(v), Some(r)) => (v.clone(), r.clone()),
        (l, None) => ("value".to_string(), l.clone()),
        (_, Some(r)) => ("value".to_string(), r.clone()),
    };
    let mut vars = std::collections::BTreeSet::new();
    f.variables(&mut vars);
    let vars: Vec<String> = vars.into_iter().collect();
    if vars.is_empty() || vars.len() > 2 { return Err(tr!("not-plottable", n = vars.len())); }
    let (lo, hi, n) = (0.05, 4.0, if vars.len() == 1 { 160 } else { GRID });
    let at = |k: usize| lo + (hi - lo) * k as f64 / (n - 1) as f64;
    let mut samples = Vec::new();
    for i in 0..n {
        for j in 0..if vars.len() == 1 { 1 } else { n } {
            let mut env = BTreeMap::from([(vars[0].clone(), at(i))]);
            if vars.len() == 2 { env.insert(vars[1].clone(), at(j)); }
            if let Ok(z) = f.eval(&env) && z.is_finite() { samples.push((at(i), if vars.len() == 2 { at(j) } else { 0.0 }, z)); }
        }
    }
    if samples.len() < 2 { return Err(tr!("no-finite-values", latex = latex)); }
    let (zlo, zhi) = span(samples.iter().map(|s| s.2));
    let scale = |v: f64| (v - lo) / (hi - lo) * 8.0 - 4.0;
    let points = samples.into_iter().map(|(a, b, z)| {
        let t = (z - zlo) / (zhi - zlo);
        let info = if vars.len() == 2 { format!("{} = {a:.2}, {} = {b:.2}, {name} = {z:.3}", vars[0], vars[1]) } else { format!("{} = {a:.2}, {name} = {z:.3}", vars[0]) };
        Point { pos: Vec3::new(scale(a), t * 4.0, if vars.len() == 2 { scale(b) } else { 0.0 }), color: ramp(t), info }
    }).collect();
    let depth = vars.get(1).cloned().unwrap_or_default();
    Ok(Landscape { points, axes: [vars[0].clone(), name.clone(), depth], summary: tr!("plot-summary", latex = format!("${latex}$"), lo = format!("{zlo:.3}"), hi = format!("{zhi:.3}")), surface: true })
}

/// Cells meaning "no value" (as in lumen-ingest's CSV reader).
const MISSING: &[&str] = &["", "***", "****", "NA", "N/A", "n/a", "NaN", "nan", "null", "-", "--", "..."];

/// `source` names the file in hover text; rows are numbered from 1 after the header, which is on line
/// `header_line` of the file.
pub fn from_table(source: &str, columns: &[String], rows: &[Vec<String>], header_line: u64) -> Result<Landscape, String> {
    let numeric: Vec<usize> = (0..columns.len()).filter(|&c| {
        let mut any = false;
        rows.iter().all(|r| match r.get(c).map(|s| s.trim()) { None => true, Some(s) if MISSING.contains(&s) => true, Some(s) => { any = true; s.parse::<f64>().is_ok() } }) && any
    }).collect();
    if numeric.len() < 3 { return Err(tr!("need-3-columns", source = source, n = numeric.len())); }
    let cell = |r: &Vec<String>, c: usize| r.get(c).and_then(|s| s.trim().parse::<f64>().ok());
    let used: Vec<(usize, &Vec<String>)> = rows.iter().enumerate().filter(|(_, r)| numeric[..3].iter().all(|&c| cell(r, c).is_some())).collect();
    // A positive column spanning more than 100x is drawn on a log axis, so small values don't collapse into one corner.
    let log: Vec<bool> = numeric.iter().map(|&c| { let (lo, hi) = span(used.iter().filter_map(|(_, r)| cell(r, c))); lo > 0.0 && hi / lo > 100.0 }).collect();
    let val = |k: usize, r: &Vec<String>| cell(r, numeric[k]).map(|v| if log[k] { v.log10() } else { v });
    let ranges: Vec<(f64, f64)> = (0..numeric.len()).map(|k| span(used.iter().filter_map(|(_, r)| val(k, r)))).collect();
    let norm = |k: usize, r: &Vec<String>| val(k, r).map(|v| (v - ranges[k].0) / (ranges[k].1 - ranges[k].0));
    let name = |k: usize| if log[k] { tr!("log-axis", name = columns[numeric[k]]) } else { columns[numeric[k]].clone() };
    let values = |r: &Vec<String>| numeric.iter().map(|&c| format!("{} = {}", columns[c], r[c].trim())).collect::<Vec<_>>().join(", ");
    let unit = |r: &Vec<String>| {
        let (x, y, z) = (norm(0, r).expect("filtered"), norm(1, r).expect("filtered"), norm(2, r).expect("filtered"));
        (x, y, z, if numeric.len() > 3 { norm(3, r).unwrap_or(0.0) } else { y })
    };
    let at = |x: f64, y: f64, z: f64| Vec3::new(x * 8.0 - 4.0, y * 6.0, z * 8.0 - 4.0);
    let binned = used.len() > MAX_POINTS;
    let points: Vec<Point> = if !binned {
        used.iter().map(|&(i, r)| {
            let (x, y, z, shade) = unit(r);
            Point { pos: at(x, y, z), color: ramp(shade), info: tr!("row-info", source = source, row = i + 1, line = header_line as usize + i + 1, values = values(r)) }
        }).collect()
    } else {
        // One point per occupied cell, at the mean of its rows; hover names the count and a sample row.
        let bin = |t: f64| ((t * BINS as f64) as usize).min(BINS - 1);
        let mut cells: BTreeMap<usize, (usize, [f64; 4], usize)> = BTreeMap::new();
        for &(i, r) in &used {
            let (x, y, z, shade) = unit(r);
            let c = cells.entry((bin(x) * BINS + bin(y)) * BINS + bin(z)).or_insert((0, [0.0; 4], i));
            c.0 += 1;
            for (s, v) in c.1.iter_mut().zip([x, y, z, shade]) { *s += v; }
        }
        cells.into_values().map(|(n, sum, first)| {
            let m = sum.map(|v| v / n as f64);
            Point { pos: at(m[0], m[1], m[2]), color: ramp(m[3]), info: tr!("bin-info", n = n, source = source, row = first + 1, line = header_line as usize + first + 1, values = values(rows[first].as_ref())) }
        }).collect()
    };
    let n_points = points.len();
    let colour = if numeric.len() > 3 { tr!("landscape-colour", name = name(3)) } else { String::new() };
    Ok(Landscape {
        points, axes: [name(0), name(1), name(2)],
        summary: tr!("landscape-summary", used = used.len(), total = rows.len(), bins = if binned { tr!("landscape-bins", n = n_points) } else { String::new() },
            x = name(0), y = name(1), z = name(2), colour = colour),
        surface: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows_of(n: usize) -> (Vec<String>, Vec<Vec<String>>) {
        let cols = ["x", "y", "z", "w"].iter().map(|s| s.to_string()).collect();
        let mut rng = lumen_sim::Rng::new(3);
        let rows = (0..n).map(|_| { let (x, z) = (rng.uniform() * 4.0 - 2.0, rng.uniform() * 4.0 - 2.0); vec![format!("{x:.4}"), format!("{:.4}", x * x - z * z), format!("{z:.4}"), format!("{:.3}", rng.uniform())] }).collect();
        (cols, rows)
    }

    #[test]
    fn big_tables_are_binned_and_every_row_counted() {
        let (cols, rows) = rows_of(50_000);
        let l = from_table("big.csv", &cols, &rows, 1).unwrap();
        assert!(l.points.len() <= BINS * BINS * BINS && l.points.len() < 50_000, "{} points", l.points.len());
        let counted: usize = l.points.iter().map(|p| p.info.split(' ').next().unwrap().parse::<usize>().unwrap()).sum();
        assert_eq!(counted, 50_000, "every row lands in a bin");
        assert!(l.summary.contains("in ") && l.summary.contains("bins"));
    }

    /// PRD US3: a 1M-row CSV renders. Run with `cargo test --release -p lumen-ui -- --ignored`.
    #[test]
    #[ignore = "1M rows: slow in debug builds"]
    fn a_million_rows_render_quickly() {
        let (cols, rows) = rows_of(1_000_000);
        let t = std::time::Instant::now();
        let l = from_table("big.csv", &cols, &rows, 1).unwrap();
        let secs = t.elapsed().as_secs_f64();
        eprintln!("1M rows -> {} points in {secs:.2} s", l.points.len());
        assert!(secs < 5.0 && l.points.len() <= BINS * BINS * BINS);
    }

    #[test]
    fn surface_samples_the_equation() {
        let l = from_expr("z = x^2 - y^2").unwrap();
        assert_eq!(l.points.len(), GRID * GRID);
        let corner = l.points.iter().find(|p| p.info.starts_with("x = -2.00, y = 0.00")).unwrap();
        assert!(corner.info.ends_with("z = 4.000"), "{}", corner.info);
        assert!((corner.pos.y - 4.0).abs() < 1e-9, "highest point at the top of the box");
    }

    #[test]
    fn table_rows_become_points_with_their_row_numbers() {
        let cols: Vec<String> = ["name", "a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        let rows: Vec<Vec<String>> = [["p", "1", "10", "100", "5"], ["q", "2", "", "200", "6"], ["r", "3", "30", "300", "7"]]
            .iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect();
        let l = from_table("m.csv", &cols, &rows, 1).unwrap();
        assert_eq!(l.points.len(), 2, "the row missing b is skipped");
        assert_eq!(l.axes, ["a".to_string(), "b".into(), "c".into()]);
        assert!(l.points[1].info.starts_with("m.csv row 3 (line 4): a = 3"), "{}", l.points[1].info);
        assert!(from_table("m.csv", &cols[..3], &rows, 1).is_err(), "two numeric columns are not enough");
        let wide: Vec<Vec<String>> = [["p", "1", "1", "1"], ["q", "10", "2", "2"], ["r", "1000", "3", "3"]].iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect();
        let l = from_table("w.csv", &cols[..4], &wide, 1).unwrap();
        assert_eq!(l.axes[0], "a (log)");
        assert!((l.points[1].pos.x - (8.0 / 3.0 - 4.0)).abs() < 1e-9, "10 sits a third of the way from 1 to 1000 on a log axis");
    }
}
