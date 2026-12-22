mod bump;
mod changelog;
mod cli;
mod commands;
mod config;
mod conventional;
mod ctx;
mod diffprep;
mod docsgen;
mod error;
mod git;
mod integrations;
mod llm;
mod platform;
mod project;
mod templates;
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
                eprintln!("{}", error_line(&format!("{e:#}")));
            }
            code
        }
    };
    std::process::exit(code);
}

/// Messages that already start with the command ("dev commit: nothing to commit") are not prefixed a second time.
fn error_line(msg: &str) -> String {
    if msg.starts_with("dev ") {
        msg.to_string()
    } else {
        format!("dev: {msg}")
    }
}

#[cfg(test)]
mod tests {
    use super::error_line;

    #[test]
    fn errors_are_prefixed_once() {
        assert_eq!(error_line("dev commit: nothing to commit"), "dev commit: nothing to commit");
        assert_eq!(error_line("tag v1 already exists"), "dev: tag v1 already exists");
        assert_eq!(error_line("developers, developers"), "dev: developers, developers");
    }
}
