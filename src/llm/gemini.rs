//! Doc: docs/modules/llm.md
use super::{http, ChatRequest, Completion, LlmProvider, RemoteModel, Usage};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};

pub struct Gemini {
    pub base_url: String,
    pub api_key: Option<String>,
    pub timeout: u64,
}

impl Gemini {
    fn headers(&self) -> Result<Vec<(&'static str, String)>> {
        let key = self.api_key.clone().ok_or_else(|| anyhow!("no API key for gemini (set GEMINI_API_KEY or run `dev key set gemini`)"))?;
        Ok(vec![("x-goog-api-key", key), ("Content-Type", "application/json".to_string())])
    }
}

pub fn parse_chat(v: &Value) -> Result<String> {
    let text: String = v["candidates"][0]["content"]["parts"]
        .as_array()
        .map(|p| p.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join(""))
        .unwrap_or_default();
    if text.is_empty() {
        Err(anyhow!("response had no candidates[0] text"))
    } else {
        Ok(text)
    }
}

fn request_body(req: &ChatRequest) -> Value {
    let contents: Vec<Value> = req
        .messages
        .iter()
        .map(|m| json!({"role": if m.role == "assistant" { "model" } else { "user" }, "parts": [{"text": m.content}]}))
        .collect();
    let mut body = json!({
        "contents": contents,
        "generationConfig": {"temperature": req.temperature, "maxOutputTokens": req.max_tokens}
    });
    if let Some(s) = &req.system {
        body["systemInstruction"] = json!({"parts": [{"text": s}]});
    }
    body
}

/// Fold one streamed chunk (a partial `generateContent` response) into the running answer.
pub fn apply_stream_chunk(data: &str, text: &mut String, usage: &mut Usage, on_text: &mut dyn FnMut(&str)) -> Result<bool> {
    let v: Value = serde_json::from_str(data).map_err(|e| anyhow!("the stream sent something that is not JSON: {e}"))?;
    if let Some(msg) = v["error"]["message"].as_str() {
        return Err(anyhow!("gemini reported an error mid-stream: {msg}"));
    }
    if let Some(parts) = v["candidates"][0]["content"]["parts"].as_array() {
        for p in parts {
            if let Some(piece) = p["text"].as_str() {
                text.push_str(piece);
                on_text(piece);
            }
        }
    }
    if let Some(n) = v["usageMetadata"]["promptTokenCount"].as_u64() {
        usage.prompt_tokens = Some(n as u32);
    }
    if let Some(n) = v["usageMetadata"]["candidatesTokenCount"].as_u64() {
        usage.completion_tokens = Some(n as u32);
    }
    Ok(true)
}

impl LlmProvider for Gemini {
    fn chat(&self, req: &ChatRequest) -> Result<String> {
        let url = format!("{}/v1beta/models/{}:generateContent", self.base_url.trim_end_matches('/'), req.model);
        parse_chat(&http::post_json(&http::agent(self.timeout), &url, &self.headers()?, &request_body(req), "gemini")?)
    }

    fn chat_stream(&self, req: &ChatRequest, on_text: &mut dyn FnMut(&str)) -> Result<Completion> {
        let url = format!("{}/v1beta/models/{}:streamGenerateContent?alt=sse", self.base_url.trim_end_matches('/'), req.model);
        let mut reader = http::post_stream(&http::agent_stream(self.timeout), &url, &self.headers()?, &request_body(req), "gemini", http::Retry::current())?;
        let (mut text, mut usage) = (String::new(), Usage::default());
        http::read_sse(&mut *reader, "gemini", |_, data| apply_stream_chunk(data, &mut text, &mut usage, on_text))?;
        if text.is_empty() {
            return Err(anyhow!("gemini streamed an empty answer"));
        }
        Ok(Completion { text, usage })
    }

    fn list_models(&self) -> Result<Vec<RemoteModel>> {
        let url = format!("{}/v1beta/models?pageSize=100", self.base_url.trim_end_matches('/'));
        let v = http::get_json(&http::agent(self.timeout.min(8)), &url, &self.headers()?, "gemini")?;
        Ok(v["models"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|m| m["supportedGenerationMethods"].as_array().map(|g| g.iter().any(|x| x == "generateContent")).unwrap_or(true))
                    .filter_map(|m| {
                        let id = m["name"].as_str()?.trim_start_matches("models/").to_string();
                        Some(RemoteModel { id, ctx: m["inputTokenLimit"].as_u64().map(|c| c as u32), ..Default::default() })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_candidate_text() {
        let v: Value = serde_json::from_str(r#"{"candidates":[{"content":{"parts":[{"text":"hi "},{"text":"there"}]}}]}"#).unwrap();
        assert_eq!(parse_chat(&v).unwrap(), "hi there");
    }
}

#[cfg(test)]
mod stream_tests {
    use super::*;

    #[test]
    fn chunks_add_up_and_usage_is_read() {
        let (mut text, mut usage) = (String::new(), Usage::default());
        apply_stream_chunk(r#"{"candidates":[{"content":{"parts":[{"text":"feat"}]}}]}"#, &mut text, &mut usage, &mut |_| {}).unwrap();
        apply_stream_chunk(r#"{"candidates":[{"content":{"parts":[{"text":": x"}]}}],"usageMetadata":{"promptTokenCount":90,"candidatesTokenCount":4}}"#, &mut text, &mut usage, &mut |_| {}).unwrap();
        assert_eq!(text, "feat: x");
        assert_eq!((usage.prompt_tokens, usage.completion_tokens), (Some(90), Some(4)));
        assert!(apply_stream_chunk(r#"{"error":{"message":"quota"}}"#, &mut text, &mut usage, &mut |_| {}).unwrap_err().to_string().contains("quota"));
    }
}
