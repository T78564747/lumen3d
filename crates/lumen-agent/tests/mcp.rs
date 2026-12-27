//! End-to-end tests of the `lumen` binary and the HTTP router (PRD-3 §6 acceptance criteria): MCP
//! JSON-RPC over stdio exactly as an MCP client speaks it, raw HTTP requests for the transport's security
//! checks, and parity between MCP, the CLI and the SDK.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

fn examples() -> String { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").canonicalize().unwrap().display().to_string() }

/// A `lumen serve --stdio` child, spoken to with newline-delimited JSON-RPC.
struct Mcp { child: Child, stdin: ChildStdin, stdout: BufReader<ChildStdout>, next: u64 }

impl Mcp {
    fn start(extra: &[&str]) -> Mcp {
        let mut child = Command::new(env!("CARGO_BIN_EXE_lumen")).arg("serve").arg("--stdio").args(extra)
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("lumen starts");
        let (stdin, stdout) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        let mut m = Mcp { child, stdin, stdout, next: 1 };
        let init = m.request("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "lumen-test", "version": "0"}}));
        assert_eq!(init["result"]["serverInfo"]["name"], "lumen", "{init}");
        m.notify("notifications/initialized", json!({}));
        m
    }
    fn notify(&mut self, method: &str, params: Value) {
        writeln!(self.stdin, "{}", json!({"jsonrpc": "2.0", "method": method, "params": params})).unwrap();
        self.stdin.flush().unwrap();
    }
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        writeln!(self.stdin, "{}", json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).unwrap();
        self.stdin.flush().unwrap();
        loop {
            let mut line = String::new();
            assert!(self.stdout.read_line(&mut line).unwrap() > 0, "server closed stdout");
            let v: Value = serde_json::from_str(&line).expect("server writes JSON lines");
            if v["id"] == json!(id) { return v; }
        }
    }
    /// tools/call; returns (is_error, structured_content, content).
    fn call(&mut self, tool: &str, args: Value) -> (bool, Value, Value) {
        let r = self.request("tools/call", json!({"name": tool, "arguments": args}));
        let res = &r["result"];
        assert!(res.is_object(), "{tool}: {r}");
        (res["isError"].as_bool().unwrap_or(false), res["structuredContent"].clone(), res["content"].clone())
    }
}

impl Drop for Mcp { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

fn input_schemas() -> Vec<(&'static str, Value)> {
    use lumen_sdk::*;
    let s = |v: schemars::Schema| serde_json::to_value(v).unwrap();
    vec![
        ("ingest", s(schemars::schema_for!(IngestInput))), ("suggest_archetypes", s(schemars::schema_for!(GraphRef))),
        ("create_session", s(schemars::schema_for!(CreateSessionInput))), ("patch_session", s(schemars::schema_for!(PatchInput))),
        ("control", s(schemars::schema_for!(ControlInput))), ("get_state", s(schemars::schema_for!(GetStateInput))),
        ("capture_view", s(schemars::schema_for!(CaptureInput))), ("validate_spec", s(schemars::schema_for!(SpecInput))),
        ("explain", s(schemars::schema_for!(ExplainInput))), ("show_session", s(schemars::schema_for!(SessionRef))),
    ]
}

/// PRD-3 §6: every tool has a JSON schema, covered by contract tests.
#[test]
fn every_tool_publishes_its_input_schema() {
    let mut m = Mcp::start(&[]);
    let list = m.request("tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tool list");
    let want = input_schemas();
    assert_eq!(tools.len(), want.len(), "{list}");
    for (name, schema) in want {
        let t = tools.iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name} is listed"));
        assert!(t["description"].as_str().is_some_and(|d| d.len() > 40), "{name} is described");
        let published = &t["inputSchema"];
        assert_eq!(published["type"], "object", "{name}");
        assert_eq!(published["properties"], schema["properties"], "{name}: the published schema is the SDK's");
        assert_eq!(published["required"], schema["required"], "{name}: required fields");
    }
}

#[test]
fn a_document_becomes_a_session_that_steps_and_renders_over_stdio() {
    let mut m = Mcp::start(&["--allow-read", &examples()]);
    let (err, g, _) = m.call("ingest", json!({"path": format!("{}/pendulum-notes.md", examples())}));
    assert!(!err, "{g}");
    let (_, s, _) = m.call("create_session", json!({"graph_id": g["graph_id"], "archetype": "mechanics"}));
    assert_eq!(s["spec_version"], 1, "{s}");
    let id = s["session_id"].clone();
    let (_, c, _) = m.call("control", json!({"session_id": id, "action": "step", "steps": 120}));
    assert!((c["sim_time"].as_f64().unwrap() - 1.0).abs() < 1e-9);
    let (_, st, _) = m.call("get_state", json!({"session_id": id}));
    assert_eq!(st["state_hash"], c["state_hash"]);
    assert_eq!(st["physics"]["grade"], "verified_engineering");
    let (err, info, content) = m.call("capture_view", json!({"session_id": id, "width": 200, "height": 150}));
    assert!(!err);
    assert_eq!(info["width"], 200);
    assert_eq!(content[0]["type"], "image");
    assert_eq!(content[0]["mimeType"], "image/png");
    assert!(content[0]["data"].as_str().unwrap().starts_with("iVBORw0KGgo"), "base64 of the PNG signature");
    let (err, e, _) = m.call("ingest", json!({"path": "/etc/hosts"}));
    assert!(err && e["code"] == "PERMISSION_DENIED", "{e}");
}

/// PRD-3 §6: calls outside a grant return PERMISSION_DENIED and change nothing.
#[test]
fn tools_outside_the_grant_are_denied_over_mcp() {
    let mut m = Mcp::start(&["--allow-read", &examples(), "--tools", "validate_spec,get_state"]);
    for (tool, args) in [("ingest", json!({"text": "# hi"})), ("create_session", json!({"graph_id": "g1"})), ("control", json!({"session_id": "s1", "action": "step"}))] {
        let (err, e, _) = m.call(tool, args);
        assert!(err && e["code"] == "PERMISSION_DENIED", "{tool}: {e}");
    }
    let (err, v, _) = m.call("validate_spec", json!({"spec": {"version": 1, "seed": 0, "title": "t", "archetype": "mechanics", "level": "Intro"}}));
    assert!(!err && v["valid"] == true, "{v}");
}

/// PRD-3 §6: CLI, SDK and MCP produce the same results for the same operations.
#[test]
fn mcp_cli_and_sdk_give_the_same_results() {
    let script = json!([
        {"tool": "ingest", "input": {"path": format!("{}/pendulum-notes.md", examples())}},
        {"tool": "create_session", "input": {"graph_id": "g1", "archetype": "mechanics"}},
        {"tool": "control", "input": {"session_id": "s2", "action": "set_parameter", "name": "amplitude", "value": 25}},
        {"tool": "control", "input": {"session_id": "s2", "action": "step", "steps": 360}},
        {"tool": "get_state", "input": {"session_id": "s2"}},
    ]);
    // SDK, directly.
    let mut engine = lumen_sdk::Engine::new(lumen_sdk::Grants { read: vec![examples().into()], ..Default::default() });
    let sdk: Vec<Value> = script.as_array().unwrap().iter().map(|c| lumen_agent::cli::dispatch(&mut engine, c["tool"].as_str().unwrap(), c["input"].clone()).unwrap()).collect();
    // CLI, as a separate process.
    let path = std::env::temp_dir().join(format!("lumen-parity-{}.json", std::process::id()));
    std::fs::write(&path, script.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_lumen")).args(["run", path.to_str().unwrap(), "--allow-read", &examples()]).output().unwrap();
    std::fs::remove_file(&path).unwrap();
    let cli: Vec<Value> = serde_json::from_slice::<Vec<Value>>(&out.stdout).unwrap().into_iter().map(|r| r["ok"].clone()).collect();
    // MCP over stdio.
    let mut m = Mcp::start(&["--allow-read", &examples()]);
    let mcp: Vec<Value> = script.as_array().unwrap().iter().map(|c| { let (err, v, _) = m.call(c["tool"].as_str().unwrap(), c["input"].clone()); assert!(!err, "{v}"); v }).collect();
    assert_eq!(sdk, cli, "SDK and CLI");
    assert_eq!(sdk, mcp, "SDK and MCP");
    assert!((sdk[4]["sim_time"].as_f64().unwrap() - 3.0).abs() < 1e-9, "360 steps of 1/120 s");
}

mod http {
    use super::*;
    use lumen_agent::{AgentConfig, Agents};
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const TOKEN: &str = "test-token-0123456789abcdef";

    async fn serve() -> u16 {
        let agents = Arc::new(Agents::new(vec![AgentConfig { name: "a".into(), grants: lumen_sdk::Grants::default(), token: Some(TOKEN.into()) }]));
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, lumen_agent::http_router(agents)).await.unwrap() });
        port
    }

    /// POST an initialize request with these headers; returns the status code and body.
    async fn post(port: u16, headers: &[(&str, String)]) -> (u16, String) {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}}}).to_string();
        let mut req = format!("POST /mcp HTTP/1.1\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
        for (k, v) in headers { req.push_str(&format!("{k}: {v}\r\n")); }
        req.push_str("\r\n");
        req.push_str(&body);
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(req.as_bytes()).await.unwrap();
        let mut buf = Vec::new();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), s.read_to_end(&mut buf)).await;
        let text = String::from_utf8_lossy(&buf).to_string();
        let status = text.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
        (status, text)
    }

    /// PRD-3 §6: HTTP rejects a missing or wrong token, or a wrong origin (negative tests).
    #[tokio::test]
    async fn the_http_transport_checks_token_origin_and_host() {
        let port = serve().await;
        let host = ("Host", format!("127.0.0.1:{port}"));
        let auth = ("Authorization", format!("Bearer {TOKEN}"));
        assert_eq!(post(port, std::slice::from_ref(&host)).await.0, 401, "no token");
        assert_eq!(post(port, &[host.clone(), ("Authorization", "Bearer wrong".into())]).await.0, 401, "wrong token");
        assert_eq!(post(port, &[host.clone(), ("Authorization", format!("Bearer {TOKEN}x"))]).await.0, 401, "token with a suffix");
        let (status, _) = post(port, &[host.clone(), auth.clone(), ("Origin", "https://evil.example".into())]).await;
        assert!(status == 403, "a foreign Origin is refused: {status}");
        let (status, _) = post(port, &[("Host", "evil.example".into()), auth.clone()]).await;
        assert!((400..500).contains(&status), "a non-local Host is refused (DNS rebinding): {status}");
        let (status, body) = post(port, &[host.clone(), auth.clone(), ("Origin", format!("http://localhost:{port}"))]).await;
        assert_eq!(status, 200, "{body}");
        assert!(body.contains("\"serverInfo\"") && body.contains("lumen"), "{body}");
    }
}
