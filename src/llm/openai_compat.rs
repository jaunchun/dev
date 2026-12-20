//! Doc: docs/modules/llm.md
use super::{http, ChatRequest, LlmProvider, RemoteModel};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};

pub struct OpenAiCompat {
    pub id: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub timeout: u64,
}

impl OpenAiCompat {
    fn headers(&self) -> Vec<(&'static str, String)> {
        let mut h = vec![("Content-Type", "application/json".to_string())];
        if let Some(k) = &self.api_key {
            h.push(("Authorization", format!("Bearer {k}")));
        }
        h
    }
}

pub fn request_body(req: &ChatRequest) -> Value {
    let mut messages = Vec::new();
    if let Some(s) = &req.system {
        messages.push(json!({"role": "system", "content": s}));
    }
    for m in &req.messages {
        messages.push(json!({"role": m.role, "content": m.content}));
    }
    json!({"model": req.model, "messages": messages, "max_tokens": req.max_tokens, "temperature": req.temperature, "stream": false})
}

pub fn parse_chat(v: &Value) -> Result<String> {
    v["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow!("response had no choices[0].message.content"))
}

pub fn parse_models(v: &Value) -> Vec<RemoteModel> {
    v["data"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| {
                    let id = m["id"].as_str()?.to_string();
                    let ctx = m["context_length"].as_u64().or_else(|| m["max_model_len"].as_u64()).map(|c| c as u32);
                    Some(RemoteModel { id, ctx, ..Default::default() })
                })
                .collect()
        })
        .unwrap_or_default()
}

impl LlmProvider for OpenAiCompat {
    fn chat(&self, req: &ChatRequest) -> Result<String> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let v = http::post_json(&http::agent(self.timeout), &url, &self.headers(), &request_body(req), &self.id)?;
        parse_chat(&v)
    }

    fn list_models(&self) -> Result<Vec<RemoteModel>> {
        let url = format!("{}/models", self.base_url.trim_end_matches('/'));
        let v = http::get_json(&http::agent(self.timeout.min(8)), &url, &self.headers(), &self.id)?;
        Ok(parse_models(&v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::Message;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn serve_once(response_body: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut data: Vec<u8> = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let n = s.read(&mut chunk).unwrap();
                data.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&data).to_string();
                if let Some(split) = text.find("\r\n\r\n") {
                    let len = text[..split]
                        .lines()
                        .find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                        .unwrap_or(0);
                    if data.len() >= split + 4 + len {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let req = String::from_utf8_lossy(&data).to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_body.len(),
                response_body
            );
            s.write_all(resp.as_bytes()).unwrap();
            req
        });
        (format!("http://{addr}/v1"), handle)
    }

    #[test]
    fn chat_hits_the_right_path_with_auth_and_parses_the_answer() {
        let (base, handle) = serve_once(r#"{"choices":[{"message":{"role":"assistant","content":"feat: add popup"}}]}"#);
        let p = OpenAiCompat { id: "t".into(), base_url: base, api_key: Some("k123".into()), timeout: 5 };
        let out = p
            .chat(&ChatRequest {
                model: "m".into(),
                system: Some("sys".into()),
                messages: vec![Message { role: "user", content: "hi".into() }],
                max_tokens: 50,
                temperature: 0.2,
            })
            .unwrap();
        assert_eq!(out, "feat: add popup");
        let raw = handle.join().unwrap();
        assert!(raw.starts_with("POST /v1/chat/completions"));
        assert!(raw.to_lowercase().contains("authorization: bearer k123"));
        assert!(raw.contains("\"role\":\"system\""));
    }

    #[test]
    fn lists_models_with_optional_context() {
        let v: Value = serde_json::from_str(r#"{"data":[{"id":"a","context_length":8192},{"id":"b"}]}"#).unwrap();
        let m = parse_models(&v);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].ctx, Some(8192));
        assert_eq!(m[1].ctx, None);
    }

    #[test]
    fn missing_content_is_a_clear_error() {
        let v: Value = serde_json::from_str(r#"{"error":"nope"}"#).unwrap();
        assert!(parse_chat(&v).unwrap_err().to_string().contains("choices[0]"));
    }
}
