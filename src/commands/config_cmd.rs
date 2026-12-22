//! Doc: docs/commands/dev config.md
use super::util::say;
use crate::config;
use crate::ctx::Ctx;
use crate::integrations::editors;
use crate::ui::Level;
use anyhow::{bail, Result};
use clap::{Args, Subcommand};
use std::fs;

fn path_display(p: &std::path::Path) -> String {
    p.display().to_string()
}

#[derive(Args)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub action: Option<ConfigCmd>,
}

#[derive(Subcommand)]
pub enum ConfigCmd {
    #[command(about = "Print the config file path")]
    Path,
    #[command(about = "Print the settings dev is using right now")]
    Show,
    #[command(about = "Write a commented starter config if none exists")]
    Init,
    #[command(about = "Open the config in your editor")]
    Edit,
    #[command(about = "Change one setting, e.g. `dev config set llm.num_ctx 16384`")]
    Set {
        #[arg(help = "Dotted name, like llm.num_ctx or ship.steps.test")]
        key: String,
        #[arg(help = "New value (true/false, a number, or text)", allow_hyphen_values = true)]
        value: String,
    },
    #[command(about = "Print one setting, e.g. `dev config get llm.model`")]
    Get {
        #[arg(help = "Dotted name, like llm.model")]
        key: String,
    },
    #[command(about = "Remove a setting from the file so its default applies again")]
    Unset {
        #[arg(help = "Dotted name, like llm.num_ctx")]
        key: String,
    },
}

pub fn run(args: &ConfigArgs, ctx: &Ctx) -> Result<()> {
    let path = config::config_path();
    match args.action.as_ref().unwrap_or(&ConfigCmd::Show) {
        ConfigCmd::Path => {
            println!("{}", path.display());
            Ok(())
        }
        ConfigCmd::Show => {
            print!("{}", toml::to_string_pretty(&ctx.config)?);
            Ok(())
        }
        ConfigCmd::Init => {
            if path.exists() {
                bail!("{} already exists", path.display());
            }
            if let Some(d) = path.parent() {
                fs::create_dir_all(d)?;
            }
            fs::write(&path, config::TEMPLATE)?;
            say(ctx, Level::Ok, &format!("wrote {}", path.display()));
            Ok(())
        }
        ConfigCmd::Set { key, value } => {
            let shown = config::set_checked(key, value)?;
            say(ctx, Level::Ok, &format!("{key} = {shown}"));
            Ok(())
        }
        ConfigCmd::Get { key } => match config::get_value(&ctx.config, key).map_err(crate::error::usage)? {
            Some(v) => {
                println!("{v}");
                Ok(())
            }
            None => {
                println!("(not set)");
                Ok(())
            }
        },
        ConfigCmd::Unset { key } => {
            let path: Vec<&str> = key.split('.').collect();
            config::kind_of(&path).map_err(crate::error::usage)?;
            if config::unset_value(&path)? {
                say(ctx, Level::Ok, &format!("{key} removed from {}; the default applies again", path_display(&config::config_path())));
            } else {
                say(ctx, Level::Info, &format!("{key} was not set in the file; nothing to remove"));
            }
            Ok(())
        }
        ConfigCmd::Edit => {
            if !path.exists() {
                if let Some(d) = path.parent() {
                    fs::create_dir_all(d)?;
                }
                fs::write(&path, config::TEMPLATE)?;
            }
            match editors::detect(&ctx.config.editor) {
                Some(e) => editors::open(&e, &path),
                None => bail!("no editor found; open {} yourself", path.display()),
            }
        }
    }
}
