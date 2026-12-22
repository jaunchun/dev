//! Doc: docs/modules/llm.md
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// How many times a request is retried after HTTP 429 or a 5xx answer (`llm.retries`).
static RETRIES: AtomicU32 = AtomicU32::new(3);

pub fn configure(retries: u32) {
    RETRIES.store(retries.min(10), Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy)]
pub struct Retry {
    pub max: u32,
    pub base_ms: u64,
}

impl Retry {
    pub fn current() -> Retry {
        Retry { max: RETRIES.load(Ordering::Relaxed), base_ms: 500 }
    }
}

pub fn agent(timeout_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout(Duration::from_secs(timeout_secs.max(2)))
        .user_agent(concat!("dev/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// For streamed answers the clock restarts with every chunk: a slow model that keeps talking is fine,
/// a server that goes silent for `timeout_secs` is not.
pub fn agent_stream(timeout_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(timeout_secs.max(5)))
        .timeout_write(Duration::from_secs(10))
        .user_agent(concat!("dev/", env!("CARGO_PKG_VERSION")))
        .build()
}

pub fn explain(e: ureq::Error, who: &str) -> anyhow::Error {
    match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            let snippet: String = body.chars().take(300).collect();
            anyhow!("{who} answered HTTP {code}: {snippet}")
        }
        ureq::Error::Transport(t) => anyhow!("could not reach {who}: {t}"),
    }
}

pub fn is_retryable(code: u16) -> bool {
    matches!(code, 408 | 429 | 500 | 502 | 503 | 504 | 529)
}

/// Wait before retry number `attempt` (0 for the first retry): doubling from `base_ms`, or the
/// server's own `Retry-After` (in seconds) when it sent one, never more than 30 seconds.
pub fn backoff_delay(attempt: u32, base_ms: u64, retry_after_secs: Option<u64>) -> Duration {
    match retry_after_secs {
        Some(s) => Duration::from_secs(s.min(30)),
        None => Duration::from_millis(base_ms.saturating_mul(1u64 << attempt.min(6)).min(30_000)),
    }
}

/// Send a request, retrying on retryable statuses. `build` makes a fresh request for every attempt.
pub fn send_with_retry(build: &dyn Fn() -> std::result::Result<ureq::Response, ureq::Error>, who: &str, retry: Retry) -> Result<ureq::Response> {
    let mut attempt = 0u32;
    loop {
        match build() {
            Ok(resp) => return Ok(resp),
            Err(ureq::Error::Status(code, resp)) if is_retryable(code) && attempt < retry.max => {
                let after = resp.header("retry-after").and_then(|v| v.trim().parse::<u64>().ok());
                let wait = backoff_delay(attempt, retry.base_ms, after);
                eprintln!("dev: {who} answered HTTP {code}; retrying in {:.1}s ({}/{})", wait.as_secs_f32(), attempt + 1, retry.max);
                std::thread::sleep(wait);
                attempt += 1;
            }
            Err(e) => return Err(explain(e, who)),
        }
    }
}

pub fn get_json(agent: &ureq::Agent, url: &str, headers: &[(&str, String)], who: &str) -> Result<Value> {
    let build = || {
        let mut req = agent.get(url);
        for (k, v) in headers {
            req = req.set(k, v);
        }
        req.call()
    };
    send_with_retry(&build, who, Retry::current())?.into_json().map_err(|e| anyhow!("{who} sent invalid JSON: {e}"))
}

pub fn post_json(agent: &ureq::Agent, url: &str, headers: &[(&str, String)], body: &Value, who: &str) -> Result<Value> {
    post_json_with(agent, url, headers, body, who, Retry::current())
}

pub fn post_json_with(agent: &ureq::Agent, url: &str, headers: &[(&str, String)], body: &Value, who: &str, retry: Retry) -> Result<Value> {
    let build = || {
        let mut req = agent.post(url);
        for (k, v) in headers {
            req = req.set(k, v);
        }
        req.send_json(body.clone())
    };
    send_with_retry(&build, who, retry)?.into_json().map_err(|e| anyhow!("{who} sent invalid JSON: {e}"))
}

/// POST and hand back the body as a line reader, for server-sent events or line-delimited JSON.
pub fn post_stream(agent: &ureq::Agent, url: &str, headers: &[(&str, String)], body: &Value, who: &str, retry: Retry) -> Result<Box<dyn BufRead>> {
    let build = || {
        let mut req = agent.post(url);
        for (k, v) in headers {
            req = req.set(k, v);
        }
        req.send_json(body.clone())
    };
    let resp = send_with_retry(&build, who, retry)?;
    Ok(Box::new(BufReader::new(resp.into_reader())))
}

/// Read server-sent events. `on_event(event_name, data)` runs for every `data:` line; return `false` to stop.
pub fn read_sse(reader: &mut dyn BufRead, who: &str, mut on_event: impl FnMut(Option<&str>, &str) -> Result<bool>) -> Result<()> {
    let mut event: Option<String> = None;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|e| anyhow!("the stream from {who} broke off: {e}"))?;
        if n == 0 {
            return Ok(());
        }
        let l = line.trim_end_matches(['\r', '\n']);
        if l.is_empty() {
            event = None;
        } else if let Some(name) = l.strip_prefix("event:") {
            event = Some(name.trim().to_string());
        } else if let Some(data) = l.strip_prefix("data:") {
            if !on_event(event.as_deref(), data.trim_start())? {
                return Ok(());
            }
        }
    }
}

/// Read line-delimited JSON (Ollama). Blank lines are skipped; return `false` to stop.
pub fn read_ndjson(reader: &mut dyn BufRead, who: &str, mut on_value: impl FnMut(&Value) -> Result<bool>) -> Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|e| anyhow!("the stream from {who} broke off: {e}"))?;
        if n == 0 {
            return Ok(());
        }
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(l).map_err(|e| anyhow!("{who} sent a stream line that is not JSON: {e}"))?;
        if !on_value(&v)? {
            return Ok(());
        }
    }
}

#[cfg(test)]
pub mod test_server {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Serve one canned HTTP response per connection, in order. Returns the base URL and a handle that yields the raw requests.
    pub fn serve(responses: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for resp in responses {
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
                seen.push(String::from_utf8_lossy(&data).to_string());
                s.write_all(resp.as_bytes()).unwrap();
            }
            seen
        });
        (format!("http://{addr}"), handle)
    }

    pub fn ok_json(body: &str) -> String {
        format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body)
    }

    pub fn ok_stream(content_type: &str, body: &str) -> String {
        format!("HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body)
    }

    pub fn status(code: u16, extra_headers: &str, body: &str) -> String {
        format!("HTTP/1.1 {code} X\r\n{extra_headers}Content-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body)
    }
}

#[cfg(test)]
mod tests {
    use super::test_server::*;
    use super::*;
    use serde_json::json;

    const FAST: Retry = Retry { max: 3, base_ms: 1 };

    #[test]
    fn backoff_doubles_and_honours_retry_after() {
        assert_eq!(backoff_delay(0, 500, None), Duration::from_millis(500));
        assert_eq!(backoff_delay(1, 500, None), Duration::from_millis(1000));
        assert_eq!(backoff_delay(2, 500, None), Duration::from_millis(2000));
        assert_eq!(backoff_delay(0, 500, Some(2)), Duration::from_secs(2));
        assert_eq!(backoff_delay(0, 500, Some(3600)), Duration::from_secs(30));
    }

    #[test]
    fn only_rate_limits_and_server_errors_are_retried() {
        for c in [429, 500, 502, 503, 504] {
            assert!(is_retryable(c), "{c}");
        }
        for c in [400, 401, 403, 404, 422] {
            assert!(!is_retryable(c), "{c}");
        }
    }

    #[test]
    fn a_503_then_a_200_succeeds() {
        let (base, handle) = serve(vec![status(503, "", "busy"), status(429, "Retry-After: 0\r\n", "slow down"), ok_json(r#"{"ok":true}"#)]);
        let v = post_json_with(&agent(5), &format!("{base}/x"), &[], &json!({}), "t", FAST).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(handle.join().unwrap().len(), 3);
    }

    #[test]
    fn it_gives_up_after_the_retry_budget_and_reports_the_last_status() {
        let (base, handle) = serve(vec![status(503, "", "a"), status(503, "", "b"), status(503, "", "c")]);
        let err = post_json_with(&agent(5), &format!("{base}/x"), &[], &json!({}), "t", Retry { max: 2, base_ms: 1 }).unwrap_err().to_string();
        assert!(err.contains("HTTP 503") && err.contains('c'), "{err}");
        assert_eq!(handle.join().unwrap().len(), 3);
    }

    #[test]
    fn a_400_is_not_retried() {
        let (base, handle) = serve(vec![status(400, "", "bad request")]);
        let err = post_json_with(&agent(5), &format!("{base}/x"), &[], &json!({}), "t", FAST).unwrap_err().to_string();
        assert!(err.contains("HTTP 400"), "{err}");
        assert_eq!(handle.join().unwrap().len(), 1);
    }

    #[test]
    fn retries_can_be_switched_off() {
        let (base, handle) = serve(vec![status(503, "", "no")]);
        let err = post_json_with(&agent(5), &format!("{base}/x"), &[], &json!({}), "t", Retry { max: 0, base_ms: 1 }).unwrap_err().to_string();
        assert!(err.contains("HTTP 503"));
        assert_eq!(handle.join().unwrap().len(), 1);
    }

    #[test]
    fn sse_lines_are_split_into_events() {
        let text = "event: a\ndata: one\n\n: comment\ndata:two\r\n\ndata: [DONE]\n";
        let mut got = Vec::new();
        read_sse(&mut text.as_bytes(), "t", |ev, d| {
            got.push((ev.map(str::to_string), d.to_string()));
            Ok(d != "[DONE]")
        })
        .unwrap();
        assert_eq!(got, vec![(Some("a".into()), "one".into()), (None, "two".into()), (None, "[DONE]".into())]);
    }

    #[test]
    fn ndjson_skips_blank_lines_and_rejects_garbage() {
        let mut n = 0;
        read_ndjson(&mut "{\"a\":1}\n\n{\"a\":2}\n".as_bytes(), "t", |_| {
            n += 1;
            Ok(true)
        })
        .unwrap();
        assert_eq!(n, 2);
        assert!(read_ndjson(&mut "nope\n".as_bytes(), "t", |_| Ok(true)).is_err());
    }
}
