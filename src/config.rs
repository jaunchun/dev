//! Doc: docs/modules/config.md
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub fn home_dir() -> PathBuf {
    std::env::var_os("DEV_HOME")
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_path() -> PathBuf {
    home_dir().join(".devrc.toml")
}

pub fn data_dir() -> PathBuf {
    home_dir().join(".dev")
}

pub fn expand(p: &str) -> PathBuf {
    if p == "~" {
        return home_dir();
    }
    if let Some(rest) = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
        return home_dir().join(rest);
    }
    PathBuf::from(p)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub projects_dir: String,
    pub vault: String,
    pub daily_note_format: String,
    pub editor: String,
    pub ui: UiConfig,
    pub llm: LlmConfig,
    pub ship: ShipConfig,
    pub hardware: HardwareConfig,
    pub integrations: IntegrationsConfig,
    pub providers: BTreeMap<String, ProviderOverride>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub theme: String,
    pub diffstat: String,
    pub mouse: bool,
    pub hotkeys: bool,
    pub max_width: u16,
    pub list_rows: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LlmConfig {
    pub provider: String,
    pub model: String,
    pub max_diff_chars: usize,
    pub timeout_secs: u64,
    pub commands: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShipConfig {
    pub out_dir: String,
    pub steps: ShipSteps,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShipSteps {
    pub version_files: bool,
    pub changelog: bool,
    pub commit_tag: bool,
    pub zip: bool,
    pub release: bool,
    pub docker: bool,
    pub pil_push: bool,
    pub include_uncommitted: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HardwareConfig {
    pub vram_gb: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct IntegrationsConfig {
    pub pil: bool,
    pub github: bool,
    pub gitlab: bool,
    pub docker: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderOverride {
    pub kind: Option<String>,
    pub base_url: Option<String>,
    pub api_key_env: Option<String>,
    pub local: Option<bool>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            projects_dir: "~/code".into(),
            vault: "~/Vault".into(),
            daily_note_format: "%Y-%m-%d".into(),
            editor: "auto".into(),
            ui: UiConfig::default(),
            llm: LlmConfig::default(),
            ship: ShipConfig::default(),
            hardware: HardwareConfig::default(),
            integrations: IntegrationsConfig::default(),
            providers: BTreeMap::new(),
        }
    }
}

impl Default for UiConfig {
    fn default() -> Self {
        Self { theme: "default".into(), diffstat: "top".into(), mouse: true, hotkeys: true, max_width: 100, list_rows: 8 }
    }
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            provider: "ollama".into(),
            model: "qwen2.5-coder:7b".into(),
            max_diff_chars: 24_000,
            timeout_secs: 120,
            commands: BTreeMap::new(),
        }
    }
}

impl Default for ShipConfig {
    fn default() -> Self {
        Self { out_dir: "dist".into(), steps: ShipSteps::default() }
    }
}

impl Default for ShipSteps {
    fn default() -> Self {
        Self {
            version_files: true,
            changelog: true,
            commit_tag: true,
            zip: true,
            release: false,
            docker: false,
            pil_push: false,
            include_uncommitted: false,
        }
    }
}

impl Default for IntegrationsConfig {
    fn default() -> Self {
        Self { pil: true, github: true, gitlab: true, docker: true }
    }
}

impl Config {
    pub fn load() -> Result<Self> {
        let path = config_path();
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn projects_path(&self) -> PathBuf {
        expand(&self.projects_dir)
    }

    pub fn vault_path(&self) -> PathBuf {
        expand(&self.vault)
    }
}

pub fn set_value(path: &[&str], value: toml_edit::Value) -> Result<()> {
    let file = config_path();
    let text = fs::read_to_string(&file).unwrap_or_default();
    let mut doc = text
        .parse::<toml_edit::DocumentMut>()
        .with_context(|| format!("parsing {}", file.display()))?;
    let (last, parents) = path.split_last().expect("path is never empty");
    let mut cur: &mut toml_edit::Item = doc.as_item_mut();
    for key in parents {
        let missing = !cur.as_table_like().map(|t| t.contains_key(key)).unwrap_or(false);
        if missing {
            cur[*key] = toml_edit::table();
        }
        cur = &mut cur[*key];
    }
    cur[*last] = toml_edit::Item::Value(value);
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(&file, doc.to_string()).with_context(|| format!("writing {}", file.display()))
}

pub const TEMPLATE: &str = include_str!("../data/devrc.example.toml");
