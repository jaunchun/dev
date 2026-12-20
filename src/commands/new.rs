//! Doc: docs/commands/dev new.md
use super::util::say;
use crate::ctx::Ctx;
use crate::error::usage;
use crate::git;
use crate::integrations::{self, pil};
use crate::ui::{self, Check, Choice, InputOpts, Level};
use anyhow::{bail, Result};
use clap::Args;
use std::fs;
use std::path::PathBuf;

#[derive(Args)]
pub struct NewArgs {
    pub name: Option<String>,
    #[arg(long, value_name = "rust|node|python|blank")]
    pub tpl: Option<String>,
    #[arg(long, value_name = "DIR", help = "Parent folder (default: current directory)")]
    pub dir: Option<PathBuf>,
}

const TEMPLATES: &[(&str, &str)] = &[("rust", "Cargo binary"), ("node", "package.json + index.js"), ("python", "pyproject.toml + src layout"), ("blank", "just the docs, VERSION and CHANGELOG")];

pub fn valid_name(s: &str) -> Option<String> {
    if s.is_empty() {
        return Some("the name cannot be empty".into());
    }
    if !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Some("use letters, digits, - and _ only".into());
    }
    None
}

pub fn files_for(tpl: &str, name: &str, with_versioning: bool, with_docs: bool) -> Vec<(String, String)> {
    let mut f: Vec<(String, String)> = vec![
        ("README.md".into(), format!("# {name}\n\nDescribe the project here.\n")),
        (".gitignore".into(), "target/\nnode_modules/\n.venv/\n__pycache__/\ndist/\n.env\n.env.*\n".into()),
    ];
    match tpl {
        "rust" => {
            f.push(("Cargo.toml".into(), format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n")));
            f.push(("src/main.rs".into(), "fn main() {\n    println!(\"hello\");\n}\n".into()));
        }
        "node" => {
            f.push(("package.json".into(), format!("{{\n  \"name\": \"{name}\",\n  \"version\": \"0.1.0\",\n  \"main\": \"index.js\"\n}}\n")));
            f.push(("index.js".into(), "console.log('hello');\n".into()));
        }
        "python" => {
            let pkg = name.replace('-', "_");
            f.push(("pyproject.toml".into(), format!("[project]\nname = \"{name}\"\nversion = \"0.1.0\"\nrequires-python = \">=3.10\"\n")));
            f.push((format!("src/{pkg}/__init__.py"), String::new()));
        }
        _ => {}
    }
    if with_versioning {
        if tpl == "blank" {
            f.push(("VERSION".into(), "0.1.0\n".into()));
        }
        f.push(("CHANGELOG.md".into(), "# Changelog\n\n".into()));
    }
    if with_docs {
        f.push(("docs/_Index.md".into(), format!("# {name}: docs index\n\n- [[START-HERE]]\n")));
        f.push(("docs/START-HERE.md".into(), format!("# Start here\n\nWhat {name} is, how it is laid out, how to run it, and what to do next. Keep this one note enough to start working.\n")));
    }
    f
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
    let tpl = match &args.tpl {
        Some(t) if TEMPLATES.iter().any(|(k, _)| k == t) => t.clone(),
        Some(t) => return Err(usage(format!("dev new: unknown template '{t}' (rust, node, python, blank)"))),
        None if ctx.interactive => {
            let choices: Vec<Choice> = TEMPLATES.iter().map(|(k, d)| Choice::new(*k).hint(*d)).collect();
            TEMPLATES[ui::select(ctx, "Which template?", choices, 0, None)?].0.to_string()
        }
        None => return Err(usage("dev new: pass --tpl rust|node|python|blank")),
    };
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
    for (rel, content) in files_for(&tpl, &name, versioning, docs) {
        let p = root.join(&rel);
        if let Some(d) = p.parent() {
            fs::create_dir_all(d)?;
        }
        fs::write(p, content)?;
    }
    say(ctx, Level::Ok, &format!("created {} from the {tpl} template", root.display()));
    if git_init {
        if git::run(&root, &["init", "-b", "main"]).is_ok() {
            say(ctx, Level::Ok, "git repository created on branch main");
            let _ = git::run(&root, &["add", "-A"]);
            if git::run(&root, &["commit", "-m", "chore: initial commit"]).is_err() {
                say(ctx, Level::Info, "left the first commit to you (git needs user.name and user.email)");
            }
        }
    }
    if pil_init {
        pil::init(&root)?;
    }
    Ok(())
}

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
    fn templates_produce_the_expected_files() {
        let names = |t: &str| files_for(t, "demo", true, true).into_iter().map(|(n, _)| n).collect::<Vec<_>>();
        assert!(names("rust").contains(&"Cargo.toml".to_string()) && !names("rust").contains(&"VERSION".to_string()));
        assert!(names("blank").contains(&"VERSION".to_string()));
        assert!(names("python").contains(&"src/demo/__init__.py".to_string()));
        assert!(names("node").contains(&"package.json".to_string()));
        assert!(names("rust").contains(&"docs/START-HERE.md".to_string()));
    }
}
