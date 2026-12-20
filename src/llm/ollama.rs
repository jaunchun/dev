//! Doc: docs/modules/llm.md
use super::{http, ChatRequest, LlmProvider, RemoteModel};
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

impl LlmProvider for Ollama {
    fn chat(&self, req: &ChatRequest) -> Result<String> {
        let mut messages = Vec::new();
        if let Some(s) = &req.system {
            messages.push(json!({"role": "system", "content": s}));
        }
        for m in &req.messages {
            messages.push(json!({"role": m.role, "content": m.content}));
        }
        let body = json!({
            "model": req.model,
            "messages": messages,
            "stream": false,
            "options": {"temperature": req.temperature, "num_predict": req.max_tokens, "num_ctx": 8192}
        });
        let url = format!("{}/api/chat", self.base_url.trim_end_matches('/'));
        parse_chat(&http::post_json(&http::agent(self.timeout), &url, &[], &body, "ollama")?)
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
