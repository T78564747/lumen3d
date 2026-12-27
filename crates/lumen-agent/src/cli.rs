//! The `lumen` CLI's shared pieces: grant flags, and running a tool by name with JSON in and out. The CLI
//! calls the same SDK [`Engine`] as the MCP tools, so results match (parity, PRD-3 §6).

use lumen_sdk::*;
use std::path::PathBuf;

/// Run one tool by name on an engine. `capture_view` returns its info plus the PNG as base64.
pub fn dispatch(engine: &mut Engine, tool: &str, input: serde_json::Value) -> Result<serde_json::Value, LumenError> {
    fn parse<T: serde::de::DeserializeOwned>(v: serde_json::Value) -> Result<T, LumenError> {
        serde_json::from_value(v).map_err(|e| LumenError { code: ErrorCode::InvalidInput, message: e.to_string(), details: None })
    }
    fn json<T: serde::Serialize>(v: T) -> serde_json::Value { serde_json::to_value(v).expect("outputs serialise") }
    let t = Tool::from_name(tool).ok_or_else(|| LumenError { code: ErrorCode::InvalidInput, message: format!("no tool {tool:?}; tools: {}", Tool::ALL.map(|t| t.name()).join(", ")), details: None })?;
    Ok(match t {
        Tool::Ingest => json(engine.ingest(parse(input)?)?),
        Tool::SuggestArchetypes => json(engine.suggest_archetypes(parse(input)?)?),
        Tool::CreateSession => json(engine.create_session(parse(input)?)?),
        Tool::PatchSession => json(engine.patch_session(parse(input)?)?),
        Tool::Control => json(engine.control(parse(input)?)?),
        Tool::GetState => json(engine.get_state(parse(input)?)?),
        Tool::CaptureView => {
            let cap = engine.capture_view(parse(input)?)?;
            serde_json::json!({"info": cap.info, "png_base64": crate::base64(&cap.png)})
        }
        Tool::ValidateSpec => json(engine.validate_spec(parse(input)?)?),
        Tool::Explain => json(engine.explain(parse(input)?)?),
        Tool::ShowSession => json(engine.show_session(parse(input)?)?),
    })
}

/// Grant flags: `--allow-read DIR` and `--allow-write DIR` (repeatable), `--allow-network`,
/// `--allow-llm-remote`, `--tools a,b,c`. Returns the grants and the arguments left over.
pub fn parse_grants(args: &[String]) -> Result<(Grants, Vec<String>), String> {
    let mut g = Grants::default();
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--allow-read" | "--allow-write" => {
                let dir = PathBuf::from(it.next().ok_or(format!("{a} needs a folder"))?);
                if !dir.is_dir() { return Err(format!("{a} {}: not a folder", dir.display())); }
                if a == "--allow-read" { g.read.push(dir) } else { g.write.push(dir) }
            }
            "--allow-network" => g.network = true,
            "--allow-llm-remote" => g.llm_remote = true,
            "--tools" => {
                let list = it.next().ok_or("--tools needs a comma-separated list")?;
                g.tools = Some(list.split(',').map(|n| Tool::from_name(n.trim()).ok_or(format!("unknown tool {n:?}"))).collect::<Result<_, _>>()?);
            }
            _ => rest.push(a.clone()),
        }
    }
    Ok((g, rest))
}

/// A fresh bearer token: 32 random bytes from the OS, hex-encoded.
pub fn new_token() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("the OS random source is available");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Write the token to a file only the user can read (mode 0600 on Unix).
pub fn write_token_file(path: &std::path::Path, token: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
        f.write_all(token.as_bytes())?;
        std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o600))
    }
    #[cfg(not(unix))]
    { std::fs::write(path, token) }
}
