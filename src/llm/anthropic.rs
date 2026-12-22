//! Doc: docs/modules/llm.md
use super::{http, ChatRequest, Completion, LlmProvider, RemoteModel, Usage};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};

pub struct Anthropic {
    pub base_url: String,
    pub api_key: Option<String>,
    pub timeout: u64,
}

impl Anthropic {
    fn headers(&self) -> Result<Vec<(&'static str, String)>> {
        let key = self.api_key.clone().ok_or_else(|| anyhow!("no API key for anthropic (set ANTHROPIC_API_KEY or run `dev key set anthropic`)"))?;
        Ok(vec![
            ("x-api-key", key),
            ("anthropic-version", "2023-06-01".to_string()),
            ("Content-Type", "application/json".to_string()),
        ])
    }
}

pub fn parse_chat(v: &Value) -> Result<String> {
    let text: String = v["content"]
        .as_array()
        .map(|blocks| blocks.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join(""))
        .unwrap_or_default();
    if text.is_empty() {
        Err(anyhow!("response had no text content"))
    } else {
        Ok(text)
    }
}

fn request_body(req: &ChatRequest, stream: bool) -> Value {
    let messages: Vec<Value> = req.messages.iter().map(|m| json!({"role": m.role, "content": m.content})).collect();
    let mut body = json!({"model": req.model, "max_tokens": req.max_tokens, "temperature": req.temperature, "messages": messages});
    if let Some(s) = &req.system {
        body["system"] = json!(s);
    }
    if stream {
        body["stream"] = json!(true);
    }
    body
}

/// Fold one server-sent event into the running answer. Returns `false` at `message_stop`.
pub fn apply_stream_event(event: Option<&str>, data: &str, text: &mut String, usage: &mut Usage, on_text: &mut dyn FnMut(&str)) -> Result<bool> {
    let v: Value = serde_json::from_str(data).map_err(|e| anyhow!("the stream sent something that is not JSON: {e}"))?;
    match event.or_else(|| v["type"].as_str()) {
        Some("content_block_delta") => {
            if let Some(piece) = v["delta"]["text"].as_str() {
                text.push_str(piece);
                on_text(piece);
            }
        }
        Some("message_start") => usage.prompt_tokens = v["message"]["usage"]["input_tokens"].as_u64().map(|n| n as u32),
        Some("message_delta") => usage.completion_tokens = v["usage"]["output_tokens"].as_u64().map(|n| n as u32).or(usage.completion_tokens),
        Some("error") => return Err(anyhow!("anthropic reported an error mid-stream: {}", v["error"]["message"].as_str().unwrap_or("unknown"))),
        Some("message_stop") => return Ok(false),
        _ => {}
    }
    Ok(true)
}

impl LlmProvider for Anthropic {
    fn chat(&self, req: &ChatRequest) -> Result<String> {
        let url = format!("{}/v1/messages", self.base_url.trim_end_matches('/'));
        parse_chat(&http::post_json(&http::agent(self.timeout), &url, &self.headers()?, &request_body(req, false), "anthropic")?)
    }

    fn chat_stream(&self, req: &ChatRequest, on_text: &mut dyn FnMut(&str)) -> Result<Completion> {
        let url = format!("{}/v1/messages", self.base_url.trim_end_matches('/'));
        let mut reader = http::post_stream(&http::agent_stream(self.timeout), &url, &self.headers()?, &request_body(req, true), "anthropic", http::Retry::current())?;
        let (mut text, mut usage) = (String::new(), Usage::default());
        http::read_sse(&mut *reader, "anthropic", |ev, data| apply_stream_event(ev, data, &mut text, &mut usage, on_text))?;
        if text.is_empty() {
            return Err(anyhow!("anthropic streamed an empty answer"));
        }
        Ok(Completion { text, usage })
    }

    fn list_models(&self) -> Result<Vec<RemoteModel>> {
        let url = format!("{}/v1/models?limit=100", self.base_url.trim_end_matches('/'));
        let v = http::get_json(&http::agent(self.timeout.min(8)), &url, &self.headers()?, "anthropic")?;
        Ok(v["data"]
            .as_array()
            .map(|a| a.iter().filter_map(|m| Some(RemoteModel { id: m["id"].as_str()?.to_string(), ..Default::default() })).collect())
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_text_blocks_and_skips_others() {
        let v: Value = serde_json::from_str(r#"{"content":[{"type":"text","text":"a"},{"type":"tool_use"},{"type":"text","text":"b"}]}"#).unwrap();
        assert_eq!(parse_chat(&v).unwrap(), "ab");
        assert!(parse_chat(&serde_json::from_str(r#"{"content":[]}"#).unwrap()).is_err());
    }
}

#[cfg(test)]
mod stream_tests {
    use super::*;

    #[test]
    fn events_become_text_and_usage() {
        let (mut text, mut usage, mut seen) = (String::new(), Usage::default(), Vec::new());
        let mut on = |t: &str| seen.push(t.to_string());
        let events = [
            (Some("message_start"), r#"{"type":"message_start","message":{"usage":{"input_tokens":410}}}"#),
            (Some("content_block_delta"), r#"{"type":"content_block_delta","delta":{"type":"text_delta","text":"fix: "}}"#),
            (Some("content_block_delta"), r#"{"type":"content_block_delta","delta":{"type":"text_delta","text":"y"}}"#),
            (Some("message_delta"), r#"{"type":"message_delta","usage":{"output_tokens":5}}"#),
            (Some("ping"), r#"{"type":"ping"}"#),
        ];
        for (ev, data) in events {
            assert!(apply_stream_event(ev, data, &mut text, &mut usage, &mut on).unwrap());
        }
        assert!(!apply_stream_event(Some("message_stop"), r#"{"type":"message_stop"}"#, &mut text, &mut usage, &mut on).unwrap());
        assert_eq!(text, "fix: y");
        assert_eq!((usage.prompt_tokens, usage.completion_tokens), (Some(410), Some(5)));
        assert_eq!(seen, ["fix: ", "y"]);
    }

    #[test]
    fn an_error_event_is_reported() {
        let r = apply_stream_event(Some("error"), r#"{"type":"error","error":{"message":"overloaded"}}"#, &mut String::new(), &mut Usage::default(), &mut |_| {});
        assert!(r.unwrap_err().to_string().contains("overloaded"));
    }
}
