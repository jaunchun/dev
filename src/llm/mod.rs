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
pub mod tokens;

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
    /// Context window to ask for. Only Ollama needs it (it silently cuts prompts that do not fit).
    pub num_ctx: Option<u32>,
}

/// Token counts a provider reports back; used to calibrate [`tokens`] estimates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub prompt_tokens: Option<u32>,
    pub completion_tokens: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct Completion {
    pub text: String,
    pub usage: Usage,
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
    /// Like `chat`, but calls `on_text` with every piece of text as it arrives. Providers without
    /// streaming support fall back to one call with the whole answer.
    fn chat_stream(&self, req: &ChatRequest, on_text: &mut dyn FnMut(&str)) -> Result<Completion> {
        let text = self.chat(req)?;
        on_text(&text);
        Ok(Completion { text, usage: Usage::default() })
    }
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
    client.chat(&request(ctx, model, system, user, max_tokens, ctx.config.llm.num_ctx))
}

fn request(_ctx: &Ctx, model: &ModelRef, system: &str, user: &str, max_tokens: u32, num_ctx: u32) -> ChatRequest {
    ChatRequest {
        model: model.model.clone(),
        system: Some(system.to_string()),
        messages: vec![Message { role: "user", content: user.to_string() }],
        max_tokens,
        temperature: 0.2,
        num_ctx: Some(num_ctx),
    }
}

/// Stream an answer (when `llm.stream` allows it), report text as it arrives and learn from the token counts.
/// `num_ctx` is the context window to request from Ollama; pass `config.llm.num_ctx` unless a task needs more.
pub fn complete_streaming(ctx: &Ctx, model: &ModelRef, system: &str, user: &str, max_tokens: u32, num_ctx: u32, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    let provider = providers::resolve(&ctx.config, &model.provider)?;
    let client = provider.client(ctx.config.llm.timeout_secs)?;
    let req = request(ctx, model, system, user, max_tokens, num_ctx);
    let done = if ctx.config.llm.stream {
        client.chat_stream(&req, on_text)?
    } else {
        let text = client.chat(&req)?;
        on_text(&text);
        Completion { text, usage: Usage::default() }
    };
    let estimated = tokens::estimate(system) + tokens::estimate(user);
    tokens::learn(&model.spec(), estimated, done.usage.prompt_tokens);
    Ok(done.text)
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
