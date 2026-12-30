//! `.lumen` bundles (PRD-3 §8, M4): a session and its data in one file, signed by its author.
//!
//! A bundle is a zip of `session.json` (the Spec), `data/<name>` (datasets the Spec names), and, when signed,
//! `manifest.json` (author, public key, and the SHA-256 of every other file) with `signature` (Ed25519 over the
//! manifest's exact bytes, hex). Reading checks the signature and every hash: a signed bundle whose files were
//! changed, added or removed is rejected. A bundle opens fully only when its author's key is trusted; an unsigned
//! bundle, or one from an unknown author, opens in restricted mode: no external solvers (removed from the Spec),
//! data only from inside the bundle, and nothing that reaches the network. Specs hold no scripts: equations run
//! only through the restricted evaluator.

use crate::spec::{Session, SolverChoice};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

const MAX_FILES: usize = 1000;
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 200 * 1024 * 1024;
const FORMAT: &str = "lumen-bundle";

/// An author's signing key and the name shown to people who open their bundles.
#[derive(Clone)]
pub struct Author { pub name: String, key: SigningKey }

impl Author {
    /// A new key from the operating system's random source.
    pub fn generate(name: &str) -> Result<Self, String> {
        let mut secret = [0u8; 32];
        getrandom::fill(&mut secret).map_err(|e| format!("no random source: {e}"))?;
        Ok(Self { name: name.to_string(), key: SigningKey::from_bytes(&secret) })
    }
    pub fn from_secret_hex(name: &str, secret: &str) -> Result<Self, String> {
        let bytes: [u8; 32] = unhex(secret).and_then(|b| b.try_into().ok()).ok_or("the author key is not 64 hex digits")?;
        Ok(Self { name: name.to_string(), key: SigningKey::from_bytes(&bytes) })
    }
    /// Keep this private: it signs bundles in the author's name.
    pub fn secret_hex(&self) -> String { hex(&self.key.to_bytes()) }
    /// Safe to share: others add it to their trusted list.
    pub fn public_hex(&self) -> String { hex(&self.key.verifying_key().to_bytes()) }
}

/// Who stands behind an opened bundle.
#[derive(Clone, Debug, PartialEq)]
pub enum Trust {
    /// Signed by a key in the trusted list.
    Trusted { author: String },
    /// Signed correctly, by a key the user has not trusted (opens restricted).
    UnknownAuthor { author: String, key: String },
    /// No signature (opens restricted).
    Unsigned,
}

#[derive(Clone, Debug)]
pub struct Bundle {
    pub session: Session,
    /// Datasets by the name the Spec uses (`data/` dropped).
    pub files: BTreeMap<String, Vec<u8>>,
    pub trust: Trust,
}

impl Bundle {
    pub fn restricted(&self) -> bool { !matches!(self.trust, Trust::Trusted { .. }) }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BundleError {
    /// Not a bundle: not a zip, no session, a bad Spec, or over the limits.
    Unreadable(String),
    /// Signed, but the signature or a file's hash does not match: changed after signing.
    Tampered(String),
}

impl std::fmt::Display for BundleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BundleError::Unreadable(m) => write!(f, "not a readable Lumen bundle: {m}"),
            BundleError::Tampered(m) => write!(f, "this bundle was changed after it was signed, so it was not opened: {m}"),
        }
    }
}

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if !s.len().is_multiple_of(2) { return None; }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}
fn sha256(b: &[u8]) -> String { hex(&Sha256::digest(b)) }

/// A file name inside the bundle: relative, forward slashes, no `..`, so no name can point outside it.
fn safe_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('/') && !name.contains('\\') && !name.contains(':') && name.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}

/// Pack `session` and its datasets (by the name the Spec uses), signed by `author` when given.
pub fn write(session: &Session, files: &BTreeMap<String, Vec<u8>>, author: Option<&Author>) -> Result<Vec<u8>, String> {
    let mut parts: Vec<(String, Vec<u8>)> = vec![("session.json".into(), session.to_json().into_bytes())];
    for (name, bytes) in files {
        if !safe_name(name) { return Err(format!("dataset name {name:?} is not a plain relative name")); }
        parts.push((format!("data/{name}"), bytes.clone()));
    }
    if let Some(a) = author {
        let hashes: BTreeMap<&str, String> = parts.iter().map(|(n, b)| (n.as_str(), sha256(b))).collect();
        let manifest = serde_json::to_vec_pretty(&serde_json::json!({ "format": FORMAT, "version": 1, "author": a.name, "public_key": a.public_hex(), "files": hashes }))
            .map_err(|e| e.to_string())?;
        let signature = hex(&a.key.sign(&manifest).to_bytes());
        parts.push(("manifest.json".into(), manifest));
        parts.push(("signature".into(), signature.into_bytes()));
    }
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in &parts {
        zip.start_file(name.as_str(), opts).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

/// Open a bundle, checking its signature against `trusted` public keys (hex). The session is restricted (see
/// [`restrict`]) unless its author is trusted.
pub fn read(bytes: &[u8], trusted: &[String]) -> Result<Bundle, BundleError> {
    let bad = |m: String| BundleError::Unreadable(m);
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| bad(format!("not a zip archive ({e})")))?;
    if zip.len() > MAX_FILES { return Err(bad(format!("{} files (limit {MAX_FILES})", zip.len()))); }
    let mut parts: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| bad(e.to_string()))?;
        if f.is_dir() { continue; }
        let name = f.name().map_err(|e| bad(format!("a file name that is not text ({e})")))?.into_owned();
        if !safe_name(&name) { return Err(bad(format!("unsafe file name {name:?}"))); }
        let mut buf = Vec::new();
        (&mut f).take(MAX_FILE_BYTES + 1).read_to_end(&mut buf).map_err(|e| bad(format!("{name}: {e}")))?;
        if buf.len() as u64 > MAX_FILE_BYTES { return Err(bad(format!("{name} unpacks to more than {MAX_FILE_BYTES} bytes"))); }
        total += buf.len() as u64;
        if total > MAX_TOTAL_BYTES { return Err(bad(format!("more than {MAX_TOTAL_BYTES} bytes in all"))); }
        if parts.insert(name.clone(), buf).is_some() { return Err(bad(format!("{name} appears twice"))); }
    }
    let trust = match (parts.remove("manifest.json"), parts.remove("signature")) {
        (_, None) => Trust::Unsigned,
        (None, Some(_)) => return Err(BundleError::Tampered("a signature without its manifest".into())),
        (Some(manifest), Some(sig)) => {
            let tampered = |m: &str| BundleError::Tampered(m.to_string());
            let m: serde_json::Value = serde_json::from_slice(&manifest).map_err(|_| tampered("the manifest is not JSON"))?;
            if m["format"] != FORMAT || m["version"] != 1 { return Err(bad("an unknown bundle format or version".into())); }
            let key_hex = m["public_key"].as_str().ok_or_else(|| tampered("no public key"))?.to_string();
            let key: [u8; 32] = unhex(&key_hex).and_then(|k| k.try_into().ok()).ok_or_else(|| tampered("a malformed public key"))?;
            let key = VerifyingKey::from_bytes(&key).map_err(|_| tampered("a malformed public key"))?;
            let sig = unhex(std::str::from_utf8(&sig).unwrap_or_default()).and_then(|s| Signature::try_from(&s[..]).ok()).ok_or_else(|| tampered("a malformed signature"))?;
            key.verify_strict(&manifest, &sig).map_err(|_| tampered("the signature does not match the manifest"))?;
            let listed = m["files"].as_object().ok_or_else(|| tampered("no file list"))?;
            for (name, bytes) in &parts {
                match listed.get(name).and_then(|h| h.as_str()) {
                    Some(h) if h == sha256(bytes) => {}
                    Some(_) => return Err(BundleError::Tampered(format!("{name} changed"))),
                    None => return Err(BundleError::Tampered(format!("{name} was added"))),
                }
            }
            if let Some(gone) = listed.keys().find(|n| !parts.contains_key(*n)) { return Err(BundleError::Tampered(format!("{gone} was removed"))); }
            let author = m["author"].as_str().unwrap_or("an unnamed author").to_string();
            if trusted.iter().any(|t| t.trim().eq_ignore_ascii_case(&key_hex)) { Trust::Trusted { author } } else { Trust::UnknownAuthor { author, key: key_hex } }
        }
    };
    let session_bytes = parts.remove("session.json").ok_or_else(|| bad("no session.json".into()))?;
    let mut session = Session::from_json(std::str::from_utf8(&session_bytes).map_err(|_| bad("session.json is not UTF-8".into()))?).map_err(|e| bad(format!("session.json: {e}")))?;
    let mut files = BTreeMap::new();
    for (name, bytes) in parts {
        match name.strip_prefix("data/") { Some(d) => { files.insert(d.to_string(), bytes); } None => return Err(bad(format!("unexpected file {name}"))) }
    }
    if !matches!(trust, Trust::Trusted { .. }) { restrict(&mut session); }
    Ok(Bundle { session, files, trust })
}

/// Restricted mode for a session from an untrusted source: external solvers are removed (the Spec falls back to
/// the built-in solvers). Returns what was turned off, for the user.
pub fn restrict(session: &mut Session) -> Vec<String> {
    let mut off = Vec::new();
    if let Some(SolverChoice::Backend(name)) = &session.physics.solver {
        off.push(format!("the external solver {name:?}"));
        session.physics.solver = None;
    }
    off
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session { Session::from_ron(include_str!("../../../examples/projectile.ron")).unwrap() }
    fn data() -> BTreeMap<String, Vec<u8>> { BTreeMap::from([("planets.csv".to_string(), b"planet,a_AU\nEarth,1\n".to_vec())]) }
    fn rezip(bytes: &[u8], change: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>, add: &[(&str, &[u8])]) -> Vec<u8> {
        let mut src = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for i in 0..src.len() {
            let mut f = src.by_index(i).unwrap();
            let name = f.name().unwrap().into_owned();
            let mut b = Vec::new();
            f.read_to_end(&mut b).unwrap();
            if let Some(b) = change(&name, b) { out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap(); out.write_all(&b).unwrap(); }
        }
        for (n, b) in add { out.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); out.write_all(b).unwrap(); }
        out.finish().unwrap().into_inner()
    }

    #[test]
    fn a_signed_bundle_opens_fully_only_for_a_trusted_author() {
        let a = Author::generate("Ada").unwrap();
        let bytes = write(&session(), &data(), Some(&a)).unwrap();
        let b = read(&bytes, &[a.public_hex()]).unwrap();
        assert_eq!(b.trust, Trust::Trusted { author: "Ada".into() });
        assert!(!b.restricted());
        assert_eq!(b.session, session(), "the session round-trips");
        assert_eq!(b.files, data());
        let b = read(&bytes, &[]).unwrap();
        assert_eq!(b.trust, Trust::UnknownAuthor { author: "Ada".into(), key: a.public_hex() });
        assert!(b.restricted());
        let again = Author::from_secret_hex("Ada", &a.secret_hex()).unwrap();
        assert_eq!(again.public_hex(), a.public_hex(), "the key survives being saved as hex");
    }

    #[test]
    fn an_unsigned_bundle_is_restricted_and_loses_external_solvers() {
        let mut s = session();
        s.physics.solver = Some(SolverChoice::Backend("lammps".into()));
        let b = read(&write(&s, &BTreeMap::new(), None).unwrap(), &[]).unwrap();
        assert_eq!(b.trust, Trust::Unsigned);
        assert!(b.restricted());
        assert_eq!(b.session.physics.solver, None, "the external solver is removed");
        // A trusted author's bundle keeps it.
        let a = Author::generate("Ada").unwrap();
        let b = read(&write(&s, &BTreeMap::new(), Some(&a)).unwrap(), &[a.public_hex()]).unwrap();
        assert_eq!(b.session.physics.solver, Some(SolverChoice::Backend("lammps".into())));
    }

    /// PRD-3 §8: a tampered signed bundle is rejected, whichever file changed, and whatever was added or removed.
    #[test]
    fn a_tampered_signed_bundle_is_rejected() {
        let a = Author::generate("Ada").unwrap();
        let good = write(&session(), &data(), Some(&a)).unwrap();
        let trusted = [a.public_hex()];
        let tampered = |b: Vec<u8>| matches!(read(&b, &trusted), Err(BundleError::Tampered(_)));
        assert!(tampered(rezip(&good, |n, b| Some(if n == "session.json" { String::from_utf8(b).unwrap().replace("Projectile", "Rocket").into_bytes() } else { b }), &[])), "a changed session");
        assert!(tampered(rezip(&good, |n, b| Some(if n == "data/planets.csv" { b"planet,a_AU\nEarth,99\n".to_vec() } else { b }), &[])), "changed data");
        assert!(tampered(rezip(&good, |_, b| Some(b), &[("data/extra.csv", b"x\n1\n")])), "an added file");
        assert!(tampered(rezip(&good, |n, b| (n != "data/planets.csv").then_some(b), &[])), "a removed file");
        assert!(tampered(rezip(&good, |n, b| Some(if n == "manifest.json" { String::from_utf8(b).unwrap().replace("Ada", "Eve").into_bytes() } else { b }), &[])), "a changed author name");
        // Re-signing with another key gives a valid bundle, but from an unknown author: restricted, not trusted.
        let eve = Author::generate("Ada").unwrap();
        let resigned = write(&read(&good, &trusted).unwrap().session, &data(), Some(&eve)).unwrap();
        assert!(read(&resigned, &trusted).unwrap().restricted());
    }

    #[test]
    fn unsafe_or_malformed_bundles_are_refused() {
        let unsigned = write(&session(), &BTreeMap::new(), None).unwrap();
        assert!(matches!(read(&rezip(&unsigned, |_, b| Some(b), &[("../escape.csv", b"x")]), &[]), Err(BundleError::Unreadable(m)) if m.contains("unsafe")));
        assert!(matches!(read(&rezip(&unsigned, |_, b| Some(b), &[("data/x.csv", b"x"), ("script.sh", b"rm -rf ~")]), &[]), Err(BundleError::Unreadable(m)) if m.contains("unexpected")));
        assert!(matches!(read(&rezip(&unsigned, |n, b| (n != "session.json").then_some(b), &[]), &[]), Err(BundleError::Unreadable(m)) if m.contains("no session")));
        assert!(matches!(read(b"not a zip", &[]), Err(BundleError::Unreadable(_))));
        assert!(write(&session(), &BTreeMap::from([("../x".to_string(), vec![])]), None).is_err());
    }
}
