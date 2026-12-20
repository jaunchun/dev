//! Doc: docs/modules/catalog.md
use super::providers::{self, Resolved};
use super::RemoteModel;
use crate::config::{self, Config};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelInfo {
    pub provider: String,
    pub id: String,
    #[serde(default)]
    pub ctx: Option<u32>,
    #[serde(default)]
    pub price_in: Option<f64>,
    #[serde(default)]
    pub price_out: Option<f64>,
    #[serde(default)]
    pub params_b: Option<f32>,
    #[serde(default)]
    pub size_gb: Option<f32>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(skip)]
    pub live: bool,
    #[serde(skip)]
    pub local: bool,
}

impl ModelInfo {
    pub fn spec(&self) -> String {
        format!("{}/{}", self.provider, self.id)
    }

    pub fn has(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }
}

pub enum State {
    Live(usize),
    Unconfigured(String),
    Unreachable(String),
}

pub struct ProviderStatus {
    pub id: String,
    pub label: String,
    pub state: State,
}

pub struct Catalog {
    pub models: Vec<ModelInfo>,
    pub status: Vec<ProviderStatus>,
}

pub fn bundled() -> Vec<ModelInfo> {
    serde_json::from_str(include_str!("../../data/models.json")).expect("data/models.json is valid")
}

pub fn infer_tags(id: &str) -> Vec<String> {
    let l = id.to_lowercase();
    let mut t = Vec::new();
    if ["coder", "codestral", "code", "devstral", "starcoder"].iter().any(|k| l.contains(k)) {
        t.push("coding");
    }
    if ["vision", "-vl", "llava", "gemma3", "pixtral", "4o", "gemini"].iter().any(|k| l.contains(k)) {
        t.push("vision");
    }
    if ["r1", "reason", "thinking", "o1", "o3", "o4", "qwq"].iter().any(|k| l.contains(k)) {
        t.push("reasoning");
    }
    if ["mini", "nano", "flash", "haiku", "instant", "lite", "-1b", "-3b"].iter().any(|k| l.contains(k)) {
        t.push("fast");
    }
    t.into_iter().map(String::from).collect()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Serialize, Deserialize)]
struct CacheFile {
    fetched_at: u64,
    models: Vec<RemoteModel>,
}

fn cached_or_fetch(r: &Resolved, timeout: u64, refresh: bool) -> Result<Vec<RemoteModel>> {
    let ttl = if r.local { 20 } else { 3600 };
    let path = config::data_dir().join("cache").join(format!("models-{}.json", r.id));
    if !refresh {
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(c) = serde_json::from_str::<CacheFile>(&text) {
                if now().saturating_sub(c.fetched_at) < ttl {
                    return Ok(c.models);
                }
            }
        }
    }
    let models = r.client(timeout.min(8))?.list_models()?;
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(&path, serde_json::to_string(&CacheFile { fetched_at: now(), models: models.clone() })?);
    Ok(models)
}

pub fn merge(models: &mut Vec<ModelInfo>, provider: &str, local: bool, remote: &[RemoteModel]) {
    let strip = |s: &str| s.strip_suffix(":latest").unwrap_or(s).to_string();
    let mut seen = vec![false; models.len()];
    for r in remote {
        let rid = strip(&r.id);
        let hit = models.iter().position(|m| m.provider == provider && strip(&m.id) == rid);
        match hit {
            Some(i) => {
                if i < seen.len() {
                    seen[i] = true;
                }
                let m = &mut models[i];
                m.live = true;
                m.size_gb = r.size_gb.or(m.size_gb);
                m.params_b = r.params_b.or(m.params_b);
                m.ctx = r.ctx.or(m.ctx);
                m.note = None;
            }
            None => {
                let mut tags = infer_tags(&r.id);
                tags.push(if local { "local" } else { "cloud" }.into());
                models.push(ModelInfo {
                    provider: provider.into(),
                    id: r.id.clone(),
                    ctx: r.ctx,
                    params_b: r.params_b,
                    size_gb: r.size_gb,
                    tags,
                    live: true,
                    local,
                    ..Default::default()
                });
            }
        }
    }
    for (i, m) in models.iter_mut().enumerate() {
        if m.provider == provider && !m.live && i < seen.len() {
            m.note = Some(if provider == "ollama" {
                format!("not installed: ollama pull {}", m.id)
            } else {
                "not in this provider's model list".to_string()
            });
        }
    }
}

pub fn gather(config: &Config, refresh: bool) -> Catalog {
    let mut models = bundled();
    for m in &mut models {
        m.local = providers::resolve(config, &m.provider).map(|r| r.local).unwrap_or(false);
        let tag = if m.local { "local" } else { "cloud" };
        if !m.has(tag) {
            m.tags.push(tag.into());
        }
    }
    let ids = providers::all_ids(config);
    let resolved: Vec<Resolved> = ids.iter().filter_map(|id| providers::resolve(config, id).ok()).collect();
    let timeout = config.llm.timeout_secs;
    let results: Vec<(usize, Result<Vec<RemoteModel>>)> = std::thread::scope(|s| {
        let handles: Vec<_> = resolved
            .iter()
            .enumerate()
            .filter(|(_, r)| r.configured())
            .map(|(i, r)| s.spawn(move || (i, cached_or_fetch(r, timeout, refresh))))
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let mut status = Vec::new();
    for (i, r) in resolved.iter().enumerate() {
        let state = match results.iter().find(|(j, _)| *j == i) {
            Some((_, Ok(list))) => {
                merge(&mut models, &r.id, r.local, list);
                State::Live(list.len())
            }
            Some((_, Err(e))) => State::Unreachable(format!("{e:#}")),
            None => State::Unconfigured(r.problem().unwrap_or_default()),
        };
        status.push(ProviderStatus { id: r.id.clone(), label: r.label.clone(), state });
    }
    let order = |p: &str| ids.iter().position(|i| i == p).unwrap_or(usize::MAX);
    models.sort_by(|a, b| b.live.cmp(&a.live).then(order(&a.provider).cmp(&order(&b.provider))).then(a.id.cmp(&b.id)));
    Catalog { models, status }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_table_is_valid_and_unique() {
        let b = bundled();
        assert!(b.len() > 20);
        let mut specs: Vec<String> = b.iter().map(|m| m.spec()).collect();
        specs.sort();
        let n = specs.len();
        specs.dedup();
        assert_eq!(n, specs.len(), "duplicate model in data/models.json");
    }

    #[test]
    fn tags_are_inferred_from_names() {
        assert!(infer_tags("qwen2.5-coder:7b").contains(&"coding".to_string()));
        assert!(infer_tags("llama3.2-vision:11b").contains(&"vision".to_string()));
        assert!(infer_tags("deepseek-r1:14b").contains(&"reasoning".to_string()));
        assert!(infer_tags("gpt-4o-mini").contains(&"fast".to_string()));
    }

    #[test]
    fn live_models_override_and_extend_the_bundled_table() {
        let mut m = bundled();
        for x in &mut m {
            x.local = x.provider == "ollama";
        }
        let remote = vec![
            RemoteModel { id: "qwen2.5-coder:7b".into(), ctx: None, size_gb: Some(4.4), params_b: Some(7.6) },
            RemoteModel { id: "mystery:1b".into(), ctx: None, size_gb: Some(0.8), params_b: Some(1.0) },
        ];
        merge(&mut m, "ollama", true, &remote);
        let q = m.iter().find(|x| x.id == "qwen2.5-coder:7b").unwrap();
        assert!(q.live);
        assert_eq!(q.size_gb, Some(4.4));
        let n = m.iter().find(|x| x.id == "mystery:1b").unwrap();
        assert!(n.live && n.has("local"));
        let missing = m.iter().find(|x| x.id == "qwen2.5-coder:14b").unwrap();
        assert!(!missing.live);
        assert!(missing.note.as_deref().unwrap().contains("ollama pull qwen2.5-coder:14b"));
    }

    #[test]
    fn latest_suffix_matches() {
        let mut m = vec![ModelInfo { provider: "ollama".into(), id: "llama3.1".into(), ..Default::default() }];
        merge(&mut m, "ollama", true, &[RemoteModel { id: "llama3.1:latest".into(), ..Default::default() }]);
        assert_eq!(m.len(), 1);
        assert!(m[0].live);
    }
}

impl Catalog {
    pub fn problem(&self, provider: &str) -> Option<String> {
        self.status.iter().find(|s| s.id == provider).and_then(|s| match &s.state {
            State::Live(_) => None,
            State::Unconfigured(why) => Some(why.clone()),
            State::Unreachable(_) => Some("not reachable (is the server up? `dev doctor` has details)".to_string()),
        })
    }

    pub fn find(&self, spec: &str) -> Option<&ModelInfo> {
        let strip = |s: &str| s.strip_suffix(":latest").unwrap_or(s).to_string();
        let want = strip(spec);
        self.models.iter().find(|m| strip(&m.spec()) == want)
    }
}

pub fn synthesize(provider: &str, id: &str, local: bool, live: bool) -> ModelInfo {
    let mut tags = infer_tags(id);
    tags.push(if local { "local" } else { "cloud" }.into());
    ModelInfo { provider: provider.into(), id: id.into(), tags, live, local, ..Default::default() }
}
