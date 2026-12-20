//! Doc: docs/commands/dev doctor.md
use super::util::{heading, say};
use crate::config;
use crate::ctx::Ctx;
use crate::integrations::{available, editors};
use crate::llm::{catalog, hardware};
use crate::ui::theme::Theme;
use crate::ui::Level;
use anyhow::Result;

pub fn run(ctx: &Ctx) -> Result<()> {
    heading(ctx, "dev doctor");
    let cfg_path = config::config_path();
    say(ctx, if cfg_path.exists() { Level::Ok } else { Level::Info }, &format!("config: {}{}", cfg_path.display(), if cfg_path.exists() { "" } else { " (not created yet; defaults in use, `dev config init` writes one)" }));
    match Theme::load(&ctx.config.ui.theme) {
        Ok(t) => say(ctx, Level::Ok, &format!("theme: {}", t.name)),
        Err(e) => say(ctx, Level::Bad, &format!("theme '{}' fails to load: {e:#}", ctx.config.ui.theme)),
    }
    let (w, h) = ratatui::crossterm::terminal::size().unwrap_or((0, 0));
    say(ctx, if ctx.interactive { Level::Ok } else { Level::Warn }, &format!("terminal: {}, {w}x{h}, colour {}", if ctx.interactive { "interactive" } else { "not interactive (popups are disabled)" }, if ctx.color() { "on" } else { "off" }));

    println!();
    heading(ctx, "Tools");
    for (cmd, what, needed) in [("git", "commits, tags, diffs", true), ("gh", "GitHub releases", false), ("glab", "GitLab releases", false), ("docker", "image builds", false), ("pil", "pil integration", false), ("nvidia-smi", "VRAM detection for model warnings", false)] {
        let ok = available(cmd);
        say(ctx, if ok { Level::Ok } else if needed { Level::Bad } else { Level::Info }, &format!("{cmd:<11} {what}{}", if ok { "" } else { "  (not found)" }));
    }
    match editors::detect(&ctx.config.editor) {
        Some(e) if available(&e) => say(ctx, Level::Ok, &format!("editor: {e}")),
        Some(e) => say(ctx, Level::Warn, &format!("editor '{e}' is set but not on PATH")),
        None => say(ctx, Level::Info, "editor: none found on PATH (dev open will print the path)"),
    }
    let hw = hardware::detect(&ctx.config);
    say(ctx, if hw.vram_gb.is_some() { Level::Ok } else { Level::Info }, &match hw.vram_gb {
        Some(v) => format!("GPU memory: {v:.1} GB"),
        None => "GPU memory: unknown (set hardware.vram_gb in the config to enable fit warnings for local models)".to_string(),
    });
    say(ctx, if cfg!(feature = "keychain") { Level::Ok } else { Level::Info }, if cfg!(feature = "keychain") { "OS keychain: built in" } else { "OS keychain: not in this build" });

    println!();
    heading(ctx, "Providers");
    let cat = catalog::gather(&ctx.config, true);
    for s in &cat.status {
        let (level, text) = match &s.state {
            catalog::State::Live(n) => (Level::Ok, format!("{} models", n)),
            catalog::State::Unconfigured(why) => (Level::Info, why.clone()),
            catalog::State::Unreachable(why) => (Level::Warn, why.clone()),
        };
        say(ctx, level, &format!("{:<11} {text}", s.id));
    }
    let default = format!("{}/{}", ctx.config.llm.provider, ctx.config.llm.model);
    println!();
    say(ctx, Level::Info, &format!("default model: {default} (change with `dev model`)"));
    Ok(())
}
