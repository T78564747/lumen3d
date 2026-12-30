//! Where the user's bundle keys live (PRD-3 §8): their author key, which signs the bundles they export, and the
//! public keys of the authors they trust. Both are small JSON files the app places (`~/.lumen/`).

use lumen_core::bundle::Author;
use lumen_core::spec::{Entity, Session, SurfaceSource};
use std::path::PathBuf;

pub struct BundleKeys { pub author_file: PathBuf, pub trusted_file: PathBuf }

impl BundleKeys {
    /// The user's author key, if they have exported a bundle before.
    pub fn author(&self) -> Option<Author> {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&self.author_file).ok()?).ok()?;
        Author::from_secret_hex(v["name"].as_str()?, v["secret"].as_str()?).ok()
    }

    /// The author key, made on first use; renamed when the user typed another name.
    pub fn author_named(&self, name: &str) -> Result<Author, String> {
        let name = name.trim();
        let author = match self.author() {
            Some(a) if name.is_empty() || a.name == name => return Ok(a),
            Some(a) => Author::from_secret_hex(name, &a.secret_hex())?,
            None => Author::generate(if name.is_empty() { "A Lumen author" } else { name })?,
        };
        self.save_author(&author).map_err(|e| format!("{}: {e}", self.author_file.display()))?;
        Ok(author)
    }

    fn save_author(&self, a: &Author) -> std::io::Result<()> {
        if let Some(dir) = self.author_file.parent() { std::fs::create_dir_all(dir)?; }
        let text = serde_json::to_string_pretty(&serde_json::json!({ "name": a.name, "secret": a.secret_hex(), "public_key": a.public_hex() })).expect("json") + "\n";
        // The secret signs bundles in the user's name: readable by them only.
        let mut f = std::fs::OpenOptions::new();
        f.write(true).create(true).truncate(true);
        #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; f.mode(0o600); }
        std::io::Write::write_all(&mut f.open(&self.author_file)?, text.as_bytes())
    }

    /// Public keys whose bundles open fully: the trusted list and the user's own key.
    pub fn trusted(&self) -> Vec<String> {
        let mut keys: Vec<String> = std::fs::read_to_string(&self.trusted_file).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|e| e["public_key"].as_str().map(str::to_string)).collect())).unwrap_or_default();
        if let Some(a) = self.author() { keys.push(a.public_hex()); }
        keys
    }

    pub fn trust(&self, author: &str, key: &str) -> std::io::Result<()> {
        let mut list: Vec<serde_json::Value> = std::fs::read_to_string(&self.trusted_file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if !list.iter().any(|e| e["public_key"].as_str() == Some(key)) { list.push(serde_json::json!({ "name": author, "public_key": key })); }
        if let Some(dir) = self.trusted_file.parent() { std::fs::create_dir_all(dir)?; }
        std::fs::write(&self.trusted_file, serde_json::to_string_pretty(&list).expect("json") + "\n")
    }
}

/// The dataset name a Spec's surface reads, if any.
pub fn dataset_name(spec: &Session) -> Option<String> {
    spec.entities.iter().find_map(|e| match e { Entity::Surface { source: SurfaceSource::Dataset(d), .. } => Some(d.clone()), _ => None })
}

/// A table as CSV (RFC 4180 quoting).
pub fn csv(columns: &[String], rows: &[Vec<String>]) -> Vec<u8> {
    let cell = |c: &str| if c.contains([',', '"', '\n', '\r']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.to_string() };
    let line = |r: &[String]| r.iter().map(|c| cell(c)).collect::<Vec<_>>().join(",") + "\n";
    std::iter::once(line(columns)).chain(rows.iter().map(|r| line(r))).collect::<String>().into_bytes()
}
