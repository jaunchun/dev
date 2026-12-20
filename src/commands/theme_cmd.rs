//! Doc: docs/commands/dev theme.md
use super::util::{dim, say};
use crate::config;
use crate::ctx::Ctx;
use crate::error::usage;
use crate::ui::theme::{self, Theme};
use crate::ui::{self, Choice, DiffStat, FuzzyItem, Level};
use anyhow::{bail, Result};
use clap::{Args, Subcommand};
use std::fs;
use std::path::PathBuf;

#[derive(Args)]
pub struct ThemeArgs {
    #[command(subcommand)]
    pub action: Option<ThemeCmd>,
}

#[derive(Subcommand)]
pub enum ThemeCmd {
    #[command(about = "List built-in and your own themes")]
    List,
    #[command(about = "Switch theme (popup picker when no name is given)")]
    Use { name: Option<String> },
    #[command(about = "Print the folder where your themes live")]
    Path,
    #[command(about = "Create a new theme file from the default, ready to edit")]
    New { name: String },
    #[command(about = "Show a sample popup in a theme")]
    Preview { name: Option<String> },
    #[command(about = "Parse a theme file and report mistakes")]
    Check { file: PathBuf },
}

pub fn run(args: &ThemeArgs, ctx: &Ctx) -> Result<()> {
    match &args.action {
        None | Some(ThemeCmd::List) => list(ctx),
        Some(ThemeCmd::Use { name }) => use_theme(ctx, name.clone()),
        Some(ThemeCmd::Path) => {
            println!("{}", theme::themes_dir().display());
            Ok(())
        }
        Some(ThemeCmd::New { name }) => new_theme(ctx, name),
        Some(ThemeCmd::Preview { name }) => preview(ctx, name.clone()),
        Some(ThemeCmd::Check { file }) => check(ctx, file),
    }
}

fn list(ctx: &Ctx) -> Result<()> {
    for (name, user) in theme::list() {
        let active = name == ctx.config.ui.theme;
        let mark = if active { ctx.paint(ctx.theme.accent, &ctx.theme.sym.pointer) } else { " ".into() };
        let origin = if user { "your file" } else { "built in" };
        println!("{mark} {name:<14} {}", dim(ctx, origin));
    }
    Ok(())
}

fn use_theme(ctx: &Ctx, name: Option<String>) -> Result<()> {
    let name = match name {
        Some(n) => n,
        None if ctx.interactive => {
            let all = theme::list();
            let items = all.iter().map(|(n, user)| FuzzyItem::new(n.clone(), if *user { "your file" } else { "built in" })).collect();
            all[ui::fuzzy_pick(ctx, "Which theme?", items, 0, None)?].0.clone()
        }
        None => return Err(usage("dev theme use: give a theme name")),
    };
    Theme::load(&name)?;
    config::set_value(&["ui", "theme"], toml_edit::Value::from(name.as_str()))?;
    say(ctx, Level::Ok, &format!("theme is now {name}"));
    Ok(())
}

fn new_theme(ctx: &Ctx, name: &str) -> Result<()> {
    if let Some(msg) = super::new::valid_name(name) {
        return Err(usage(format!("dev theme new: {msg}")));
    }
    let path = theme::themes_dir().join(format!("{name}.lua"));
    if path.exists() {
        bail!("{} already exists", path.display());
    }
    fs::create_dir_all(theme::themes_dir())?;
    let src = theme::BUILTIN[0].1.replacen("-- dev theme: default", &format!("-- dev theme: {name}"), 1).replacen("name = \"default\"", &format!("name = \"{name}\""), 1);
    fs::write(&path, src)?;
    say(ctx, Level::Ok, &format!("created {}", path.display()));
    println!("{}", dim(ctx, &format!("edit it, then run: dev theme preview {name}   and   dev theme use {name}")));
    Ok(())
}

fn preview(ctx: &Ctx, name: Option<String>) -> Result<()> {
    let theme = match name {
        Some(n) => Theme::load(&n)?,
        None => ctx.theme.clone(),
    };
    let sample = Ctx { config: ctx.config.clone(), theme, interactive: ctx.interactive, cwd: ctx.cwd.clone() };
    let choices = vec![
        Choice::new("small").hint("0.1.0 → 0.1.1 · tiny change"),
        Choice::new("patch").hint("0.1.0 → 0.1.1 · bug fixes"),
        Choice::new("minor").hint("0.1.0 → 0.2.0 · new features").badge(&sample.theme.sym.star),
        Choice::new("major").hint("0.1.0 → 1.0.0 · breaking changes"),
    ];
    ui::select(&sample, &format!("Theme preview: {}", sample.theme.name), choices, 2, Some(DiffStat { files: 12, added: 340, deleted: 58 }))?;
    Ok(())
}

fn check(ctx: &Ctx, file: &PathBuf) -> Result<()> {
    let src = fs::read_to_string(file)?;
    let t = Theme::from_lua(&src, &file.display().to_string())?;
    say(ctx, Level::Ok, &format!("{} is a valid theme named '{}'", file.display(), t.name));
    Ok(())
}
