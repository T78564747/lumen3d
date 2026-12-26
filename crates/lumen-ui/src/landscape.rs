//! Data landscapes and equation surfaces (PRD §6.2.3, US3): a table's first three numeric columns as a 3D
//! scatter (a fourth colours it), or z = f(x, y) sampled on a grid. Hovering a point names its row (or x, y, z).

use eframe::egui::Color32;
use lumen_sim::Vec3;
use std::collections::BTreeMap;

/// shortcut: draws at most this many rows; decimate or bin (PRD §6.2.3 LOD) when datasets grow past it.
pub const MAX_POINTS: usize = 20_000;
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
    if samples.is_empty() { return Err(format!("{latex} has no finite values on [-2, 2]²")); }
    let (lo, hi) = span(samples.iter().map(|s| s.2));
    let points = samples.into_iter().map(|(x, y, z)| {
        let t = (z - lo) / (hi - lo);
        Point { pos: Vec3::new(x * 2.0, t * 4.0, y * 2.0), color: ramp(t), info: format!("x = {x:.2}, y = {y:.2}, z = {z:.3}") }
    }).collect();
    Ok(Landscape { points, axes: ["x".into(), "z".into(), "y".into()], summary: format!("${latex}$ on x, y in [-2, 2]; z from {lo:.3} to {hi:.3}"), surface: true })
}

/// `source` names the file in hover text; rows are numbered from 1 after the header (file line = row + 1).
pub fn from_table(source: &str, columns: &[String], rows: &[Vec<String>]) -> Result<Landscape, String> {
    let numeric: Vec<usize> = (0..columns.len()).filter(|&c| {
        let mut any = false;
        rows.iter().all(|r| match r.get(c).map(|s| s.trim()) { None | Some("") => true, Some(s) => { any = true; s.parse::<f64>().is_ok() } }) && any
    }).collect();
    if numeric.len() < 3 { return Err(format!("{source}: a data landscape needs 3 numeric columns, found {}", numeric.len())); }
    let cell = |r: &Vec<String>, c: usize| r.get(c).and_then(|s| s.trim().parse::<f64>().ok());
    let used: Vec<(usize, &Vec<String>)> = rows.iter().enumerate().filter(|(_, r)| numeric[..3].iter().all(|&c| cell(r, c).is_some())).take(MAX_POINTS).collect();
    // A positive column spanning more than 100x is drawn on a log axis, so small values don't collapse into one corner.
    let log: Vec<bool> = numeric.iter().map(|&c| { let (lo, hi) = span(used.iter().filter_map(|(_, r)| cell(r, c))); lo > 0.0 && hi / lo > 100.0 }).collect();
    let val = |k: usize, r: &Vec<String>| cell(r, numeric[k]).map(|v| if log[k] { v.log10() } else { v });
    let ranges: Vec<(f64, f64)> = (0..numeric.len()).map(|k| span(used.iter().filter_map(|(_, r)| val(k, r)))).collect();
    let norm = |k: usize, r: &Vec<String>| val(k, r).map(|v| (v - ranges[k].0) / (ranges[k].1 - ranges[k].0));
    let name = |k: usize| if log[k] { format!("{} (log)", columns[numeric[k]]) } else { columns[numeric[k]].clone() };
    let points = used.iter().map(|&(i, r)| {
        let (x, y, z) = (norm(0, r).expect("filtered"), norm(1, r).expect("filtered"), norm(2, r).expect("filtered"));
        let shade = if numeric.len() > 3 { norm(3, r).unwrap_or(0.0) } else { y };
        let values = numeric.iter().map(|&c| format!("{} = {}", columns[c], r[c].trim())).collect::<Vec<_>>().join(", ");
        Point { pos: Vec3::new(x * 8.0 - 4.0, y * 6.0, z * 8.0 - 4.0), color: ramp(shade), info: format!("{source} row {} (line {}): {values}", i + 1, i + 2) }
    }).collect();
    let colour = if numeric.len() > 3 { format!(", colour = {}", name(3)) } else { String::new() };
    Ok(Landscape {
        points, axes: [name(0), name(1), name(2)],
        summary: format!("{} of {} rows: across = {}, up = {}, deep = {}{colour}", used.len(), rows.len(), name(0), name(1), name(2)),
        surface: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let l = from_table("m.csv", &cols, &rows).unwrap();
        assert_eq!(l.points.len(), 2, "the row missing b is skipped");
        assert_eq!(l.axes, ["a".to_string(), "b".into(), "c".into()]);
        assert!(l.points[1].info.starts_with("m.csv row 3 (line 4): a = 3"), "{}", l.points[1].info);
        assert!(from_table("m.csv", &cols[..3], &rows).is_err(), "two numeric columns are not enough");
        let wide: Vec<Vec<String>> = [["p", "1", "1", "1"], ["q", "10", "2", "2"], ["r", "1000", "3", "3"]].iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect();
        let l = from_table("w.csv", &cols[..4], &wide).unwrap();
        assert_eq!(l.axes[0], "a (log)");
        assert!((l.points[1].pos.x - (8.0 / 3.0 - 4.0)).abs() < 1e-9, "10 sits a third of the way from 1 to 1000 on a log axis");
    }
}
