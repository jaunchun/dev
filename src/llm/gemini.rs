//! Doc: docs/modules/llm.md
use super::{http, ChatRequest, LlmProvider, RemoteModel};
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

impl LlmProvider for Gemini {
    fn chat(&self, req: &ChatRequest) -> Result<String> {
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
        let url = format!("{}/v1beta/models/{}:generateContent", self.base_url.trim_end_matches('/'), req.model);
        parse_chat(&http::post_json(&http::agent(self.timeout), &url, &self.headers()?, &body, "gemini")?)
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
