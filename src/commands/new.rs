//! Doc: docs/commands/dev new.md
use super::util::say;
use crate::config;
use crate::ctx::Ctx;
use crate::error::usage;
use crate::git;
use crate::integrations::{self, pil};
use crate::templates::{self, Opts, Origin};
use crate::ui::{self, Check, Choice, InputOpts, Level};
use anyhow::{bail, Result};
use clap::Args;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Args)]
pub struct NewArgs {
    pub name: Option<String>,
    #[arg(long, visible_alias = "template", value_name = "ID", help = "Preset to start from: a built-in language or one of yours (see `dev template list`)")]
    pub tpl: Option<String>,
    #[arg(long, value_name = "DIR", help = "Parent folder (default: current directory)")]
    pub dir: Option<PathBuf>,
    #[arg(long = "var", value_name = "KEY=VALUE", help = "Set a variable of a custom preset (repeatable)")]
    pub vars: Vec<String>,
}

pub fn valid_name(s: &str) -> Option<String> {
    if s.is_empty() {
        return Some("the name cannot be empty".into());
    }
    if !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Some("use letters, digits, - and _ only".into());
    }
    None
}

pub fn templates_dir() -> PathBuf {
    config::data_dir().join("templates")
}

/// `key=value` pairs from `--var`, checked against what the preset declares.
pub fn parse_vars(raw: &[String], declared: &BTreeMap<String, String>) -> std::result::Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for r in raw {
        let Some((k, v)) = r.split_once('=') else { return Err(format!("--var '{r}': write it as key=value")) };
        let k = k.trim();
        if templates::KNOWN_VARS.contains(&k) {
            return Err(format!("--var {k}: '{k}' is filled in by dev itself"));
        }
        if !declared.contains_key(k) {
            return Err(if declared.is_empty() { format!("--var {k}: this preset declares no variables") } else { format!("--var {k}: unknown variable (this preset has: {})", declared.keys().cloned().collect::<Vec<_>>().join(", ")) });
        }
        out.insert(k.to_string(), v.to_string());
    }
    Ok(out)
}

fn git_config(ctx: &Ctx, key: &str) -> Option<String> {
    integrations::capture("git", &["config", key], &ctx.cwd).ok().filter(|s| !s.is_empty())
}

pub fn run(args: &NewArgs, ctx: &Ctx) -> Result<()> {
    let name = match &args.name {
        Some(n) => n.clone(),
        None if ctx.interactive => ui::input(ctx, "Project name", InputOpts { validate: Some(Box::new(|s: &str| valid_name(s))), placeholder: "my-project".into(), ..Default::default() }, None)?,
        None => return Err(usage("dev new: give a project name (the popup needs an interactive terminal)")),
    };
    if let Some(msg) = valid_name(&name) {
        return Err(usage(format!("dev new: '{name}': {msg}")));
    }
    let tdir = templates_dir();
    let (all, broken) = templates::presets(&tdir);
    for (id, why) in &broken {
        say(ctx, Level::Warn, &format!("preset '{id}' is broken and left out: {why}"));
    }
    let preset = match &args.tpl {
        Some(t) => templates::find(&tdir, t).map_err(|e| usage(format!("dev new: {e:#}")))?,
        None if ctx.interactive => {
            let choices: Vec<Choice> = all
                .iter()
                .map(|p| {
                    let hint = match (&p.origin, p.overrides_builtin) {
                        (Origin::Builtin, _) => p.description.clone(),
                        (Origin::Custom(_), true) => format!("{} (yours, replaces the built-in)", p.description),
                        (Origin::Custom(_), false) => format!("{} (yours)", p.description),
                    };
                    Choice::new(p.id.as_str()).hint(hint)
                })
                .collect();
            all[ui::select(ctx, "Which template?", choices, 0, None)?].clone()
        }
        None => return Err(usage(format!("dev new: pass --tpl {}", all.iter().map(|p| p.id.as_str()).collect::<Vec<_>>().join("|")))),
    };
    if preset.letter_first && name.chars().next().map_or(false, |c| c.is_ascii_digit()) {
        return Err(usage(format!("dev new: the {} template cannot use '{name}': its tools reject names that start with a digit. Try 'app-{name}'", preset.id)));
    }
    let mut custom = preset.vars.clone();
    let given = parse_vars(&args.vars, &preset.vars).map_err(|m| usage(format!("dev new: {m}")))?;
    let ask_vars = ctx.interactive && args.tpl.is_none();
    for key in preset.vars.keys().cloned().collect::<Vec<_>>() {
        if let Some(v) = given.get(&key) {
            custom.insert(key, v.clone());
        } else if ask_vars {
            let default = custom[&key].clone();
            let v = ui::input(ctx, &format!("{key}"), InputOpts { default, ..Default::default() }, None)?;
            custom.insert(key, v);
        }
    }
    let pil_ok = pil::installed() && ctx.config.integrations.pil;
    let (git_init, docs, versioning, pil_init) = if ctx.interactive && args.tpl.is_none() {
        let mut items = vec![Check::new("git init", integrations::available("git")), Check::new("docs/ starter notes", true), Check::new("CHANGELOG.md (and VERSION)", true)];
        if pil_ok {
            items.push(Check::new("pil init", false).hint("start it as a pil project too"));
        }
        let r = ui::multi(ctx, "What else should the project start with?", items, None)?;
        (r[0], r[1], r[2], pil_ok && r[3])
    } else {
        (integrations::available("git"), true, true, false)
    };
    let parent = args.dir.clone().unwrap_or_else(|| ctx.cwd.clone());
    let root = parent.join(&name);
    if root.exists() {
        bail!("{} already exists", root.display());
    }
    let vars = templates::all_vars(&name, git_config(ctx, "user.name"), git_config(ctx, "user.email"), &custom);
    let planned = templates::plan(&tdir, &preset, &vars, Opts { versioning, docs })?;
    for (rel, content) in &planned.files {
        let p = root.join(rel);
        if let Some(d) = p.parent() {
            fs::create_dir_all(d)?;
        }
        fs::write(p, content)?;
    }
    set_executable(&root, &planned.executable);
    say(ctx, Level::Ok, &format!("created {} from the {} template ({} files)", root.display(), preset.id, planned.files.len()));
    if git_init {
        if git::run(&root, &["init", "-b", "main"]).is_ok() {
            say(ctx, Level::Ok, "git repository created on branch main");
            let _ = git::run(&root, &["add", "-A"]);
            if git::run(&root, &["commit", "-m", "chore: initial commit"]).is_err() {
                say(ctx, Level::Info, "left the first commit to you (git needs user.name and user.email)");
            } else {
                say(ctx, Level::Info, "made the first commit (\"chore: initial commit\"); change a file, then `dev commit` describes your next change");
            }
        }
    }
    if pil_init {
        pil::init(&root)?;
    }
    Ok(())
}

#[cfg(unix)]
fn set_executable(root: &std::path::Path, files: &[String]) {
    use std::os::unix::fs::PermissionsExt;
    for f in files {
        let p = root.join(f);
        if let Ok(m) = fs::metadata(&p) {
            let mut perm = m.permissions();
            perm.set_mode(perm.mode() | 0o755);
            let _ = fs::set_permissions(&p, perm);
        }
    }
}

#[cfg(not(unix))]
fn set_executable(_root: &std::path::Path, _files: &[String]) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_validated() {
        assert!(valid_name("my-app_2").is_none());
        assert!(valid_name("my app").is_some());
        assert!(valid_name("").is_some());
    }

    #[test]
    fn var_flags_are_checked_against_the_preset() {
        let mut declared = BTreeMap::new();
        declared.insert("port".to_string(), "8080".to_string());
        let ok = parse_vars(&["port=9000".to_string(), "port=9001".to_string()], &declared).unwrap();
        assert_eq!(ok["port"], "9001", "the last one wins");
        assert!(parse_vars(&["port".to_string()], &declared).unwrap_err().contains("key=value"));
        assert!(parse_vars(&["prot=1".to_string()], &declared).unwrap_err().contains("this preset has: port"));
        assert!(parse_vars(&["name=x".to_string()], &declared).unwrap_err().contains("filled in by dev"));
        assert!(parse_vars(&["a=1".to_string()], &BTreeMap::new()).unwrap_err().contains("declares no variables"));
        assert_eq!(parse_vars(&["port=a=b".to_string()], &declared).unwrap()["port"], "a=b");
    }
}
