//! Doc: docs/modules/llm.md
use super::{http, ChatRequest, Completion, LlmProvider, RemoteModel, Usage};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};

pub struct Ollama {
    pub base_url: String,
    pub timeout: u64,
}

pub fn parse_chat(v: &Value) -> Result<String> {
    v["message"]["content"].as_str().map(|s| s.to_string()).ok_or_else(|| anyhow!("response had no message.content"))
}

pub fn parse_tags(v: &Value) -> Vec<RemoteModel> {
    v["models"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| {
                    let id = m["name"].as_str().or_else(|| m["model"].as_str())?.to_string();
                    let size_gb = m["size"].as_u64().map(|b| (b as f64 / 1_073_741_824.0) as f32);
                    let params_b = m["details"]["parameter_size"]
                        .as_str()
                        .and_then(|s| s.trim_end_matches(|c: char| c.is_alphabetic()).parse::<f32>().ok());
                    Some(RemoteModel { id, ctx: None, size_gb, params_b })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub const DEFAULT_NUM_CTX: u32 = 8192;

pub fn request_body(req: &ChatRequest, stream: bool) -> Value {
    let mut messages = Vec::new();
    if let Some(s) = &req.system {
        messages.push(json!({"role": "system", "content": s}));
    }
    for m in &req.messages {
        messages.push(json!({"role": m.role, "content": m.content}));
    }
    json!({
        "model": req.model,
        "messages": messages,
        "stream": stream,
        "options": {"temperature": req.temperature, "num_predict": req.max_tokens, "num_ctx": req.num_ctx.unwrap_or(DEFAULT_NUM_CTX)}
    })
}

/// Fold one line of Ollama's streamed answer into the running text. Returns `false` on the final line.
pub fn apply_stream_line(v: &Value, text: &mut String, usage: &mut Usage, on_text: &mut dyn FnMut(&str)) -> Result<bool> {
    if let Some(err) = v["error"].as_str() {
        return Err(anyhow!("ollama reported an error mid-stream: {err}"));
    }
    if let Some(piece) = v["message"]["content"].as_str() {
        if !piece.is_empty() {
            text.push_str(piece);
            on_text(piece);
        }
    }
    if v["done"].as_bool().unwrap_or(false) {
        usage.prompt_tokens = v["prompt_eval_count"].as_u64().map(|n| n as u32);
        usage.completion_tokens = v["eval_count"].as_u64().map(|n| n as u32);
        return Ok(false);
    }
    Ok(true)
}

impl LlmProvider for Ollama {
    fn chat(&self, req: &ChatRequest) -> Result<String> {
        let url = format!("{}/api/chat", self.base_url.trim_end_matches('/'));
        parse_chat(&http::post_json(&http::agent(self.timeout), &url, &[], &request_body(req, false), "ollama")?)
    }

    fn chat_stream(&self, req: &ChatRequest, on_text: &mut dyn FnMut(&str)) -> Result<Completion> {
        let url = format!("{}/api/chat", self.base_url.trim_end_matches('/'));
        let mut reader = http::post_stream(&http::agent_stream(self.timeout), &url, &[], &request_body(req, true), "ollama", http::Retry::current())?;
        let (mut text, mut usage) = (String::new(), Usage::default());
        http::read_ndjson(&mut *reader, "ollama", |v| apply_stream_line(v, &mut text, &mut usage, on_text))?;
        if text.is_empty() {
            return Err(anyhow!("ollama streamed an empty answer"));
        }
        Ok(Completion { text, usage })
    }

    fn list_models(&self) -> Result<Vec<RemoteModel>> {
        let url = format!("{}/api/tags", self.base_url.trim_end_matches('/'));
        Ok(parse_tags(&http::get_json(&http::agent(self.timeout.min(3)), &url, &[], "ollama")?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_give_size_and_parameter_count() {
        let v: Value = serde_json::from_str(
            r#"{"models":[{"name":"qwen2.5-coder:7b","size":4683087332,"details":{"parameter_size":"7.6B"}}]}"#,
        )
        .unwrap();
        let m = parse_tags(&v);
        assert_eq!(m[0].id, "qwen2.5-coder:7b");
        assert!((m[0].size_gb.unwrap() - 4.36).abs() < 0.05);
        assert_eq!(m[0].params_b, Some(7.6));
    }

    #[test]
    fn chat_content_is_extracted() {
        let v: Value = serde_json::from_str(r#"{"message":{"role":"assistant","content":"ok"}}"#).unwrap();
        assert_eq!(parse_chat(&v).unwrap(), "ok");
    }
}

#[cfg(test)]
mod stream_tests {
    use super::*;
    use crate::llm::http::test_server::*;
    use crate::llm::Message;

    fn req(num_ctx: Option<u32>) -> ChatRequest {
        ChatRequest { model: "m".into(), system: Some("sys".into()), messages: vec![Message { role: "user", content: "hi".into() }], max_tokens: 50, temperature: 0.2, num_ctx }
    }

    #[test]
    fn ndjson_pieces_arrive_in_order_with_token_counts() {
        let body = "{\"message\":{\"content\":\"feat\"},\"done\":false}\n{\"message\":{\"content\":\": go\"},\"done\":false}\n{\"message\":{\"content\":\"\"},\"done\":true,\"prompt_eval_count\":812,\"eval_count\":9}\n";
        let (base, handle) = serve(vec![ok_stream("application/x-ndjson", body)]);
        let mut pieces: Vec<String> = Vec::new();
        let done = Ollama { base_url: base, timeout: 5 }.chat_stream(&req(Some(16384)), &mut |t| pieces.push(t.to_string())).unwrap();
        assert_eq!(pieces, ["feat", ": go"]);
        assert_eq!(done.text, "feat: go");
        assert_eq!(done.usage.prompt_tokens, Some(812));
        let sent = handle.join().unwrap().remove(0);
        assert!(sent.contains("\"num_ctx\":16384") && sent.contains("\"stream\":true"), "{sent}");
    }

    #[test]
    fn the_requested_context_window_is_sent_and_defaults_to_8192() {
        assert_eq!(request_body(&req(None), false)["options"]["num_ctx"], 8192);
        assert_eq!(request_body(&req(Some(4096)), false)["options"]["num_ctx"], 4096);
    }

    #[test]
    fn an_error_line_is_reported() {
        let (base, _h) = serve(vec![ok_stream("application/x-ndjson", "{\"error\":\"model requires more system memory\"}\n")]);
        let err = Ollama { base_url: base, timeout: 5 }.chat_stream(&req(None), &mut |_| {}).unwrap_err().to_string();
        assert!(err.contains("more system memory"), "{err}");
    }
}
