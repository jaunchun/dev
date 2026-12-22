//! Doc: docs/commands/dev open.md
use super::util::say;
use crate::ctx::Ctx;
use crate::error::usage;
use crate::integrations::editors;
use crate::project;
use crate::ui::{self, fuzzy, FuzzyItem, Level};
use anyhow::{bail, Result};
use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct OpenArgs {
    #[arg(help = "Part of a project name; opens directly when only one matches")]
    pub query: Option<String>,
    #[arg(long, help = "Editor command to use for this run")]
    pub editor: Option<String>,
    #[arg(long, help = "Print the path instead of opening (needs a query that matches one project)")]
    pub path: bool,
}

/// When the configured folder has no projects: the folder that holds the project you are standing in, or the
/// folder you are standing in, if either of them has projects.
pub fn nearby_projects_dir(ctx: &Ctx, configured: &std::path::Path) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let start = project::find_root(&ctx.cwd).unwrap_or_else(|| ctx.cwd.clone());
    candidates.extend(start.ancestors().skip(1).take(2).map(|p| p.to_path_buf()));
    candidates.push(ctx.cwd.clone());
    candidates.into_iter().filter(|c| c != configured).map(|c| (project::discover(&c).len(), c)).filter(|(n, _)| *n > 0).max_by_key(|(n, _)| *n).map(|(_, c)| c)
}

fn tags(root: &std::path::Path) -> String {
    let mut t = Vec::new();
    if project::has_git(root) {
        t.push("git");
    }
    if project::has_pil(root) {
        t.push("pil");
    }
    t.extend(project::ecosystems(root));
    t.join(" · ")
}

pub fn run(args: &OpenArgs, ctx: &Ctx) -> Result<()> {
    let mut dir = ctx.config.projects_path();
    let mut projects: Vec<PathBuf> = project::discover(&dir);
    if projects.is_empty() {
        let Some(alt) = nearby_projects_dir(ctx, &dir) else {
            return Err(usage(format!("dev open: no projects found in {}. Point dev at your projects folder with `dev config set projects_dir <folder>`", dir.display())));
        };
        let alt_projects = project::discover(&alt);
        if ctx.interactive {
            let q = format!("No projects in {}. Use {} instead ({} found) and remember it?", dir.display(), alt.display(), alt_projects.len());
            if ui::confirm(ctx, &q, true, None)? {
                crate::config::set_checked("projects_dir", &alt.to_string_lossy())?;
                say(ctx, Level::Ok, &format!("projects_dir is now {}", alt.display()));
                dir = alt;
                projects = alt_projects;
            }
        } else {
            return Err(usage(format!(
                "dev open: no projects found in {}, but {} has {}. Run `dev config set projects_dir \"{}\"` to use it",
                dir.display(),
                alt.display(),
                alt_projects.len(),
                alt.display()
            )));
        }
        if projects.is_empty() {
            return Err(usage(format!("dev open: no projects found in {}. Point dev at your projects folder with `dev config set projects_dir <folder>`", dir.display())));
        }
    }
    let _ = &dir;
    if let Some(q) = &args.query {
        let mut scored: Vec<(i32, PathBuf)> = projects
            .into_iter()
            .filter_map(|p| fuzzy::score(q, &project::name_of(&p)).map(|s| (s, p)))
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        projects = scored.into_iter().map(|(_, p)| p).collect();
        if projects.is_empty() {
            return Err(usage(format!("dev open: no project matches '{q}'")));
        }
    }
    let chosen = if projects.len() == 1 {
        projects[0].clone()
    } else if ctx.interactive && !args.path {
        let items: Vec<FuzzyItem> = projects.iter().map(|p| FuzzyItem::new(project::name_of(p), tags(p))).collect();
        projects[ui::fuzzy_pick(ctx, "Which project?", items, 0, None)?].clone()
    } else {
        let names: Vec<String> = projects.iter().take(8).map(|p| project::name_of(p)).collect();
        return Err(usage(format!("dev open: several projects match ({}); be more specific", names.join(", "))));
    };
    if args.path {
        println!("{}", chosen.display());
        return Ok(());
    }
    let setting = args.editor.clone().unwrap_or_else(|| ctx.config.editor.clone());
    match editors::detect(&setting) {
        Some(editor) => {
            editors::open(&editor, &chosen)?;
            say(ctx, Level::Ok, &format!("opened {} in {editor}", project::name_of(&chosen)));
            Ok(())
        }
        None => bail!("no editor found on PATH (looked for code, codium, idea, ...); set `editor` in ~/.devrc.toml. Project path: {}", chosen.display()),
    }
}
