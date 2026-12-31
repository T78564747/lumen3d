//! `lumen`: Lumen's agent CLI (PRD-3 §6).
//!
//!   lumen serve --stdio [GRANTS]                      MCP over stdio (for MCP clients that launch it)
//!   lumen serve --http [--port N] [--token-file F] [GRANTS]
//!                                                     MCP over Streamable HTTP on 127.0.0.1 (token in F)
//!   lumen call TOOL 'JSON' [GRANTS]                   run one tool, print JSON
//!   lumen run SCRIPT.json [GRANTS]                    run [{"tool": .., "input": ..}, ..] in one engine
//!   lumen tools                                       list the tools
//!
//! GRANTS: --allow-read DIR, --allow-write DIR (repeatable), --allow-network, --allow-llm-remote,
//! --tools a,b,c. Nothing is readable unless granted (default deny).

use lumen_agent::cli::{dispatch, new_token, parse_grants, write_token_file};
use lumen_agent::{AgentConfig, Agents, LumenServer};
use lumen_sdk::Tool;
use rmcp::ServiceExt;
use std::sync::Arc;

fn usage() -> ! {
    eprintln!("usage: lumen serve --stdio|--http [--port N] [--token-file F] [GRANTS] | lumen call TOOL JSON [GRANTS] | lumen run SCRIPT.json [GRANTS] | lumen tools\n\
               GRANTS: --allow-read DIR --allow-write DIR --allow-network --allow-llm-remote --tools a,b,c");
    std::process::exit(2)
}

fn take_value(rest: &mut Vec<String>, flag: &str) -> Option<String> {
    let i = rest.iter().position(|a| a == flag)?;
    rest.remove(i);
    (i < rest.len()).then(|| rest.remove(i))
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().cloned() else { usage() };
    let (grants, mut rest) = match parse_grants(&args[1..]) { Ok(x) => x, Err(e) => { eprintln!("lumen: {e}"); std::process::exit(2) } };
    match cmd.as_str() {
        "tools" => { for t in Tool::ALL { println!("{}", t.name()); } }
        "call" => {
            let (Some(tool), Some(input)) = (rest.first(), rest.get(1)) else { usage() };
            let input: serde_json::Value = serde_json::from_str(input).unwrap_or_else(|e| { eprintln!("lumen: input is not JSON: {e}"); std::process::exit(2) });
            let mut engine = lumen_agent::engine("cli", grants);
            print_result(dispatch(&mut engine, tool, input));
        }
        "run" => {
            let Some(path) = rest.first() else { usage() };
            let text = if path == "-" { std::io::read_to_string(std::io::stdin()).unwrap_or_default() } else { std::fs::read_to_string(path).unwrap_or_else(|e| { eprintln!("lumen: {path}: {e}"); std::process::exit(2) }) };
            let calls: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap_or_else(|e| { eprintln!("lumen: script is not a JSON array: {e}"); std::process::exit(2) });
            let mut engine = lumen_agent::engine("cli", grants);
            let results: Vec<serde_json::Value> = calls.into_iter().map(|c| match dispatch(&mut engine, c["tool"].as_str().unwrap_or(""), c["input"].clone()) {
                Ok(v) => serde_json::json!({"ok": v}),
                Err(e) => serde_json::json!({"error": e}),
            }).collect();
            println!("{}", serde_json::to_string_pretty(&results).expect("results serialise"));
        }
        "serve" => {
            let stdio = rest.iter().any(|a| a == "--stdio");
            let http = rest.iter().any(|a| a == "--http");
            if stdio == http { usage() }
            if stdio {
                let agents = Arc::new(Agents::new(vec![AgentConfig { name: "stdio".into(), grants, token: None }]));
                let server = LumenServer::new(agents, Some("stdio".into()));
                match server.serve(rmcp::transport::stdio()).await {
                    Ok(running) => { let _ = running.waiting().await; }
                    Err(e) => { eprintln!("lumen: {e}"); std::process::exit(1) }
                }
            } else {
                let port: u16 = take_value(&mut rest, "--port").map(|p| p.parse().unwrap_or_else(|_| usage())).unwrap_or(7357);
                let token_file = take_value(&mut rest, "--token-file").map(std::path::PathBuf::from).unwrap_or_else(|| {
                    std::path::PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_else(|| ".".into())).join(".lumen").join("agent-token")
                });
                let token = new_token();
                if let Err(e) = write_token_file(&token_file, &token) { eprintln!("lumen: cannot write the token file {}: {e}", token_file.display()); std::process::exit(1) }
                let agents = Arc::new(Agents::new(vec![AgentConfig { name: "http".into(), grants, token: Some(token) }]));
                // Loopback only (PRD-2 §9.2): never listen on other interfaces.
                let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.unwrap_or_else(|e| { eprintln!("lumen: cannot listen on 127.0.0.1:{port}: {e}"); std::process::exit(1) });
                eprintln!("lumen: MCP on http://127.0.0.1:{port}/mcp; bearer token in {} (user-only file)", token_file.display());
                let _ = axum::serve(listener, lumen_agent::http_router(agents)).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await;
            }
        }
        _ => usage(),
    }
}

fn print_result(r: Result<serde_json::Value, lumen_sdk::LumenError>) {
    match r {
        Ok(v) => println!("{}", serde_json::to_string_pretty(&v).expect("serialises")),
        Err(e) => { println!("{}", serde_json::to_string_pretty(&serde_json::json!({"error": e})).expect("serialises")); std::process::exit(1) }
    }
}
