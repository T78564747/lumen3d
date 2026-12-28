//! The library (PRD-3 §7): documents opened before, searchable, with the learner's progress in each. Kept as a
//! small JSON file the app chooses (`~/.lumen/library.json`); nothing leaves the machine.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const MAX_ENTRIES: usize = 200;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Entry {
    pub path: PathBuf,
    pub title: String,
    pub archetype: String,
    /// Seconds since 1970 when it was last opened.
    pub opened: u64,
    /// Concepts and equations found in it, for search.
    #[serde(default)] pub terms: Vec<String>,
    /// Furthest guided step reached (1-based) out of `steps`.
    #[serde(default)] pub step: usize,
    #[serde(default)] pub steps: usize,
    /// Quizzes answered right out of `quizzes`.
    #[serde(default)] pub quiz_right: usize,
    #[serde(default)] pub quizzes: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Library { file: PathBuf, pub entries: Vec<Entry> }

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

impl Library {
    /// Load from `file`; a missing or unreadable file starts an empty library.
    pub fn load(file: &Path) -> Self {
        let entries = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Self { file: file.to_path_buf(), entries }
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(d) = self.file.parent() { std::fs::create_dir_all(d)?; }
        std::fs::write(&self.file, serde_json::to_string_pretty(&self.entries).expect("entries serialise"))
    }

    /// Record an opening: the entry moves to the top, keeping its progress.
    pub fn record_open(&mut self, path: &Path, title: &str, archetype: &str, terms: Vec<String>, steps: usize, quizzes: usize) {
        let mut e = self.entries.iter().position(|e| e.path == path).map(|i| self.entries.remove(i)).unwrap_or_default();
        (e.path, e.title, e.archetype, e.terms, e.steps, e.quizzes, e.opened) = (path.to_path_buf(), title.to_string(), archetype.to_string(), terms, steps, quizzes, now());
        e.step = e.step.min(steps);
        e.quiz_right = e.quiz_right.min(quizzes);
        self.entries.insert(0, e);
        self.entries.truncate(MAX_ENTRIES);
    }

    /// Record progress (only ever forward); true when something changed.
    pub fn record_progress(&mut self, path: &Path, step: usize, quiz_right: usize) -> bool {
        let Some(e) = self.entries.iter_mut().find(|e| e.path == path) else { return false };
        let (s, q) = (e.step.max(step.min(e.steps)), e.quiz_right.max(quiz_right.min(e.quizzes)));
        let changed = (s, q) != (e.step, e.quiz_right);
        (e.step, e.quiz_right) = (s, q);
        changed
    }

    /// Entries matching every word of `query` (title, path, kind or terms; case ignored), most recent first.
    pub fn search(&self, query: &str) -> Vec<&Entry> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        self.entries.iter().filter(|e| {
            let hay = format!("{} {} {} {}", e.title, e.path.display(), e.archetype, e.terms.join(" ")).to_lowercase();
            words.iter().all(|w| hay.contains(w))
        }).collect()
    }
}

/// Whether the machine is running on battery (macOS `pmset`, Linux power_supply); false when unknown.
pub fn on_battery() -> bool {
    if cfg!(target_os = "macos") {
        return std::process::Command::new("pmset").args(["-g", "batt"]).output().ok()
            .is_some_and(|o| String::from_utf8_lossy(&o.stdout).contains("'Battery Power'"));
    }
    std::fs::read_dir("/sys/class/power_supply").ok().is_some_and(|d| d.filter_map(|e| e.ok()).any(|e| {
        let p = e.path();
        std::fs::read_to_string(p.join("type")).is_ok_and(|t| t.trim() == "Mains") && std::fs::read_to_string(p.join("online")).is_ok_and(|o| o.trim() == "0")
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_search_progress_and_persist() {
        let file = std::env::temp_dir().join(format!("lumen-library-{}/library.json", std::process::id()));
        let mut lib = Library::load(&file);
        assert!(lib.entries.is_empty());
        lib.record_open(Path::new("/notes/pendulum.md"), "Simple pendulum", "mechanics", vec!["period".into(), "T = 2\\pi\\sqrt{L/g}".into()], 4, 1);
        lib.record_open(Path::new("/notes/waves.md"), "Standing waves", "waves", vec!["node".into()], 2, 0);
        assert_eq!(lib.entries[0].title, "Standing waves", "most recent first");
        assert!(lib.record_progress(Path::new("/notes/pendulum.md"), 3, 1));
        assert!(!lib.record_progress(Path::new("/notes/pendulum.md"), 1, 0), "progress only moves forward");
        assert_eq!(lib.search("pendulum period").len(), 1);
        assert_eq!(lib.search("MECHANICS").len(), 1);
        assert_eq!(lib.search("").len(), 2);
        assert!(lib.search("quantum").is_empty());
        lib.save().unwrap();
        let again = Library::load(&file);
        let p = again.entries.iter().find(|e| e.title == "Simple pendulum").unwrap();
        assert_eq!((p.step, p.steps, p.quiz_right, p.quizzes), (3, 4, 1, 1));
        let mut again = again;
        again.record_open(Path::new("/notes/pendulum.md"), "Simple pendulum", "mechanics", Vec::new(), 4, 1);
        assert_eq!((again.entries[0].step, again.entries.len()), (3, 2), "reopening keeps progress");
        std::fs::write(&file, "not json").unwrap();
        assert!(Library::load(&file).entries.is_empty(), "a damaged file starts empty");
        std::fs::remove_dir_all(file.parent().unwrap()).ok();
    }
}
