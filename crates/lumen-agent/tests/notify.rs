//! MCP notifications to an agent (`session/param_changed`, `session/user_event`): a real rmcp client
//! connected to the server over an in-memory pipe receives what the server sends.

use lumen_agent::{AgentConfig, Agents, LumenServer};
use rmcp::model::{CallToolRequestParams, CustomNotification};
use rmcp::service::{NotificationContext, RoleClient};
use rmcp::{ClientHandler, ServiceExt};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<(String, serde_json::Value)>>>);

impl ClientHandler for Recorder {
    async fn on_custom_notification(&self, n: CustomNotification, _ctx: NotificationContext<RoleClient>) {
        self.0.lock().unwrap().push((n.method.clone(), n.params.unwrap_or_default()));
    }
}

fn args(v: serde_json::Value) -> serde_json::Map<String, serde_json::Value> { v.as_object().unwrap().clone() }

#[tokio::test]
async fn an_agent_hears_what_the_user_does_in_its_shown_session() {
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").canonicalize().unwrap();
    let agents = Arc::new(Agents::new(vec![AgentConfig { name: "a".into(), grants: lumen_sdk::Grants { read: vec![examples.clone()], ..Default::default() }, token: None }]));
    agents.engine("a").unwrap().lock().unwrap().attach_window(Box::new(|| {}));
    let (server_end, client_end) = tokio::io::duplex(1 << 20);
    let server = LumenServer::new(agents.clone(), Some("a".into()));
    tokio::spawn(async move { let running = server.serve(server_end).await.unwrap(); let _ = running.waiting().await; });
    let recorder = Recorder::default();
    let client = recorder.clone().serve(client_end).await.unwrap();

    let call = |name: &'static str, a: serde_json::Value| { let c = client.clone(); async move { c.call_tool(CallToolRequestParams::new(name).with_arguments(args(a))).await.unwrap().structured_content.unwrap() } };
    let g = call("ingest", serde_json::json!({"path": examples.join("pendulum-notes.md").display().to_string()})).await;
    let s = call("create_session", serde_json::json!({"graph_id": g["graph_id"], "archetype": "mechanics"})).await;
    let shown = call("show_session", serde_json::json!({"session_id": s["session_id"]})).await;
    assert_eq!(shown["shown"], true);

    // What the app does when the user moves a slider in the shown session.
    let rt = tokio::runtime::Handle::current();
    agents.notify(&rt, "a", "session/param_changed", serde_json::json!({"session_id": s["session_id"], "name": "amplitude", "value": 30.0}));
    for _ in 0..100 { if !recorder.0.lock().unwrap().is_empty() { break; } tokio::time::sleep(std::time::Duration::from_millis(10)).await; }
    let got = recorder.0.lock().unwrap().clone();
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].0, "session/param_changed");
    assert_eq!(got[0].1["name"], "amplitude");
    client.cancel().await.unwrap();
}
