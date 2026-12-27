//! The app with the MCP server inside it (`lumen-app --serve-http PORT`): agents connect over Streamable
//! HTTP, and the window shows the session an agent asked for with `show_session`. While it is shown, the
//! user drives it like their own, and each parameter change or selection is sent to the agent as an MCP
//! notification (`session/param_changed`, `session/user_event`).

use eframe::egui;
use lumen_agent::{AgentConfig, Agents};
use lumen_sdk::{Engine, Grants};
use lumen_ui::{Viewer, ViewerEvent};
use std::sync::{Arc, Mutex};

/// The agent name used for the app's HTTP server.
pub const AGENT: &str = "http";

pub struct Hosted {
    local: Viewer,
    engine: Arc<Mutex<Engine>>,
    agents: Arc<Agents>,
    rt: tokio::runtime::Runtime,
    gpu: bool,
}

impl Hosted {
    /// Start the MCP server on 127.0.0.1:`port` with `grants`, the token written to `token_file`.
    pub fn start(local: Viewer, grants: Grants, port: u16, token_file: &std::path::Path, ctx: egui::Context, gpu: bool) -> Result<Self, String> {
        let token = lumen_agent::cli::new_token();
        lumen_agent::cli::write_token_file(token_file, &token).map_err(|e| format!("cannot write the token file {}: {e}", token_file.display()))?;
        let agents = Arc::new(Agents::new(vec![AgentConfig { name: AGENT.into(), grants, token: Some(token) }]));
        let engine = agents.engine(AGENT).expect("the agent was just configured");
        engine.lock().unwrap_or_else(|p| p.into_inner()).attach_window(Box::new(move || ctx.request_repaint()));
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().worker_threads(2).build().map_err(|e| e.to_string())?;
        let listener = rt.block_on(tokio::net::TcpListener::bind(("127.0.0.1", port))).map_err(|e| format!("cannot listen on 127.0.0.1:{port}: {e}"))?;
        let router = lumen_agent::http_router(agents.clone());
        rt.spawn(async move { let _ = axum::serve(listener, router).await; });
        eprintln!("lumen-app: MCP on http://127.0.0.1:{port}/mcp; bearer token in {} (user-only file)", token_file.display());
        Ok(Self { local, engine, agents, rt, gpu })
    }
}

/// The notification for a viewer event, as (method, params).
pub fn notification(session_id: &str, ev: &ViewerEvent) -> (&'static str, serde_json::Value) {
    match ev {
        ViewerEvent::ParamChanged { name, value } => {
            let v = match value { lumen_core::ParamValue::Number(x) => serde_json::json!(x), lumen_core::ParamValue::Switch(b) => serde_json::json!(b), lumen_core::ParamValue::Choice(i) => serde_json::json!(i) };
            ("session/param_changed", serde_json::json!({"session_id": session_id, "name": name, "value": v}))
        }
        ViewerEvent::Selected { id } => ("session/user_event", serde_json::json!({"session_id": session_id, "event": "selected", "element_id": id})),
    }
}

impl eframe::App for Hosted {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let mut engine = self.engine.lock().unwrap_or_else(|p| p.into_inner());
        let mut back = false;
        let events = match engine.shown_viewer_mut() {
            Some((id, viewer)) => {
                egui::Panel::top("agent_bar").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("Showing agent session {id}: your changes are sent to the agent")).strong());
                        back = ui.button("Back to my session").clicked();
                    });
                });
                viewer.set_gpu(self.gpu);
                viewer.ui(ui, frame);
                viewer.take_events().iter().map(|e| notification(&id, e)).collect::<Vec<_>>()
            }
            None => { drop(engine); self.local.ui(ui, frame); return; }
        };
        if back { engine.hide_shown(); }
        drop(engine);
        for (method, params) in events { self.agents.notify(self.rt.handle(), AGENT, method, params); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewer_events_become_session_notifications() {
        let (m, p) = notification("s3", &ViewerEvent::ParamChanged { name: "amplitude".into(), value: lumen_core::ParamValue::Number(30.0) });
        assert_eq!((m, p["session_id"].as_str(), p["name"].as_str(), p["value"].as_f64()), ("session/param_changed", Some("s3"), Some("amplitude"), Some(30.0)));
        let (m, p) = notification("s3", &ViewerEvent::Selected { id: "bob".into() });
        assert_eq!((m, p["event"].as_str(), p["element_id"].as_str()), ("session/user_event", Some("selected"), Some("bob")));
    }
}
