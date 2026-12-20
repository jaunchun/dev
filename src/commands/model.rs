//! Doc: docs/commands/dev model.md
use super::util::{dim, heading, kilo, say};
use crate::config;
use crate::ctx::Ctx;
use crate::error::{usage, DevError};
use crate::llm::catalog::{self, Catalog, ModelInfo, State};
use crate::llm::fit::{self, Finding, Task};
use crate::llm::{hardware, ModelRef};
use crate::ui::{self, Choice, FuzzyItem, Level};
use anyhow::Result;
use clap::Args;
use std::io::Write;

pub const LLM_COMMANDS: &[&str] = &["commit", "todo"];

#[derive(Args)]
pub struct ModelArgs {
    #[arg(long = "for", value_name = "COMMAND", help = "Set the model for one command (commit, todo) instead of everything")]
    pub for_cmd: Option<String>,
    #[arg(long, help = "Re-query every provider instead of using the cache")]
    pub refresh: bool,
    #[arg(long, help = "Print the table instead of opening the picker")]
    pub list: bool,
}

fn availability(m: &ModelInfo, cat: &Catalog) -> &'static str {
    if m.live {
        return "● ready";
    }
    match cat.status.iter().find(|s| s.id == m.provider).map(|s| &s.state) {
        Some(State::Unreachable(_)) => "○ offline",
        Some(State::Unconfigured(_)) => "○ needs setup",
        _ if m.local => "○ not installed",
        _ => "○ not in your list",
    }
}

fn describe(m: &ModelInfo, cat: &Catalog) -> String {
    let mut parts = Vec::new();
    parts.push(availability(m, cat).to_string());
    if let Some(c) = m.ctx {
        parts.push(format!("{} ctx", kilo(c)));
    }
    if let Some(s) = m.size_gb {
        parts.push(format!("{s:.1} GB"));
    }
    if let (Some(i), Some(o)) = (m.price_in, m.price_out) {
        parts.push(format!("${i}/{o} per M"));
    }
    let tags: Vec<&str> = m.tags.iter().map(String::as_str).collect();
    parts.push(tags.join(" "));
    parts.join(" · ")
}

fn rank(findings: &[Finding]) -> Vec<Finding> {
    let mut v = findings.to_vec();
    v.sort_by(|a, b| b.level.cmp(&a.level));
    v
}

pub fn run(args: &ModelArgs, ctx: &Ctx) -> Result<()> {
    if let Some(c) = &args.for_cmd {
        if !LLM_COMMANDS.contains(&c.as_str()) {
            return Err(usage(format!("dev model --for: '{c}' is not an LLM command (use one of: {})", LLM_COMMANDS.join(", "))));
        }
    }
    if ctx.interactive {
        eprint!("checking providers...");
        let _ = std::io::stderr().flush();
    }
    let cat = catalog::gather(&ctx.config, args.refresh);
    if ctx.interactive {
        eprint!("\r\x1b[2K");
    }
    let hw = hardware::detect(&ctx.config);
    if args.list || !ctx.interactive {
        return print_table(ctx, &cat, hw.vram_gb);
    }

    let task = if args.for_cmd.as_deref() == Some("commit") { Task::commit(8000) } else { Task::general() };
    let current = crate::llm::model_for(&ctx.config, args.for_cmd.as_deref().unwrap_or("")).ok();
    let items: Vec<FuzzyItem> = cat
        .models
        .iter()
        .map(|m| {
            let findings = rank(&fit::check(m, &task, &hw, &cat.models, cat.problem(&m.provider)));
            let is_current = current.as_ref().map(|c| c.spec() == m.spec()).unwrap_or(false);
            let detail = if is_current { format!("{} · current", describe(m, &cat)) } else { describe(m, &cat) };
            let mut item = FuzzyItem::new(m.spec(), detail);
            for f in findings.into_iter().take(3) {
                let text = match f.suggest {
                    Some(s) => format!("{} (try {s})", f.text),
                    None => f.text,
                };
                item = item.info(f.level, text);
            }
            item
        })
        .collect();
    let stat_line = match hw.vram_gb {
        Some(v) => format!("Pick a model ({v:.1} GB VRAM detected)"),
        None => "Pick a model".to_string(),
    };
    let idx = ui::fuzzy_pick(ctx, &stat_line, items, 3, None)?;
    let picked = &cat.models[idx];
    let findings = fit::check(picked, &task, &hw, &cat.models, cat.problem(&picked.provider));
    if fit::worst(&findings) == Level::Bad {
        super::util::print_findings(ctx, &rank(&findings), false);
        if !ui::confirm(ctx, "This model has problems. Use it anyway?", false, None)? {
            return Err(DevError::Cancelled.into());
        }
    }

    let target = match &args.for_cmd {
        Some(c) => Some(c.clone()),
        None => {
            let mut choices = vec![Choice::new("Everything").hint("the default for every command").key('e')];
            for c in LLM_COMMANDS {
                choices.push(Choice::new(*c).hint(format!("only for dev {c}")));
            }
            let i = ui::select(ctx, &format!("Use {} for:", picked.spec()), choices, 0, None)?;
            if i == 0 { None } else { Some(LLM_COMMANDS[i - 1].to_string()) }
        }
    };
    match target {
        Some(c) => {
            config::set_value(&["llm", "commands", &c], toml_edit::Value::from(picked.spec()))?;
            say(ctx, Level::Ok, &format!("dev {c} will use {}", picked.spec()));
        }
        None => {
            let r = ModelRef { provider: picked.provider.clone(), model: picked.id.clone() };
            config::set_value(&["llm", "provider"], toml_edit::Value::from(r.provider.as_str()))?;
            config::set_value(&["llm", "model"], toml_edit::Value::from(r.model.as_str()))?;
            say(ctx, Level::Ok, &format!("default model is now {}", r.spec()));
        }
    }
    Ok(())
}

fn print_table(ctx: &Ctx, cat: &Catalog, vram: Option<f32>) -> Result<()> {
    heading(ctx, "Providers");
    for s in &cat.status {
        let (level, text) = match &s.state {
            State::Live(n) => (Level::Ok, format!("{} ({}): {n} models", s.label, s.id)),
            State::Unconfigured(why) => (Level::Info, format!("{} ({}): {why}", s.label, s.id)),
            State::Unreachable(why) => (Level::Warn, format!("{} ({}): {why}", s.label, s.id)),
        };
        say(ctx, level, &text);
    }
    println!();
    heading(ctx, &format!("Models{}", vram.map(|v| format!(" ({v:.1} GB VRAM detected)")).unwrap_or_default()));
    for m in &cat.models {
        println!("{}  {}", if m.live { ctx.paint(ctx.theme.ok, "●") } else { dim(ctx, "○") }, format!("{:<44} {}", m.spec(), dim(ctx, &describe(m, cat))));
    }
    Ok(())
}
