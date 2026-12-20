//! Doc: docs/modules/providers.md
use super::{anthropic::Anthropic, gemini::Gemini, keys, ollama::Ollama, openai_compat::OpenAiCompat, LlmProvider};
use crate::config::Config;
use crate::error::usage;
use anyhow::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    OpenAi,
    Ollama,
    Anthropic,
    Gemini,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s.to_lowercase().as_str() {
            "openai" | "openai-compatible" => Some(Kind::OpenAi),
            "ollama" => Some(Kind::Ollama),
            "anthropic" => Some(Kind::Anthropic),
            "gemini" => Some(Kind::Gemini),
            _ => None,
        }
    }
}

pub struct Builtin {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub base_url: &'static str,
    pub env: &'static str,
    pub local: bool,
}

pub const BUILTIN: &[Builtin] = &[
    Builtin { id: "ollama", label: "Ollama", kind: Kind::Ollama, base_url: "http://localhost:11434", env: "", local: true },
    Builtin { id: "lmstudio", label: "LM Studio", kind: Kind::OpenAi, base_url: "http://localhost:1234/v1", env: "", local: true },
    Builtin { id: "llamacpp", label: "llama.cpp server", kind: Kind::OpenAi, base_url: "http://localhost:8080/v1", env: "", local: true },
    Builtin { id: "vllm", label: "vLLM", kind: Kind::OpenAi, base_url: "http://localhost:8000/v1", env: "", local: true },
    Builtin { id: "llmhost", label: "Your LLM host", kind: Kind::OpenAi, base_url: "", env: "LLMHOST_KEY", local: true },
    Builtin { id: "openai", label: "OpenAI", kind: Kind::OpenAi, base_url: "https://api.openai.com/v1", env: "OPENAI_API_KEY", local: false },
    Builtin { id: "anthropic", label: "Anthropic", kind: Kind::Anthropic, base_url: "https://api.anthropic.com", env: "ANTHROPIC_API_KEY", local: false },
    Builtin { id: "gemini", label: "Google Gemini", kind: Kind::Gemini, base_url: "https://generativelanguage.googleapis.com", env: "GEMINI_API_KEY", local: false },
    Builtin { id: "openrouter", label: "OpenRouter", kind: Kind::OpenAi, base_url: "https://openrouter.ai/api/v1", env: "OPENROUTER_API_KEY", local: false },
    Builtin { id: "groq", label: "Groq", kind: Kind::OpenAi, base_url: "https://api.groq.com/openai/v1", env: "GROQ_API_KEY", local: false },
    Builtin { id: "mistral", label: "Mistral", kind: Kind::OpenAi, base_url: "https://api.mistral.ai/v1", env: "MISTRAL_API_KEY", local: false },
    Builtin { id: "deepseek", label: "DeepSeek", kind: Kind::OpenAi, base_url: "https://api.deepseek.com/v1", env: "DEEPSEEK_API_KEY", local: false },
    Builtin { id: "xai", label: "xAI", kind: Kind::OpenAi, base_url: "https://api.x.ai/v1", env: "XAI_API_KEY", local: false },
    Builtin { id: "together", label: "Together AI", kind: Kind::OpenAi, base_url: "https://api.together.xyz/v1", env: "TOGETHER_API_KEY", local: false },
];

#[derive(Debug, Clone)]
pub struct Resolved {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    pub base_url: String,
    pub key_env: Option<String>,
    pub local: bool,
}

pub fn all_ids(config: &Config) -> Vec<String> {
    let mut ids: Vec<String> = BUILTIN.iter().map(|b| b.id.to_string()).collect();
    for k in config.providers.keys() {
        if !ids.contains(k) {
            ids.push(k.clone());
        }
    }
    ids
}

pub fn resolve(config: &Config, id: &str) -> Result<Resolved> {
    let builtin = BUILTIN.iter().find(|b| b.id == id);
    let over = config.providers.get(id);
    if builtin.is_none() && over.is_none() {
        return Err(usage(format!(
            "unknown provider '{id}'. Known: {}. Add your own with `dev provider add`.",
            all_ids(config).join(", ")
        )));
    }
    let kind = match over.and_then(|o| o.kind.as_deref()) {
        Some(k) => Kind::parse(k).ok_or_else(|| usage(format!("providers.{id}.kind '{k}' must be openai, ollama, anthropic or gemini")))?,
        None => builtin.map(|b| b.kind).unwrap_or(Kind::OpenAi),
    };
    let base_url = over
        .and_then(|o| o.base_url.clone())
        .or_else(|| builtin.map(|b| b.base_url.to_string()))
        .unwrap_or_default();
    let key_env = over
        .and_then(|o| o.api_key_env.clone())
        .or_else(|| builtin.map(|b| b.env.to_string()))
        .filter(|s| !s.is_empty());
    let local = over.and_then(|o| o.local).or_else(|| builtin.map(|b| b.local)).unwrap_or(false);
    Ok(Resolved {
        id: id.to_string(),
        label: builtin.map(|b| b.label.to_string()).unwrap_or_else(|| id.to_string()),
        kind,
        base_url,
        key_env,
        local,
    })
}

impl Resolved {
    pub fn api_key(&self) -> Option<String> {
        if let Some(env) = &self.key_env {
            if let Ok(v) = std::env::var(env) {
                if !v.is_empty() {
                    return Some(v);
                }
            }
        }
        keys::get(&self.id)
    }

    pub fn needs_key(&self) -> bool {
        !self.local
    }

    pub fn configured(&self) -> bool {
        !self.base_url.is_empty() && (!self.needs_key() || self.api_key().is_some())
    }

    pub fn problem(&self) -> Option<String> {
        if self.base_url.is_empty() {
            return Some(format!("no base_url set; run `dev provider add {}`", self.id));
        }
        if self.needs_key() && self.api_key().is_none() {
            let env = self.key_env.clone().unwrap_or_else(|| "an API key".into());
            return Some(format!("no API key; set {env} or run `dev key set {}`", self.id));
        }
        None
    }

    pub fn client(&self, timeout: u64) -> Result<Box<dyn LlmProvider>> {
        if let Some(p) = self.problem() {
            return Err(usage(format!("provider '{}': {p}", self.id)));
        }
        let key = self.api_key();
        Ok(match self.kind {
            Kind::OpenAi => Box::new(OpenAiCompat { id: self.id.clone(), base_url: self.base_url.clone(), api_key: key, timeout }),
            Kind::Ollama => Box::new(Ollama { base_url: self.base_url.clone(), timeout }),
            Kind::Anthropic => Box::new(Anthropic { base_url: self.base_url.clone(), api_key: key, timeout }),
            Kind::Gemini => Box::new(Gemini { base_url: self.base_url.clone(), api_key: key, timeout }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ProviderOverride;

    #[test]
    fn builtins_resolve_and_local_ones_need_no_key() {
        let c = Config::default();
        let o = resolve(&c, "ollama").unwrap();
        assert!(o.local && o.configured());
        let a = resolve(&c, "anthropic").unwrap();
        assert_eq!(a.kind, Kind::Anthropic);
        assert!(a.needs_key());
    }

    #[test]
    fn llmhost_is_unconfigured_until_a_url_is_given() {
        let mut c = Config::default();
        assert!(!resolve(&c, "llmhost").unwrap().configured());
        assert!(resolve(&c, "llmhost").unwrap().problem().unwrap().contains("dev provider add llmhost"));
        c.providers.insert("llmhost".into(), ProviderOverride { base_url: Some("http://192.168.1.15:8080/v1".into()), ..Default::default() });
        assert!(resolve(&c, "llmhost").unwrap().configured());
    }

    #[test]
    fn custom_providers_default_to_openai_compatible() {
        let mut c = Config::default();
        c.providers.insert("mine".into(), ProviderOverride { base_url: Some("http://x/v1".into()), local: Some(true), ..Default::default() });
        let r = resolve(&c, "mine").unwrap();
        assert_eq!(r.kind, Kind::OpenAi);
        assert!(r.configured());
        assert!(all_ids(&c).contains(&"mine".to_string()));
    }

    #[test]
    fn unknown_provider_lists_the_known_ones() {
        let err = resolve(&Config::default(), "nope").unwrap_err().to_string();
        assert!(err.contains("ollama") && err.contains("dev provider add"));
    }

    #[test]
    fn env_var_beats_everything_for_the_key() {
        std::env::set_var("DEV_TEST_KEY_XYZ", "from-env");
        let mut c = Config::default();
        c.providers.insert("t".into(), ProviderOverride { base_url: Some("http://x".into()), api_key_env: Some("DEV_TEST_KEY_XYZ".into()), ..Default::default() });
        assert_eq!(resolve(&c, "t").unwrap().api_key().as_deref(), Some("from-env"));
    }
}
