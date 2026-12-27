//! Bring your own key (PRD-3 Q5): the Claude API through Anthropic's Rust SDK. Credentials come from the
//! environment the SDK reads (`ANTHROPIC_API_KEY`, or a sign-in made with `ant auth login`); Lumen never
//! stores, prints or sends them anywhere else. Used only for agents with `--allow-llm-remote`.

use anthropic::Client;
use anthropic::types::beta::messages::{
    BetaEffortLevel, BetaFallbacksParam, BetaJsonOutputFormat, BetaMessageParam, BetaOutputConfig, BetaStopReason, MessageCreateParams,
};
use serde_json::Value;

/// The model, unless `LUMEN_LLM_MODEL` names another.
pub const DEFAULT_MODEL: &str = "claude-opus-5-5";

pub struct Claude { client: Client, model: String }

impl Claude {
    /// An error when no credentials are configured.
    pub fn from_env() -> Result<Self, String> {
        let client = Client::from_env().map_err(|e| format!("no Claude API credentials ({e}): set ANTHROPIC_API_KEY or run `ant auth login`"))?;
        Ok(Self { client, model: std::env::var("LUMEN_LLM_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string()) })
    }

    async fn ask(&self, system: &str, user: &str, schema: &Value) -> Result<Value, String> {
        let params = MessageCreateParams::new(self.model.as_str(), [BetaMessageParam::user(user)], 16000)
            .system(system)
            .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Low).format(BetaJsonOutputFormat::new(schema.clone())))
            // A refusal is retried on a model chosen by the API (server-side fallback).
            .add_beta("server-side-fallback-2026-07-01")
            .fallbacks(BetaFallbacksParam::Default);
        let message = self.client.beta().messages().create(params).await.map_err(|e| format!("Claude API: {e}"))?;
        match message.stop_reason {
            Some(BetaStopReason::Refusal) => return Err("the model declined".into()),
            Some(BetaStopReason::MaxTokens) => return Err("the answer was cut off".into()),
            _ => {}
        }
        serde_json::from_str(&message.text()).map_err(|e| format!("the answer is not JSON: {e}"))
    }
}

impl lumen_sdk::Llm for Claude {
    fn json(&self, system: &str, user: &str, schema: &Value) -> Result<Value, String> {
        // Own thread and runtime: callers may be sync code or already inside a tokio runtime.
        std::thread::scope(|s| {
            s.spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
                rt.block_on(self.ask(system, user, schema))
            }).join().unwrap_or_else(|_| Err("the model call panicked".into()))
        })
    }
}
