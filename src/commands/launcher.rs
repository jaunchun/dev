//! Doc: docs/modules/launcher.md
use super::dispatch;
use crate::cli::Cli;
use crate::ctx::Ctx;
use crate::ui::{self, FuzzyItem};
use anyhow::Result;
use clap::{CommandFactory, Parser};

const ENTRIES: &[(&str, &str)] = &[
    ("ship", "bump the version, changelog, tag, zip, release"),
    ("commit", "write a Conventional Commit for the staged changes"),
    ("open", "open a project in your editor"),
    ("status", "git and pil state of every project"),
    ("todo", "TODO and FIXME notes, optionally ranked"),
    ("log", "today's commits into your daily note"),
    ("new", "scaffold a new project"),
    ("model", "pick the model dev uses"),
    ("provider", "providers: your LLM host, OpenAI, Ollama, ..."),
    ("theme", "switch or create a Lua theme"),
    ("doctor", "check that everything works"),
];

pub fn run(ctx: &Ctx) -> Result<()> {
    if !ctx.interactive {
        Cli::command().print_help()?;
        println!();
        return Ok(());
    }
    let items: Vec<FuzzyItem> = ENTRIES.iter().map(|(n, d)| FuzzyItem::new(*n, *d)).collect();
    let idx = ui::fuzzy_pick(ctx, "What do you want to do?", items, 0, None)?;
    let cli = Cli::try_parse_from(["dev", ENTRIES[idx].0])?;
    match cli.command {
        Some(cmd) => dispatch(cmd, ctx),
        None => Ok(()),
    }
}
