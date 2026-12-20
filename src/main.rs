mod bump;
mod changelog;
mod cli;
mod commands;
mod config;
mod conventional;
mod ctx;
mod error;
mod git;
mod integrations;
mod llm;
mod project;
mod redact;
mod ui;
mod zipper;

use clap::Parser;

fn run() -> anyhow::Result<()> {
    let cli = cli::Cli::parse();
    let ctx = ctx::Ctx::load(cli.no_color)?;
    match cli.command {
        Some(cmd) => commands::dispatch(cmd, &ctx),
        None => commands::launcher::run(&ctx),
    }
}

fn main() {
    let code = match run() {
        Ok(()) => 0,
        Err(e) => {
            let code = error::exit_code(&e);
            if code == 130 {
                eprintln!("cancelled");
            } else {
                eprintln!("dev: {e:#}");
            }
            code
        }
    };
    std::process::exit(code);
}
