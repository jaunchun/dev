//! Doc: docs/modules/llm.md
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::time::Duration;

pub fn agent(timeout_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout(Duration::from_secs(timeout_secs.max(2)))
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

pub fn get_json(agent: &ureq::Agent, url: &str, headers: &[(&str, String)], who: &str) -> Result<Value> {
    let mut req = agent.get(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    req.call().map_err(|e| explain(e, who))?.into_json().map_err(|e| anyhow!("{who} sent invalid JSON: {e}"))
}

pub fn post_json(agent: &ureq::Agent, url: &str, headers: &[(&str, String)], body: &Value, who: &str) -> Result<Value> {
    let mut req = agent.post(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    req.send_json(body.clone())
        .map_err(|e| explain(e, who))?
        .into_json()
        .map_err(|e| anyhow!("{who} sent invalid JSON: {e}"))
}
