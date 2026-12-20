//! Doc: docs/commands/dev provider.md
use super::util::{dim, say};
use crate::config;
use crate::ctx::Ctx;
use crate::error::usage;
use crate::llm::providers::{self, Kind};
use crate::ui::{self, Choice, InputOpts, Level};
use anyhow::Result;
use clap::{Args, Subcommand};

#[derive(Args)]
pub struct ProviderArgs {
    #[command(subcommand)]
    pub action: Option<ProviderCmd>,
}

#[derive(Subcommand)]
pub enum ProviderCmd {
    #[command(about = "Show every provider and whether it is ready")]
    List,
    #[command(about = "Add or edit a provider (your own LLM host, a custom OpenAI-compatible URL, ...)")]
    Add { id: Option<String> },
    #[command(about = "Ping a provider and list its models")]
    Test { id: Option<String> },
}

pub fn run(args: &ProviderArgs, ctx: &Ctx) -> Result<()> {
    match &args.action {
        None | Some(ProviderCmd::List) => list(ctx),
        Some(ProviderCmd::Add { id }) => add(ctx, id.clone()),
        Some(ProviderCmd::Test { id }) => test(ctx, id.clone()),
    }
}

fn list(ctx: &Ctx) -> Result<()> {
    for id in providers::all_ids(&ctx.config) {
        let r = providers::resolve(&ctx.config, &id)?;
        let (level, text) = match r.problem() {
            None => (Level::Ok, "ready".to_string()),
            Some(p) => (Level::Info, p),
        };
        let place = if r.local { "local" } else { "cloud" };
        say(ctx, level, &format!("{:<11} {:<18} {} {}", id, r.label, dim(ctx, place), dim(ctx, &format!("{}  {}", r.base_url, text))));
    }
    Ok(())
}

fn add(ctx: &Ctx, id: Option<String>) -> Result<()> {
    if !ctx.interactive {
        return Err(usage("dev provider add: needs an interactive terminal (or edit [providers.<id>] in ~/.devrc.toml)"));
    }
    let id = match id {
        Some(i) => i,
        None => {
            let choices = vec![Choice::new("Your LLM host").hint("the host you built, id: llmhost").key('h'), Choice::new("Custom endpoint").hint("any OpenAI-compatible URL").key('c')];
            if ui::select(ctx, "Which provider do you want to add?", choices, 0, None)? == 0 {
                "llmhost".to_string()
            } else {
                ui::input(ctx, "Provider id (short, no spaces)", InputOpts { validate: Some(Box::new(|s: &str| super::new::valid_name(s))), ..Default::default() }, None)?
            }
        }
    };
    let existing = providers::resolve(&ctx.config, &id).ok();
    let kind_idx = ui::select(
        ctx,
        &format!("What API does {id} speak?"),
        vec![Choice::new("OpenAI-compatible").hint("llama.cpp, vLLM, LM Studio, your host, most others").key('o'), Choice::new("Ollama").key('l'), Choice::new("Anthropic").key('a'), Choice::new("Gemini").key('g')],
        0,
        None,
    )?;
    let kind = ["openai", "ollama", "anthropic", "gemini"][kind_idx];
    let default_url = existing.as_ref().map(|r| r.base_url.clone()).unwrap_or_default();
    let url = ui::input(
        ctx,
        &format!("Base URL of {id} (for OpenAI-compatible this usually ends in /v1)"),
        InputOpts {
            default: default_url,
            placeholder: "http://192.168.1.15:8080/v1".into(),
            validate: Some(Box::new(|s: &str| if s.starts_with("http://") || s.starts_with("https://") { None } else { Some("must start with http:// or https://".into()) })),
            ..Default::default()
        },
        None,
    )?;
    let local = ui::confirm(ctx, &format!("Is {id} on your own machines (no API key, code stays local)?"), existing.as_ref().map(|r| r.local).unwrap_or(true), None)?;
    let key_env = ui::input(ctx, "Environment variable that holds its API key (blank for none)", InputOpts::with_default(&existing.as_ref().and_then(|r| r.key_env.clone()).unwrap_or_default()), None)?;

    config::set_value(&["providers", &id, "kind"], toml_edit::Value::from(kind))?;
    config::set_value(&["providers", &id, "base_url"], toml_edit::Value::from(url.trim()))?;
    config::set_value(&["providers", &id, "local"], toml_edit::Value::from(local))?;
    if !key_env.trim().is_empty() {
        config::set_value(&["providers", &id, "api_key_env"], toml_edit::Value::from(key_env.trim()))?;
    }
    say(ctx, Level::Ok, &format!("saved [providers.{id}] in {}", config::config_path().display()));
    let mut fresh = ctx.config.clone();
    fresh.providers.insert(
        id.clone(),
        crate::config::ProviderOverride { kind: Some(kind.into()), base_url: Some(url.trim().into()), api_key_env: (!key_env.trim().is_empty()).then(|| key_env.trim().to_string()), local: Some(local) },
    );
    probe(ctx, &fresh, &id);
    Ok(())
}

fn probe(ctx: &Ctx, config: &crate::config::Config, id: &str) {
    match providers::resolve(config, id).and_then(|r| r.client(config.llm.timeout_secs.min(8))).and_then(|c| c.list_models()) {
        Ok(models) => {
            let names: Vec<String> = models.iter().take(5).map(|m| m.id.clone()).collect();
            say(ctx, Level::Ok, &format!("{id} answered with {} model{}: {}", models.len(), if models.len() == 1 { "" } else { "s" }, names.join(", ")));
        }
        Err(e) => say(ctx, Level::Warn, &format!("{id} saved, but the test failed: {e:#}")),
    }
}

fn test(ctx: &Ctx, id: Option<String>) -> Result<()> {
    let id = match id {
        Some(i) => i,
        None if ctx.interactive => {
            let ids = providers::all_ids(&ctx.config);
            let items = ids.iter().map(|i| ui::FuzzyItem::new(i.clone(), "")).collect();
            ids[ui::fuzzy_pick(ctx, "Test which provider?", items, 0, None)?].clone()
        }
        None => return Err(usage("dev provider test: give a provider id")),
    };
    probe(ctx, &ctx.config, &id);
    let _ = Kind::OpenAi;
    Ok(())
}
