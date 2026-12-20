//! Doc: docs/commands/dev status.md
use super::util::{dim, heading};
use crate::ctx::Ctx;
use crate::git;
use crate::integrations::pil;
use crate::project;
use crate::ui::Level;
use anyhow::Result;
use std::path::PathBuf;

struct Row {
    name: String,
    branch: String,
    dirty: usize,
    ahead: u32,
    behind: u32,
    has_upstream: bool,
    version: String,
    flags: String,
    stale: Vec<(String, i64)>,
}

fn gather(root: &PathBuf, now: i64) -> Row {
    let is_git = project::has_git(root);
    let (ahead, behind, has_upstream) = if is_git { git::ahead_behind(root).map(|(a, b)| (a, b, true)).unwrap_or((0, 0, false)) } else { (0, 0, false) };
    let mut flags = Vec::new();
    if is_git {
        flags.push("git");
    }
    if project::has_pil(root) {
        flags.push("pil");
    }
    flags.extend(project::ecosystems(root));
    Row {
        name: project::name_of(root),
        branch: if is_git { git::branch(root) } else { "-".into() },
        dirty: if is_git { git::dirty_count(root) } else { 0 },
        ahead,
        behind,
        has_upstream,
        version: project::read_version(root).map(|(v, _)| v.to_string()).unwrap_or_else(|| "-".into()),
        flags: flags.join(" "),
        stale: if is_git { git::stale_branches(root, 30, now) } else { Vec::new() },
    }
}

fn pad(s: &str, w: usize) -> String {
    let n = s.chars().count();
    format!("{s}{}", " ".repeat(w.saturating_sub(n)))
}

pub fn run(ctx: &Ctx) -> Result<()> {
    let mut roots = project::discover(&ctx.config.projects_path());
    if let Some(here) = project::find_root(&ctx.cwd) {
        if !roots.contains(&here) {
            roots.insert(0, here);
        }
    }
    if roots.is_empty() {
        println!("no projects found in {} (set projects_dir in ~/.devrc.toml)", ctx.config.projects_path().display());
        return Ok(());
    }
    let now = chrono::Local::now().timestamp();
    let mut rows: Vec<Row> = roots.iter().map(|r| gather(r, now)).collect();
    rows.sort_by(|a, b| b.dirty.cmp(&a.dirty).then(a.name.cmp(&b.name)));
    let w = |f: &dyn Fn(&Row) -> usize, min: usize| rows.iter().map(f).max().unwrap_or(0).max(min);
    let (wn, wb, wv) = (w(&|r| r.name.chars().count(), 7), w(&|r| r.branch.chars().count(), 6), w(&|r| r.version.chars().count(), 7));
    println!("{}", dim(ctx, &format!("{} {} {} {} {} {}", pad("project", wn), pad("branch", wb), pad("state", 10), pad("sync", 7), pad("version", wv), "tools")));
    for r in &rows {
        let state = if r.dirty == 0 { ctx.paint(ctx.theme.ok, &pad("clean", 10)) } else { ctx.paint(ctx.theme.warn, &pad(&format!("{} changed", r.dirty), 10)) };
        let sync_text = if !r.has_upstream { "-".to_string() } else { format!("↑{} ↓{}", r.ahead, r.behind) };
        let sync = if r.ahead > 0 || r.behind > 0 { ctx.paint(ctx.theme.accent, &pad(&sync_text, 7)) } else { dim(ctx, &pad(&sync_text, 7)) };
        println!("{} {} {} {} {} {}", pad(&r.name, wn), pad(&r.branch, wb), state, sync, pad(&r.version, wv), dim(ctx, &r.flags));
    }
    let stale: Vec<&Row> = rows.iter().filter(|r| !r.stale.is_empty()).collect();
    if !stale.is_empty() {
        println!();
        for r in stale {
            let names: Vec<String> = r.stale.iter().map(|(n, d)| format!("{n} ({d}d)")).collect();
            super::util::say(ctx, Level::Info, &format!("{}: stale branches: {}", r.name, names.join(", ")));
        }
    }
    if let Some(here) = project::find_root(&ctx.cwd) {
        if pil::usable(&here, ctx.config.integrations.pil) {
            if let Some(text) = pil::status(&here) {
                println!();
                heading(ctx, &format!("pil status ({})", project::name_of(&here)));
                println!("{text}");
            }
        }
    }
    Ok(())
}
