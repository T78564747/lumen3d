//! Streamable HTTP transport (PRD-2 §6.4.1, §9.2): served on 127.0.0.1 only. Every request needs
//! `Authorization: Bearer <token>` of a configured agent; rmcp then checks that `Host` is a loopback name
//! (DNS-rebinding defence) and that a present `Origin` is local.

use crate::{AgentId, Agents, LumenServer};
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use std::sync::Arc;

/// Origins a browser page may call from: the local machine only.
pub const LOCAL_ORIGINS: [&str; 3] = ["http://localhost:*", "http://127.0.0.1:*", "http://[::1]:*"];

/// The axum router serving MCP at `/mcp`, behind the token check.
pub fn http_router(agents: Arc<Agents>) -> axum::Router {
    let config = StreamableHttpServerConfig::default()
        .with_allowed_origins(LOCAL_ORIGINS.iter().map(|s| s.to_string()))
        .enforce_origin_validation();
    let for_service = agents.clone();
    let service = StreamableHttpService::new(move || Ok(LumenServer::new(for_service.clone(), None)), Arc::new(LocalSessionManager::default()), config);
    axum::Router::new()
        .nest_service("/mcp", service)
        .layer(axum::middleware::from_fn_with_state(agents, require_token))
}

/// Reject requests without a valid bearer token; tag the rest with their agent.
async fn require_token(State(agents): State<Arc<Agents>>, mut req: Request, next: Next) -> Response {
    let token = req.headers().get(axum::http::header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer "));
    let Some(agent) = token.and_then(|t| agents.agent_for_token(t)).map(str::to_string) else {
        return (StatusCode::UNAUTHORIZED, [(axum::http::header::WWW_AUTHENTICATE, "Bearer")], "missing or wrong bearer token").into_response();
    };
    req.extensions_mut().insert(AgentId(agent));
    next.run(req).await
}
