//! Doc: docs/commands/dev template.md
use super::new::templates_dir;
use super::util::{dim, heading, say};
use crate::ctx::Ctx;
use crate::error::{usage, DevError};
use crate::project;
use crate::templates::{self, Opts, Origin};
use crate::ui::{self, Level};
use anyhow::Result;
use clap::{Args, Subcommand};
use std::path::PathBuf;

#[derive(Args)]
pub struct TemplateArgs {
    #[command(subcommand)]
    pub action: TemplateCmd,
}

#[derive(Subcommand)]
pub enum TemplateCmd {
    #[command(about = "List the built-in languages and your own presets")]
    List,
    #[command(about = "Show what a preset creates")]
    Show {
        id: String,
    },
    #[command(about = "Create a new preset folder to edit (optionally starting from a built-in language)")]
    Init {
        id: String,
        #[arg(long, value_name = "PRESET", help = "Start from this built-in or custom preset (extends)")]
        from: Option<String>,
        #[arg(long, short, help = "One line shown in the list")]
        description: Option<String>,
    },
    #[command(about = "Turn an existing project into a preset (its name becomes {{name}})")]
    Save {
        id: String,
        #[arg(long, value_name = "DIR", help = "The project folder (default: the one you are in)")]
        from: Option<PathBuf>,
        #[arg(long, short, help = "One line shown in the list")]
        description: Option<String>,
        #[arg(long, help = "Copy the files exactly; do not turn the project name into {{name}}")]
        no_replace: bool,
        #[arg(long, help = "Replace a preset that already exists")]
        force: bool,
    },
    #[command(about = "Print the folder where your presets live")]
    Path,
    #[command(about = "Delete one of your presets")]
    Remove {
        id: String,
        #[arg(long, short, help = "Do not ask")]
        yes: bool,
    },
}

pub fn run(args: &TemplateArgs, ctx: &Ctx) -> Result<()> {
    let dir = templates_dir();
    match &args.action {
        TemplateCmd::List => list(ctx),
        TemplateCmd::Show { id } => show(ctx, id),
        TemplateCmd::Path => {
            println!("{}", dir.display());
            Ok(())
        }
        TemplateCmd::Init { id, from, description } => {
            let desc = description.clone().unwrap_or_else(|| match from {
                Some(f) => format!("{f} plus my changes"),
                None => "my preset".to_string(),
            });
            let made = templates::init(&dir, id, &desc, from.as_deref()).map_err(|e| usage(format!("dev template init: {e:#}")))?;
            say(ctx, Level::Ok, &format!("created {}", made.display()));
            println!("{}", dim(ctx, &format!("edit template.toml and add the files you want, then: dev new my-project --tpl {id}")));
            Ok(())
        }
        TemplateCmd::Save { id, from, description, no_replace, force } => {
            let start = from.clone().unwrap_or_else(|| ctx.cwd.clone());
            let root = project::find_root(&start).unwrap_or(start);
            let name = project::name_of(&root);
            let desc = description.clone().unwrap_or_else(|| format!("{name}, saved as a preset"));
            let rep = templates::save_from_project(&root, &dir, id, &name, &desc, !no_replace, *force).map_err(|e| usage(format!("dev template save: {e:#}")))?;
            say(ctx, Level::Ok, &format!("saved {} files from {} as the preset '{id}' in {}", rep.files, root.display(), dir.join(id).display()));
            if !no_replace {
                println!("  {} replaced the name '{name}' {} times with {{{{name}}}} (whole words only); check the files before you rely on it", ctx.theme.sym.info, rep.replacements);
            }
            if !rep.skipped.is_empty() {
                say(ctx, Level::Warn, &format!("left out {} file(s) bigger than 5 MB: {}", rep.skipped.len(), rep.skipped.join(", ")));
            }
            println!("{}", dim(ctx, &format!("use it with: dev new my-project --tpl {id}")));
            Ok(())
        }
        TemplateCmd::Remove { id, yes } => {
            if !*yes {
                if !ctx.interactive {
                    return Err(usage("dev template remove: pass --yes to delete without a popup"));
                }
                if !ui::confirm(ctx, &format!("Delete the preset '{id}' and its folder?"), false, None)? {
                    return Err(DevError::Cancelled.into());
                }
            }
            templates::remove(&dir, id).map_err(|e| usage(format!("dev template remove: {e:#}")))?;
            say(ctx, Level::Ok, &format!("removed the preset '{id}'"));
            Ok(())
        }
    }
}

fn list(ctx: &Ctx) -> Result<()> {
    let dir = templates_dir();
    let (all, broken) = templates::presets(&dir);
    heading(ctx, "Presets");
    for p in &all {
        let origin = match (&p.origin, p.overrides_builtin) {
            (Origin::Builtin, _) => "built in".to_string(),
            (Origin::Custom(_), true) => "yours, replaces the built-in".to_string(),
            (Origin::Custom(_), false) => match &p.extends {
                Some(e) => format!("yours, extends {e}"),
                None => "yours".to_string(),
            },
        };
        println!("  {:<12} {}  {}", p.id, p.description, dim(ctx, &format!("({origin})")));
    }
    for (id, why) in &broken {
        say(ctx, Level::Warn, &format!("{id}: broken: {why}"));
    }
    println!("\n{}", dim(ctx, &format!("your presets live in {}; `dev template init NAME` makes one", dir.display())));
    Ok(())
}

fn show(ctx: &Ctx, id: &str) -> Result<()> {
    let dir = templates_dir();
    let p = templates::find(&dir, id).map_err(|e| usage(format!("dev template show: {e:#}")))?;
    let vars = templates::all_vars("my-project", None, None, &p.vars);
    let planned = templates::plan(&dir, &p, &vars, Opts { versioning: true, docs: true })?;
    heading(ctx, &format!("{} ({})", p.id, p.description));
    for (rel, bytes) in &planned.files {
        println!("  {rel}  {}", dim(ctx, &format!("{} bytes{}", bytes.len(), if planned.executable.contains(rel) { ", executable" } else { "" })));
    }
    if !p.vars.is_empty() {
        println!("\n  variables (set with --var key=value):");
        for (k, v) in &p.vars {
            println!("    {k} = {v}");
        }
    }
    println!("\n{}", dim(ctx, "shown for a project called my-project, with CHANGELOG and docs"));
    Ok(())
}
