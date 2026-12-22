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

/// Where the config file and the data folder live, given the facts about the machine.
/// `~/.devrc.toml` and `~/.dev` stay the default everywhere and always win when they exist. On Linux the XDG
/// locations (`$XDG_CONFIG_HOME/dev/config.toml`, `$XDG_DATA_HOME/dev`) are used when the matching variable is
/// set or the XDG file/folder already exists. `DEV_HOME` (tests, portable installs) disables all of this.
pub fn resolve_paths(home: &std::path::Path, dev_home: bool, xdg_config: Option<PathBuf>, xdg_data: Option<PathBuf>, linux: bool, exists: &dyn Fn(&std::path::Path) -> bool) -> (PathBuf, PathBuf) {
    let legacy_config = home.join(".devrc.toml");
    let legacy_data = home.join(".dev");
    if dev_home || !linux {
        return (legacy_config, legacy_data);
    }
    let xdg_config_file = xdg_config.clone().unwrap_or_else(|| home.join(".config")).join("dev").join("config.toml");
    let xdg_data_dir = xdg_data.clone().unwrap_or_else(|| home.join(".local").join("share")).join("dev");
    let config = if exists(&legacy_config) || !(xdg_config.is_some() || exists(&xdg_config_file)) { legacy_config } else { xdg_config_file };
    let data = if exists(&legacy_data) || !(xdg_data.is_some() || exists(&xdg_data_dir)) { legacy_data } else { xdg_data_dir };
    (config, data)
}

fn paths() -> (PathBuf, PathBuf) {
    let xdg = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute());
    resolve_paths(&home_dir(), std::env::var_os("DEV_HOME").is_some(), xdg("XDG_CONFIG_HOME"), xdg("XDG_DATA_HOME"), cfg!(target_os = "linux"), &|p| p.exists())
}

pub fn config_path() -> PathBuf {
    paths().0
}

pub fn data_dir() -> PathBuf {
    paths().1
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
    /// Show answers as they are written (falls back by itself for servers without streaming).
    pub stream: bool,
    /// Retries after HTTP 429 / 5xx answers, with doubling waits. 0 turns retrying off.
    pub retries: u32,
    /// Context window dev asks Ollama for, in tokens. Prompts are sized to fit it.
    pub num_ctx: u32,
    /// Context window for `dev docs`, which sends much more text.
    pub docs_num_ctx: u32,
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
    /// Run the project's tests (cargo test / npm test / pytest) before anything is changed.
    pub test: bool,
    /// Regenerate the project's docs with `dev docs` first.
    pub docs: bool,
    pub publish_cargo: bool,
    pub publish_npm: bool,
    pub publish_pypi: bool,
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
            stream: true,
            retries: 3,
            num_ctx: 8192,
            docs_num_ctx: 16384,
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
            test: false,
            docs: false,
            publish_cargo: false,
            publish_npm: false,
            publish_pypi: false,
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

#[cfg(test)]
mod path_tests {
    use super::*;
    use std::path::Path;

    fn none(_: &Path) -> bool {
        false
    }

    #[test]
    fn the_default_is_the_dotfile_everywhere() {
        let h = Path::new("/home/u");
        assert_eq!(resolve_paths(h, false, None, None, true, &none), (h.join(".devrc.toml"), h.join(".dev")));
        assert_eq!(resolve_paths(h, false, None, None, false, &none), (h.join(".devrc.toml"), h.join(".dev")));
    }

    #[test]
    fn explicit_xdg_variables_are_honoured_on_linux_only() {
        let h = Path::new("/home/u");
        let cfg = Some(PathBuf::from("/xdg/config"));
        let data = Some(PathBuf::from("/xdg/data"));
        assert_eq!(resolve_paths(h, false, cfg.clone(), data.clone(), true, &none), (PathBuf::from("/xdg/config/dev/config.toml"), PathBuf::from("/xdg/data/dev")));
        assert_eq!(resolve_paths(h, false, cfg, data, false, &none), (h.join(".devrc.toml"), h.join(".dev")), "macOS and Windows ignore XDG");
    }

    #[test]
    fn an_existing_dotfile_always_wins() {
        let h = Path::new("/home/u");
        let exists = |p: &Path| p == Path::new("/home/u/.devrc.toml") || p == Path::new("/home/u/.dev");
        let r = resolve_paths(h, false, Some(PathBuf::from("/xdg/config")), Some(PathBuf::from("/xdg/data")), true, &exists);
        assert_eq!(r, (h.join(".devrc.toml"), h.join(".dev")), "nobody's settings move behind their back");
    }

    #[test]
    fn an_existing_xdg_file_is_found_without_the_variables() {
        let h = Path::new("/home/u");
        let exists = |p: &Path| p == Path::new("/home/u/.config/dev/config.toml") || p == Path::new("/home/u/.local/share/dev");
        let r = resolve_paths(h, false, None, None, true, &exists);
        assert_eq!(r, (PathBuf::from("/home/u/.config/dev/config.toml"), PathBuf::from("/home/u/.local/share/dev")));
    }

    #[test]
    fn dev_home_switches_xdg_off() {
        let h = Path::new("/tmp/t");
        assert_eq!(resolve_paths(h, true, Some(PathBuf::from("/xdg")), Some(PathBuf::from("/xdg")), true, &|_| true), (h.join(".devrc.toml"), h.join(".dev")));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Bool,
    Int,
    Float,
    Str,
}

fn walk<'a>(v: &'a toml::Value, path: &[&str]) -> Option<&'a toml::Value> {
    path.iter().try_fold(v, |cur, k| cur.get(*k))
}

fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur.push((prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// What type a setting has, so `dev config set` can turn text into the right TOML value.
/// The error text is ready to show: it lists the valid neighbours of a mistyped key.
pub fn kind_of(path: &[&str]) -> std::result::Result<ValueKind, String> {
    use ValueKind::*;
    match path {
        ["hardware", "vram_gb"] => return Ok(Float),
        ["llm", "commands", _] => return Ok(Str),
        ["providers", _, "kind" | "base_url" | "api_key_env"] => return Ok(Str),
        ["providers", _, "local"] => return Ok(Bool),
        _ => {}
    }
    let tree = toml::Value::try_from(Config::default()).expect("the default config serializes");
    match walk(&tree, path) {
        Some(toml::Value::Boolean(_)) => Ok(Bool),
        Some(toml::Value::Integer(_)) => Ok(Int),
        Some(toml::Value::Float(_)) => Ok(Float),
        Some(toml::Value::String(_)) => Ok(Str),
        Some(toml::Value::Table(t)) => Err(format!("'{}' is a section, not a setting; its settings are: {}", path.join("."), t.keys().cloned().collect::<Vec<_>>().join(", "))),
        Some(_) => Err(format!("'{}' cannot be set from the command line; use `dev config edit`", path.join("."))),
        None => {
            // find the deepest section that exists and list its keys
            let mut depth = path.len();
            while depth > 0 && !matches!(walk(&tree, &path[..depth - 1]), Some(toml::Value::Table(_))) {
                depth -= 1;
            }
            let parent = &path[..depth.saturating_sub(1)];
            let siblings: Vec<String> = match walk(&tree, parent) {
                Some(toml::Value::Table(t)) => t.keys().cloned().collect(),
                _ => Vec::new(),
            };
            let bad = path.get(depth.saturating_sub(1)).copied().unwrap_or("");
            let near = siblings.iter().filter(|k| edit_distance(k, bad) <= 2).cloned().collect::<Vec<_>>();
            let section = if parent.is_empty() { "the top level".to_string() } else { format!("'{}'", parent.join(".")) };
            let hint = if let Some(n) = near.first() { format!(" Did you mean '{}'?", if parent.is_empty() { n.clone() } else { format!("{}.{n}", parent.join(".")) }) } else { String::new() };
            Err(format!("unknown setting '{}'.{hint} Settings in {section}: {}", path.join("."), siblings.join(", ")))
        }
    }
}

pub fn parse_value(kind: ValueKind, raw: &str) -> std::result::Result<toml_edit::Value, String> {
    match kind {
        ValueKind::Bool => match raw.trim().to_lowercase().as_str() {
            "true" | "yes" | "on" | "1" => Ok(true.into()),
            "false" | "no" | "off" | "0" => Ok(false.into()),
            _ => Err(format!("'{raw}' is not a yes/no value; use true or false")),
        },
        ValueKind::Int => raw.trim().parse::<i64>().map(Into::into).map_err(|_| format!("'{raw}' is not a whole number")),
        ValueKind::Float => raw.trim().parse::<f64>().map(Into::into).map_err(|_| format!("'{raw}' is not a number")),
        ValueKind::Str => Ok(raw.to_string().into()),
    }
}

/// Change one setting in `~/.devrc.toml`, keeping comments and layout, and refuse (restoring the file) if
/// the result would not load. Returns the text the setting now has.
pub fn set_checked(key: &str, raw: &str) -> Result<String> {
    let path: Vec<&str> = key.split('.').collect();
    if path.iter().any(|p| p.is_empty()) {
        anyhow::bail!("'{key}' is not a setting name; use dots between sections, like llm.num_ctx");
    }
    let kind = kind_of(&path).map_err(|m| crate::error::usage(m))?;
    let value = parse_value(kind, raw).map_err(|m| crate::error::usage(format!("{key}: {m}")))?;
    let shown = value.to_string().trim().to_string();
    let file = config_path();
    let original = fs::read_to_string(&file).ok();
    set_value(&path, value)?;
    if let Err(e) = Config::load() {
        match original {
            Some(text) => fs::write(&file, text)?,
            None => {
                let _ = fs::remove_file(&file);
            }
        }
        return Err(crate::error::usage(format!("{key}: that value is not accepted ({e:#}); nothing was changed")));
    }
    Ok(shown)
}

pub fn unset_value(path: &[&str]) -> Result<bool> {
    let file = config_path();
    let Ok(text) = fs::read_to_string(&file) else { return Ok(false) };
    let mut doc = text.parse::<toml_edit::DocumentMut>().with_context(|| format!("parsing {}", file.display()))?;
    let (last, parents) = path.split_last().expect("path is never empty");
    let mut cur: &mut toml_edit::Item = doc.as_item_mut();
    for key in parents {
        match cur.get_mut(*key) {
            Some(next) => cur = next,
            None => return Ok(false),
        }
    }
    let removed = cur.as_table_like_mut().map(|t| t.remove(last).is_some()).unwrap_or(false);
    if removed {
        fs::write(&file, doc.to_string())?;
    }
    Ok(removed)
}

/// The value a setting has right now (file merged over defaults), as printable text. `None` when unset.
pub fn get_value(config: &Config, key: &str) -> std::result::Result<Option<String>, String> {
    let path: Vec<&str> = key.split('.').collect();
    let tree = toml::Value::try_from(config).map_err(|e| e.to_string())?;
    match walk(&tree, &path) {
        Some(toml::Value::String(s)) => Ok(Some(s.clone())),
        Some(toml::Value::Table(t)) => Ok(Some(toml::to_string_pretty(t).unwrap_or_default().trim_end().to_string())),
        Some(v) => Ok(Some(v.to_string())),
        None => kind_of(&path).map(|_| None),
    }
}

#[cfg(test)]
mod set_tests {
    use super::*;

    #[test]
    fn kinds_come_from_the_defaults() {
        assert_eq!(kind_of(&["llm", "num_ctx"]), Ok(ValueKind::Int));
        assert_eq!(kind_of(&["llm", "stream"]), Ok(ValueKind::Bool));
        assert_eq!(kind_of(&["ui", "theme"]), Ok(ValueKind::Str));
        assert_eq!(kind_of(&["ship", "steps", "test"]), Ok(ValueKind::Bool));
        assert_eq!(kind_of(&["hardware", "vram_gb"]), Ok(ValueKind::Float));
        assert_eq!(kind_of(&["llm", "commands", "commit"]), Ok(ValueKind::Str));
        assert_eq!(kind_of(&["providers", "llmhost", "local"]), Ok(ValueKind::Bool));
    }

    #[test]
    fn typos_get_a_suggestion_and_sections_list_their_keys() {
        let e = kind_of(&["llm", "num_cxt"]).unwrap_err();
        assert!(e.contains("Did you mean 'llm.num_ctx'?") && e.contains("retries"), "{e}");
        let e = kind_of(&["ship"]).unwrap_err();
        assert!(e.contains("is a section") && e.contains("steps"), "{e}");
        assert!(kind_of(&["nonsense"]).unwrap_err().contains("projects_dir"));
    }

    #[test]
    fn values_are_parsed_by_kind() {
        assert_eq!(parse_value(ValueKind::Bool, "Yes").unwrap().as_bool(), Some(true));
        assert_eq!(parse_value(ValueKind::Bool, "off").unwrap().as_bool(), Some(false));
        assert!(parse_value(ValueKind::Bool, "maybe").is_err());
        assert_eq!(parse_value(ValueKind::Int, " 16384 ").unwrap().as_integer(), Some(16384));
        assert!(parse_value(ValueKind::Int, "1.5").is_err());
        assert_eq!(parse_value(ValueKind::Float, "12").unwrap().as_float(), Some(12.0));
        assert_eq!(parse_value(ValueKind::Str, "a b").unwrap().as_str(), Some("a b"));
    }

    #[test]
    fn get_reads_defaults_and_reports_unset_optionals() {
        let c = Config::default();
        assert_eq!(get_value(&c, "llm.num_ctx").unwrap().as_deref(), Some("8192"));
        assert_eq!(get_value(&c, "llm.model").unwrap().as_deref(), Some("qwen2.5-coder:7b"));
        assert_eq!(get_value(&c, "hardware.vram_gb").unwrap(), None);
        assert!(get_value(&c, "llm.nope").is_err());
        assert!(get_value(&c, "ship.steps").unwrap().unwrap().contains("zip = true"));
    }
}
