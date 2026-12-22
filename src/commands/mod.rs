//! Doc: docs/modules/commands.md
pub mod ci;
pub mod commit;
pub mod config_cmd;
pub mod docs;
pub mod doctor;
pub mod gate;
pub mod key;
pub mod launcher;
pub mod log;
pub mod model;
pub mod new;
pub mod open;
pub mod provider;
pub mod ship;
pub mod status;
pub mod template;
pub mod theme_cmd;
pub mod todo;
pub mod util;

use crate::cli::{Cli, Cmd};
use crate::ctx::Ctx;
use crate::error::usage;
use anyhow::Result;
use clap::CommandFactory;

pub fn dispatch(cmd: Cmd, ctx: &Ctx) -> Result<()> {
    match cmd {
        Cmd::Ship(a) => ship::run(&a, ctx),
        Cmd::Commit(a) => commit::run(&a, ctx),
        Cmd::Open(a) => open::run(&a, ctx),
        Cmd::Status => status::run(ctx),
        Cmd::Todo(a) => todo::run(&a, ctx),
        Cmd::Log(a) => log::run(&a, ctx),
        Cmd::New(a) => new::run(&a, ctx),
        Cmd::Model(a) => model::run(&a, ctx),
        Cmd::Provider(a) => provider::run(&a, ctx),
        Cmd::Key(a) => key::run(&a, ctx),
        Cmd::Theme(a) => theme_cmd::run(&a, ctx),
        Cmd::Doctor => doctor::run(ctx),
        Cmd::Config(a) => config_cmd::run(&a, ctx),
        Cmd::Completions { shell } => {
            clap_complete::generate(shell, &mut Cli::command(), "dev", &mut std::io::stdout());
            Ok(())
        }
        Cmd::Docs(a) => docs::run(&a, ctx),
        Cmd::Template(a) => template::run(&a, ctx),
        Cmd::Ci(a) => ci::run(&a, ctx),
        Cmd::Ask => Err(usage("`dev ask` is planned for v0.3.0 (see docs/NEXT-PHASE.md)")),
    }
}
