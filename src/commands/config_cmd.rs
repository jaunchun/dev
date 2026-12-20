//! Doc: docs/commands/dev config.md
use super::util::say;
use crate::config;
use crate::ctx::Ctx;
use crate::integrations::editors;
use crate::ui::Level;
use anyhow::{bail, Result};
use clap::{Args, Subcommand};
use std::fs;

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
