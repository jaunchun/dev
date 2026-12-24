//! Doc: docs/modules/launcher.md
use super::dispatch;
use crate::cli::Cli;
use crate::ctx::Ctx;
use crate::ui::{self, FuzzyItem};
use anyhow::Result;
use clap::{CommandFactory, Parser};

/// (command, description, argv) — argv so commands that need a subcommand get a sensible default.
/// `completions` (needs a shell) and `ask` (a v0.3.0 placeholder) are left out on purpose.
const ENTRIES: &[(&str, &str, &[&str])] = &[
    ("ship", "bump the version, changelog, tag, zip, release", &["ship"]),
    ("commit", "write a Conventional Commit for the staged changes", &["commit"]),
    ("open", "open a project in your editor", &["open"]),
    ("status", "git and pil state of every project", &["status"]),
    ("todo", "TODO and FIXME notes, optionally ranked", &["todo"]),
    ("log", "today's commits into your daily note", &["log"]),
    ("new", "scaffold a new project", &["new"]),
    ("model", "pick the model dev uses", &["model"]),
    ("provider", "providers: your LLM host, OpenAI, Ollama, ...", &["provider"]),
    ("key", "store API keys in the OS keychain", &["key"]),
    ("theme", "switch or create a Lua theme", &["theme"]),
    ("doctor", "check that everything works", &["doctor"]),
    ("config", "show, create or edit ~/.devrc.toml", &["config"]),
    ("docs", "write README, architecture and API notes with an LLM", &["docs"]),
    ("template", "manage presets for `dev new`", &["template", "list"]),
    ("ci", "set up CI that tests, builds and releases on a tag", &["ci", "init"]),
];

pub fn run(ctx: &Ctx) -> Result<()> {
    if !ctx.interactive {
        Cli::command().print_help()?;
        println!();
        return Ok(());
    }
    let items: Vec<FuzzyItem> = ENTRIES.iter().map(|(n, d, _)| FuzzyItem::new(*n, *d)).collect();
    let idx = ui::fuzzy_pick(ctx, "What do you want to do?", items, 0, None)?;
    let mut argv = vec!["dev"];
    argv.extend_from_slice(ENTRIES[idx].2);
    let cli = Cli::try_parse_from(argv)?;
    match cli.command {
        Some(cmd) => dispatch(cmd, ctx),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Commands that need an argument of their own (a shell) or are not written yet.
    const SKIP: &[&str] = &["completions", "ask"];

    #[test]
    fn the_menu_lists_every_command() {
        let listed: Vec<&str> = ENTRIES.iter().map(|(n, _, _)| *n).collect();
        for sub in Cli::command().get_subcommands() {
            let name = sub.get_name();
            if SKIP.contains(&name) {
                continue;
            }
            assert!(listed.contains(&name), "`dev {name}` is missing from the launcher menu");
        }
    }

    #[test]
    fn every_menu_entry_parses() {
        for (name, _, argv) in ENTRIES {
            let mut full = vec!["dev"];
            full.extend_from_slice(argv);
            Cli::try_parse_from(full).unwrap_or_else(|e| panic!("menu entry `{name}` does not parse: {e}"));
        }
    }
}
