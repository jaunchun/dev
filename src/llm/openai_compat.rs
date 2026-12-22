//! Doc: docs/modules/llm.md
use super::{http, ChatRequest, Completion, LlmProvider, RemoteModel, Usage};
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

/// Fold one server-sent event (the text after `data:`) into the running answer.
/// Returns `false` once the server says it is done.
pub fn apply_stream_event(data: &str, text: &mut String, usage: &mut Usage, on_text: &mut dyn FnMut(&str)) -> Result<bool> {
    if data.trim() == "[DONE]" {
        return Ok(false);
    }
    let v: Value = serde_json::from_str(data).map_err(|e| anyhow!("the stream sent something that is not JSON: {e}"))?;
    if let Some(err) = v.get("error") {
        let msg = err["message"].as_str().or_else(|| err.as_str()).unwrap_or("unknown error");
        return Err(anyhow!("the server reported an error mid-stream: {msg}"));
    }
    if let Some(piece) = v["choices"][0]["delta"]["content"].as_str() {
        if !piece.is_empty() {
            text.push_str(piece);
            on_text(piece);
        }
    }
    if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
        usage.prompt_tokens = u["prompt_tokens"].as_u64().map(|n| n as u32).or(usage.prompt_tokens);
        usage.completion_tokens = u["completion_tokens"].as_u64().map(|n| n as u32).or(usage.completion_tokens);
    }
    Ok(true)
}

/// Servers that do not know `stream` answer 400/404/422/501 right away; then we ask again without streaming.
pub fn stream_unsupported(e: &anyhow::Error) -> bool {
    let m = e.to_string();
    ["HTTP 400", "HTTP 404", "HTTP 422", "HTTP 501"].iter().any(|c| m.contains(c))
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

    fn chat_stream(&self, req: &ChatRequest, on_text: &mut dyn FnMut(&str)) -> Result<Completion> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let mut body = request_body(req);
        body["stream"] = json!(true);
        body["stream_options"] = json!({"include_usage": true});
        let mut reader = match http::post_stream(&http::agent_stream(self.timeout), &url, &self.headers(), &body, &self.id, http::Retry::current()) {
            Ok(r) => r,
            Err(e) if stream_unsupported(&e) => {
                let text = self.chat(req)?;
                on_text(&text);
                return Ok(Completion { text, usage: Usage::default() });
            }
            Err(e) => return Err(e),
        };
        let (mut text, mut usage) = (String::new(), Usage::default());
        http::read_sse(&mut *reader, &self.id, |_, data| apply_stream_event(data, &mut text, &mut usage, on_text))?;
        if text.is_empty() {
            return Err(anyhow!("{} streamed an empty answer", self.id));
        }
        Ok(Completion { text, usage })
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
                num_ctx: None,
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

#[cfg(test)]
mod stream_tests {
    use super::*;
    use crate::llm::http::test_server::*;
    use crate::llm::Message;

    fn req() -> ChatRequest {
        ChatRequest { model: "m".into(), system: Some("sys".into()), messages: vec![Message { role: "user", content: "hi".into() }], max_tokens: 50, temperature: 0.2, num_ctx: None }
    }

    fn client(base: String) -> OpenAiCompat {
        OpenAiCompat { id: "t".into(), base_url: format!("{base}/v1"), api_key: None, timeout: 5 }
    }

    #[test]
    fn streaming_delivers_pieces_in_order_and_reports_usage() {
        let body = "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"feat: \"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"add x\"}}]}\n\ndata: {\"choices\":[],\"usage\":{\"prompt_tokens\":321,\"completion_tokens\":7}}\n\ndata: [DONE]\n\n";
        let (base, handle) = serve(vec![ok_stream("text/event-stream", body)]);
        let mut pieces: Vec<String> = Vec::new();
        let done = client(base).chat_stream(&req(), &mut |t| pieces.push(t.to_string())).unwrap();
        assert_eq!(pieces, ["feat: ", "add x"]);
        assert_eq!(done.text, "feat: add x");
        assert_eq!((done.usage.prompt_tokens, done.usage.completion_tokens), (Some(321), Some(7)));
        let sent = handle.join().unwrap().remove(0);
        assert!(sent.contains("\"stream\":true") && sent.contains("include_usage"), "{sent}");
    }

    #[test]
    fn a_server_that_rejects_streaming_gets_a_plain_request_instead() {
        let (base, handle) = serve(vec![status(400, "", "stream_options not supported"), ok_json(r#"{"choices":[{"message":{"content":"fix: y"}}]}"#)]);
        let mut pieces: Vec<String> = Vec::new();
        let done = client(base).chat_stream(&req(), &mut |t| pieces.push(t.to_string())).unwrap();
        assert_eq!(done.text, "fix: y");
        assert_eq!(pieces, ["fix: y"]);
        let sent = handle.join().unwrap();
        assert!(sent[1].contains("\"stream\":false"), "{}", sent[1]);
    }

    #[test]
    fn an_error_in_the_middle_of_the_stream_is_reported() {
        let body = "data: {\"choices\":[{\"delta\":{\"content\":\"ab\"}}]}\n\ndata: {\"error\":{\"message\":\"out of memory\"}}\n\n";
        let (base, _h) = serve(vec![ok_stream("text/event-stream", body)]);
        let err = client(base).chat_stream(&req(), &mut |_| {}).unwrap_err().to_string();
        assert!(err.contains("out of memory"), "{err}");
    }

    #[test]
    fn an_empty_stream_is_an_error_not_an_empty_commit() {
        let (base, _h) = serve(vec![ok_stream("text/event-stream", "data: [DONE]\n\n")]);
        assert!(client(base).chat_stream(&req(), &mut |_| {}).unwrap_err().to_string().contains("empty"));
    }
}
