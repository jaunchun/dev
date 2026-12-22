//! Doc: docs/commands/dev key.md
use super::util::say;
use crate::ctx::Ctx;
use crate::error::usage;
use crate::llm::{keys, providers};
use crate::ui::{self, FuzzyItem, InputOpts, Level};
use anyhow::Result;
use clap::{Args, Subcommand};

#[derive(Args)]
pub struct KeyArgs {
    #[command(subcommand)]
    pub action: Option<KeyCmd>,
}

#[derive(Subcommand)]
pub enum KeyCmd {
    #[command(about = "Store a key (typed hidden): in the OS keychain, or on Linux in a private file in ~/.dev")]
    Set { provider: Option<String> },
    #[command(about = "Remove a stored key")]
    Rm { provider: String },
    #[command(about = "Show where each provider's key comes from (never the key itself)")]
    List,
}

pub fn run(args: &KeyArgs, ctx: &Ctx) -> Result<()> {
    match &args.action {
        None | Some(KeyCmd::List) => list(ctx),
        Some(KeyCmd::Set { provider }) => set(ctx, provider.clone()),
        Some(KeyCmd::Rm { provider }) => {
            providers::resolve(&ctx.config, provider)?;
            keys::remove(provider)?;
            say(ctx, Level::Ok, &format!("removed the stored key for {provider}"));
            Ok(())
        }
    }
}

fn list(ctx: &Ctx) -> Result<()> {
    for id in providers::all_ids(&ctx.config) {
        let r = providers::resolve(&ctx.config, &id)?;
        if r.local && r.key_env.is_none() {
            continue;
        }
        let env_set = r.key_env.as_ref().map(|e| std::env::var(e).map(|v| !v.is_empty()).unwrap_or(false)).unwrap_or(false);
        let (level, text) = if env_set {
            (Level::Ok, format!("from ${}", r.key_env.clone().unwrap_or_default()))
        } else if keys::get(&id).is_some() {
            (Level::Ok, "stored by dev key".to_string())
        } else {
            (Level::Info, format!("none (set ${} or run `dev key set {id}`)", r.key_env.clone().unwrap_or_else(|| "KEY".into())))
        };
        say(ctx, level, &format!("{id:<11} {text}"));
    }
    Ok(())
}

fn set(ctx: &Ctx, provider: Option<String>) -> Result<()> {
    let id = match provider {
        Some(p) => p,
        None if ctx.interactive => {
            let ids: Vec<String> = providers::all_ids(&ctx.config)
                .into_iter()
                .filter(|i| providers::resolve(&ctx.config, i).map(|r| r.needs_key() || r.key_env.is_some()).unwrap_or(false))
                .collect();
            let items = ids.iter().map(|i| FuzzyItem::new(i.clone(), "")).collect();
            ids[ui::fuzzy_pick(ctx, "Store a key for which provider?", items, 0, None)?].clone()
        }
        None => return Err(usage("dev key set: give a provider id")),
    };
    providers::resolve(&ctx.config, &id)?;
    let secret = ui::input(
        ctx,
        &format!("API key for {id} (hidden)"),
        InputOpts { mask: true, validate: Some(Box::new(|s: &str| if s.trim().is_empty() { Some("the key cannot be empty".into()) } else { None })), ..Default::default() },
        None,
    )?;
    keys::set(&id, secret.trim())?;
    say(ctx, Level::Ok, &format!("stored the key for {id} in {} (an environment variable still wins if set)", keys::backend_description()));
    Ok(())
}
