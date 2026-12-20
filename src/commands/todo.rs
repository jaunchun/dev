//! Doc: docs/commands/dev todo.md
use super::{gate, util::{dim, heading, say}};
use crate::ctx::Ctx;
use crate::llm::fit::Task;
use crate::llm::{self};
use crate::project;
use crate::ui::Level;
use crate::zipper;
use anyhow::{anyhow, Result};
use clap::Args;
use ignore::WalkBuilder;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Args)]
pub struct TodoArgs {
    #[arg(long, help = "Rank the notes with the LLM and print a short plan")]
    pub plan: bool,
    #[arg(long, help = "Scan every project in projects_dir, not just this one")]
    pub all: bool,
}

pub struct Note {
    pub file: PathBuf,
    pub line: usize,
    pub tag: String,
    pub text: String,
}

pub fn scan(root: &Path) -> Vec<Note> {
    let re = Regex::new(r"\b(TODO|FIXME|HACK|XXX)\b[:\s(]*(.*)$").unwrap();
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_global(false)
        .require_git(false)
        .filter_entry(|e| !zipper::is_excluded(&e.file_name().to_string_lossy()))
        .build();
    let mut notes = Vec::new();
    for entry in walker.flatten() {
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        if entry.metadata().map(|m| m.len() > 512 * 1024).unwrap_or(true) {
            continue;
        }
        let Ok(text) = fs::read_to_string(entry.path()) else { continue };
        for (i, l) in text.lines().enumerate() {
            if let Some(c) = re.captures(l) {
                notes.push(Note {
                    file: entry.path().strip_prefix(root).unwrap_or(entry.path()).to_path_buf(),
                    line: i + 1,
                    tag: c[1].to_string(),
                    text: c[2].trim().trim_end_matches("*/").trim().to_string(),
                });
            }
        }
        if notes.len() >= 500 {
            break;
        }
    }
    notes.sort_by(|a, b| a.file.cmp(&b.file).then(a.line.cmp(&b.line)));
    notes
}

pub fn run(args: &TodoArgs, ctx: &Ctx) -> Result<()> {
    let roots: Vec<PathBuf> = if args.all {
        project::discover(&ctx.config.projects_path())
    } else {
        vec![project::find_root(&ctx.cwd).ok_or_else(|| crate::error::usage("dev todo: not inside a project (use --all to scan projects_dir)"))?]
    };
    let mut all: Vec<(String, Note)> = Vec::new();
    for r in &roots {
        let name = project::name_of(r);
        all.extend(scan(r).into_iter().map(|n| (name.clone(), n)));
    }
    if all.is_empty() {
        say(ctx, Level::Ok, "no TODO, FIXME, HACK or XXX notes found");
        return Ok(());
    }
    let mut last = String::new();
    for (proj, n) in &all {
        let head = if args.all { format!("{proj}/{}", n.file.display()) } else { n.file.display().to_string() };
        if head != last {
            heading(ctx, &head.replace('\\', "/"));
            last = head;
        }
        let style = if n.tag == "FIXME" || n.tag == "HACK" { ctx.theme.warn } else { ctx.theme.accent };
        println!("  {} {} {}", dim(ctx, &format!("{:>4}", n.line)), ctx.paint(style, &n.tag), n.text);
    }
    println!("\n{}", dim(ctx, &format!("{} note{}", all.len(), if all.len() == 1 { "" } else { "s" })));
    if args.plan {
        let mut model = llm::model_for(&ctx.config, "todo")?;
        gate::run(ctx, &mut model, &Task::todo_plan(all.len().min(150)))?;
        let list: String = all
            .iter()
            .take(150)
            .map(|(p, n)| format!("{p}/{}:{} {} {}", n.file.display(), n.line, n.tag, n.text))
            .collect::<Vec<_>>()
            .join("\n");
        let system = "You are a pragmatic tech lead. Given TODO notes from a codebase, pick the 5 most worth doing first. For each give: the note's file:line, one sentence on why it matters, and a rough size (small, medium, large). Be brief and concrete. Plain text, no markdown headings.";
        println!();
        let answer = llm::complete(ctx, &model, system, &list, 700).map_err(|e| anyhow!("{} could not rank the notes: {e:#}", model.spec()))?;
        heading(ctx, &format!("Plan ({})", model.spec()));
        println!("{}", answer.trim());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_notes_with_lines_and_skips_excluded_dirs() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("src")).unwrap();
        fs::create_dir_all(d.path().join("node_modules")).unwrap();
        fs::write(d.path().join("src/a.rs"), "fn a() {}\n// TODO: split this up\n// FIXME(me) leak\n").unwrap();
        fs::write(d.path().join("node_modules/x.js"), "// TODO: not mine\n").unwrap();
        let notes = scan(d.path());
        assert_eq!(notes.len(), 2);
        assert_eq!((notes[0].line, notes[0].tag.as_str(), notes[0].text.as_str()), (2, "TODO", "split this up"));
        assert_eq!(notes[1].tag, "FIXME");
    }
}
