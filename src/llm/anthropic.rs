//! Doc: docs/modules/llm.md
use super::{http, ChatRequest, LlmProvider, RemoteModel};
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

impl LlmProvider for Anthropic {
    fn chat(&self, req: &ChatRequest) -> Result<String> {
        let messages: Vec<Value> = req.messages.iter().map(|m| json!({"role": m.role, "content": m.content})).collect();
        let mut body = json!({"model": req.model, "max_tokens": req.max_tokens, "temperature": req.temperature, "messages": messages});
        if let Some(s) = &req.system {
            body["system"] = json!(s);
        }
        let url = format!("{}/v1/messages", self.base_url.trim_end_matches('/'));
        parse_chat(&http::post_json(&http::agent(self.timeout), &url, &self.headers()?, &body, "anthropic")?)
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
