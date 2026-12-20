//! Doc: docs/commands/dev log.md
use super::util::say;
use crate::ctx::Ctx;
use crate::error::usage;
use crate::git;
use crate::integrations::vault;
use crate::project;
use crate::ui::Level;
use anyhow::Result;
use chrono::{Duration, NaiveDate};
use clap::Args;
use std::path::Path;

#[derive(Args)]
pub struct LogArgs {
    #[arg(long, help = "Print instead of writing to the vault")]
    pub print: bool,
    #[arg(long, help = "Only the current project")]
    pub here: bool,
    #[arg(long, value_name = "YYYY-MM-DD", help = "Another day (default: today)")]
    pub date: Option<String>,
}

pub fn collect_day(root: &Path, day: NaiveDate) -> Vec<(String, String)> {
    let since = format!("{day}T00:00:00");
    let until = format!("{}T00:00:00", day + Duration::days(1));
    let mut args = vec!["log".to_string(), format!("--since={since}"), format!("--until={until}"), "--format=%h\u{1f}%s".to_string()];
    if let Some(email) = git::try_run(root, &["config", "user.email"]) {
        args.push(format!("--author={email}"));
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    git::try_run(root, &refs)
        .map(|t| t.lines().filter_map(|l| l.split_once('\u{1f}')).map(|(h, s)| (h.to_string(), s.to_string())).collect())
        .unwrap_or_default()
}

pub fn render(per_project: &[(String, Vec<(String, String)>)]) -> String {
    let mut out = String::new();
    for (name, commits) in per_project.iter().filter(|(_, c)| !c.is_empty()) {
        out.push_str(&format!("### {name}\n"));
        for (h, s) in commits {
            out.push_str(&format!("- {s} (`{h}`)\n"));
        }
        out.push('\n');
    }
    if out.is_empty() {
        "- no commits that day\n".to_string()
    } else {
        out.trim_end().to_string() + "\n"
    }
}

pub fn run(args: &LogArgs, ctx: &Ctx) -> Result<()> {
    let day = match &args.date {
        Some(d) => NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| usage(format!("dev log: '{d}' is not a date like 2026-12-19")))?,
        None => chrono::Local::now().date_naive(),
    };
    let roots = if args.here {
        vec![project::find_root(&ctx.cwd).ok_or_else(|| usage("dev log: not inside a project"))?]
    } else {
        project::discover(&ctx.config.projects_path())
    };
    let per: Vec<(String, Vec<(String, String)>)> = roots.iter().filter(|r| project::has_git(r)).map(|r| (project::name_of(r), collect_day(r, day))).collect();
    let body = render(&per);
    if args.print {
        print!("{body}");
        return Ok(());
    }
    let vault_dir = ctx.config.vault_path();
    if !vault_dir.is_dir() {
        return Err(usage(format!("dev log: vault folder {} does not exist (set `vault` in ~/.devrc.toml, or use --print)", vault_dir.display())));
    }
    let note = vault::daily_note(&vault_dir, &ctx.config.daily_note_format, &day);
    vault::write(&note, body.trim_end())?;
    say(ctx, Level::Ok, &format!("wrote the dev log section of {}", note.display()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_only_projects_with_commits() {
        let per = vec![
            ("a".to_string(), vec![("abc1234".to_string(), "feat: x".to_string())]),
            ("b".to_string(), vec![]),
        ];
        let out = render(&per);
        assert!(out.contains("### a\n- feat: x (`abc1234`)"));
        assert!(!out.contains("### b"));
        assert_eq!(render(&[]), "- no commits that day\n");
    }
}
