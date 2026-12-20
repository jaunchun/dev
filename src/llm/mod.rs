//! Doc: docs/modules/llm.md
pub mod anthropic;
pub mod catalog;
pub mod fit;
pub mod gemini;
pub mod hardware;
pub mod http;
pub mod keys;
pub mod ollama;
pub mod openai_compat;
pub mod providers;

use crate::config::Config;
use crate::ctx::Ctx;
use crate::error::usage;
use anyhow::Result;

pub struct Message {
    pub role: &'static str,
    pub content: String,
}

pub struct ChatRequest {
    pub model: String,
    pub system: Option<String>,
    pub messages: Vec<Message>,
    pub max_tokens: u32,
    pub temperature: f32,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct RemoteModel {
    pub id: String,
    pub ctx: Option<u32>,
    pub size_gb: Option<f32>,
    pub params_b: Option<f32>,
}

pub trait LlmProvider {
    fn chat(&self, req: &ChatRequest) -> Result<String>;
    fn list_models(&self) -> Result<Vec<RemoteModel>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRef {
    pub provider: String,
    pub model: String,
}

impl ModelRef {
    pub fn parse(spec: &str) -> Result<ModelRef> {
        match spec.split_once('/') {
            Some((p, m)) if !p.is_empty() && !m.is_empty() => Ok(ModelRef { provider: p.to_string(), model: m.to_string() }),
            _ => Err(usage(format!("'{spec}' is not a model reference; use provider/model, e.g. ollama/qwen2.5-coder:7b"))),
        }
    }

    pub fn spec(&self) -> String {
        format!("{}/{}", self.provider, self.model)
    }
}

pub fn model_for(config: &Config, command: &str) -> Result<ModelRef> {
    match config.llm.commands.get(command) {
        Some(spec) => ModelRef::parse(spec),
        None => Ok(ModelRef { provider: config.llm.provider.clone(), model: config.llm.model.clone() }),
    }
}

pub fn complete(ctx: &Ctx, model: &ModelRef, system: &str, user: &str, max_tokens: u32) -> Result<String> {
    let provider = providers::resolve(&ctx.config, &model.provider)?;
    let client = provider.client(ctx.config.llm.timeout_secs)?;
    client.chat(&ChatRequest {
        model: model.model.clone(),
        system: Some(system.to_string()),
        messages: vec![Message { role: "user", content: user.to_string() }],
        max_tokens,
        temperature: 0.2,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_refs_split_on_the_first_slash_only() {
        let m = ModelRef::parse("openrouter/anthropic/claude-haiku-5-5").unwrap();
        assert_eq!((m.provider.as_str(), m.model.as_str()), ("openrouter", "anthropic/claude-haiku-5-5"));
        assert_eq!(m.spec(), "openrouter/anthropic/claude-haiku-5-5");
        assert!(ModelRef::parse("justamodel").is_err());
        assert!(ModelRef::parse("/x").is_err());
    }

    #[test]
    fn per_command_model_beats_the_default() {
        let mut c = Config::default();
        assert_eq!(model_for(&c, "commit").unwrap().spec(), "ollama/qwen2.5-coder:7b");
        c.llm.commands.insert("commit".into(), "groq/llama-3.1-8b-instant".into());
        assert_eq!(model_for(&c, "commit").unwrap().spec(), "groq/llama-3.1-8b-instant");
        assert_eq!(model_for(&c, "todo").unwrap().provider, "ollama");
    }
}
