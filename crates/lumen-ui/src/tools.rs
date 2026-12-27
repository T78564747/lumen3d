//! In-scene measuring tools (PRD-3 §7 learning tools): a ruler, a protractor and a stopwatch on simulated time.

use lumen_sim::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Measure { #[default] Off, Ruler, Protractor }

#[derive(Clone, Debug, Default)]
pub struct Tools {
    pub measure: Measure,
    /// Ruler: two points. Protractor: the vertex, then one point on each arm.
    pub points: Vec<Vec3>,
    /// Simulated time when the stopwatch was started, while it runs.
    running_since: Option<f64>,
    /// Time accumulated before the last start.
    banked: f64,
}

impl Tools {
    pub fn set_measure(&mut self, m: Measure) { self.measure = m; self.points.clear(); }

    /// Add a measuring point; a full set starts over.
    pub fn add_point(&mut self, p: Vec3) {
        let need = match self.measure { Measure::Off => return, Measure::Ruler => 2, Measure::Protractor => 3 };
        if self.points.len() >= need { self.points.clear(); }
        self.points.push(p);
    }

    /// The measurement, once enough points are placed: metres or degrees.
    pub fn reading(&self) -> Option<f64> {
        match (self.measure, self.points.as_slice()) {
            (Measure::Ruler, [a, b]) => Some((*b - *a).length()),
            (Measure::Protractor, [v, a, b]) => angle_deg(*v, *a, *b),
            _ => None,
        }
    }

    pub fn toggle_stopwatch(&mut self, now: f64) {
        match self.running_since.take() { Some(t0) => self.banked += (now - t0).max(0.0), None => self.running_since = Some(now) }
    }
    pub fn reset_stopwatch(&mut self) { self.running_since = None; self.banked = 0.0; }
    pub fn stopwatch_running(&self) -> bool { self.running_since.is_some() }
    /// Elapsed simulated seconds (a rewound simulation never makes it negative).
    pub fn stopwatch(&self, now: f64) -> f64 { self.banked + self.running_since.map_or(0.0, |t0| (now - t0).max(0.0)) }
}

/// The angle at `v` between the arms to `a` and `b`, in degrees; None for a zero-length arm.
pub fn angle_deg(v: Vec3, a: Vec3, b: Vec3) -> Option<f64> {
    let (x, y) = (a - v, b - v);
    let d = x.length() * y.length();
    (d > 1e-12).then(|| (x.dot(y) / d).clamp(-1.0, 1.0).acos().to_degrees())
}

/// Where a view ray meets the floor (y = 0), if it points down at it.
pub fn on_floor(origin: Vec3, dir: Vec3) -> Option<Vec3> {
    (dir.y < -1e-9).then(|| origin + dir * (-origin.y / dir.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruler_protractor_and_stopwatch() {
        let mut t = Tools::default();
        t.add_point(Vec3::ZERO);
        assert_eq!(t.points.len(), 0, "no tool, no points");
        t.set_measure(Measure::Ruler);
        t.add_point(Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(t.reading(), None);
        t.add_point(Vec3::new(3.0, 0.0, 4.0));
        assert_eq!(t.reading(), Some(5.0));
        t.add_point(Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(t.points.len(), 1, "a full set starts over");
        t.set_measure(Measure::Protractor);
        for p in [Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 1.0)] { t.add_point(p); }
        assert!((t.reading().unwrap() - 45.0).abs() < 1e-9);
        t.toggle_stopwatch(2.0);
        assert!((t.stopwatch(3.5) - 1.5).abs() < 1e-12);
        t.toggle_stopwatch(4.0);
        assert!((t.stopwatch(10.0) - 2.0).abs() < 1e-12, "stopped");
        assert_eq!(t.stopwatch(0.0), 2.0);
        t.reset_stopwatch();
        assert_eq!(t.stopwatch(5.0), 0.0);
        assert_eq!(on_floor(Vec3::new(0.0, 2.0, 0.0), Vec3::new(1.0, -1.0, 0.0)), Some(Vec3::new(2.0, 0.0, 0.0)));
        assert_eq!(on_floor(Vec3::new(0.0, 2.0, 0.0), Vec3::new(1.0, 0.5, 0.0)), None);
    }
}
