//! Doc: docs/modules/cli.md
use crate::commands::{
    ci::CiArgs, commit::CommitArgs, config_cmd::ConfigArgs, docs::DocsArgs, key::KeyArgs, log::LogArgs, model::ModelArgs, new::NewArgs, open::OpenArgs,
    provider::ProviderArgs, ship::ShipArgs, template::TemplateArgs, theme_cmd::ThemeArgs, todo::TodoArgs,
};
use clap::{Parser, Subcommand};
use clap_complete::Shell;

#[derive(Parser)]
#[command(name = "dev", version, about = "A developer command center: inline terminal popups, Lua themes, a big model picker", arg_required_else_help = false)]
pub struct Cli {
    #[arg(long, global = true, help = "Disable colours")]
    pub no_color: bool,
    #[command(subcommand)]
    pub command: Option<Cmd>,
}

#[derive(Subcommand)]
pub enum Cmd {
    #[command(about = "Bump the version, write the changelog, tag, zip and release")]
    Ship(ShipArgs),
    #[command(about = "Write a Conventional Commit message for the staged changes with an LLM")]
    Commit(CommitArgs),
    #[command(about = "Open a project in your editor")]
    Open(OpenArgs),
    #[command(about = "Git and pil state of every project at a glance")]
    Status,
    #[command(about = "List TODO/FIXME notes, optionally ranked by an LLM")]
    Todo(TodoArgs),
    #[command(about = "Write today's commits into your Obsidian daily note")]
    Log(LogArgs),
    #[command(about = "Scaffold a new project")]
    New(NewArgs),
    #[command(about = "Pick the model dev uses, with fit warnings")]
    Model(ModelArgs),
    #[command(about = "List, add and test LLM providers (OpenAI-compatible, Ollama, your own host...)")]
    Provider(ProviderArgs),
    #[command(about = "Store API keys in the OS keychain")]
    Key(KeyArgs),
    #[command(about = "List, switch, create and preview Lua themes")]
    Theme(ThemeArgs),
    #[command(about = "Check that everything dev relies on works")]
    Doctor,
    #[command(about = "Show, create or edit ~/.devrc.toml")]
    Config(ConfigArgs),
    #[command(about = "Print shell completions (PowerShell, bash, zsh, fish)")]
    Completions { shell: Shell },
    #[command(about = "Write README, architecture, how-it-works, API and CLI notes for this project with an LLM")]
    Docs(DocsArgs),
    #[command(about = "Manage project presets for `dev new`: list, create, save from a project")]
    Template(TemplateArgs),
    #[command(about = "Set up CI: a workflow that tests, builds and releases when you push a tag")]
    Ci(CiArgs),
    #[command(about = "Ask a question about the current project (planned for v0.3.0)")]
    Ask,
}
