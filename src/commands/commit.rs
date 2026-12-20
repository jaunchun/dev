//! Doc: docs/commands/dev commit.md
use super::{gate, util::say};
use crate::conventional;
use crate::ctx::Ctx;
use crate::error::{usage, DevError};
use crate::git;
use crate::llm::fit::Task;
use crate::llm::{self, ModelRef};
use crate::redact;
use crate::ui::{self, Choice, InputOpts, Level};
use anyhow::{anyhow, Result};
use clap::Args;

#[derive(Args)]
pub struct CommitArgs {
    #[arg(short, long, help = "Stage all changes first (git add -A)")]
    pub all: bool,
    #[arg(long, value_name = "PROVIDER/MODEL", help = "Use this model just this once")]
    pub model: Option<String>,
    #[arg(long, help = "Print the message and exit without committing")]
    pub print: bool,
}

const SYSTEM: &str = "You write git commit messages in the Conventional Commits format.\n\
Rules:\n\
- First line: type(scope): description. At most 72 characters, imperative mood, no trailing period.\n\
- Types: feat, fix, perf, refactor, docs, style, test, build, ci, chore, revert.\n\
- Add a blank line and a short body only when the change needs explanation. Wrap at 72 characters.\n\
- Mark breaking changes with ! after the type and add a BREAKING CHANGE: footer.\n\
- Output ONLY the commit message. No code fences, no quotes, no commentary.";

pub fn clean_message(raw: &str) -> String {
    let lines: Vec<&str> = raw.lines().filter(|l| !l.trim_start().starts_with("```")).collect();
    let text = lines.join("\n");
    let text = text.trim();
    let text = text.strip_prefix("Commit message:").map(str::trim).unwrap_or(text);
    let unquoted = if text.len() > 1 && text.starts_with('"') && text.ends_with('"') { &text[1..text.len() - 1] } else { text };
    unquoted.trim().to_string()
}

pub fn split_message(msg: &str) -> (String, String) {
    let mut it = msg.splitn(2, '\n');
    let subject = it.next().unwrap_or("").trim().to_string();
    let body = it.next().unwrap_or("").trim().to_string();
    (subject, body)
}

pub fn run(args: &CommitArgs, ctx: &Ctx) -> Result<()> {
    let root = git::root_of(&ctx.cwd).ok_or_else(|| usage("dev commit: not inside a git repository"))?;
    if args.all {
        git::run(&root, &["add", "-A"])?;
    }
    let mut diff = git::staged_diff(&root);
    if diff.trim().is_empty() {
        if ctx.interactive && ui::confirm(ctx, "Nothing is staged. Stage all changes (git add -A)?", true, None)? {
            git::run(&root, &["add", "-A"])?;
            diff = git::staged_diff(&root);
        } else if !ctx.interactive {
            return Err(usage("dev commit: nothing is staged (use git add, or pass --all)"));
        }
        if diff.trim().is_empty() {
            return Err(usage("dev commit: there are no staged changes to describe"));
        }
    }
    let stat = git::shortstat(&root, &["--cached"]);
    let (clean, redacted) = redact::redact(&diff);
    if redacted > 0 {
        say(ctx, Level::Info, &format!("redacted {redacted} secret-looking value{} before sending the diff", if redacted == 1 { "" } else { "s" }));
    }
    let limit = ctx.config.llm.max_diff_chars;
    let (payload, truncated) = if clean.chars().count() > limit {
        (clean.chars().take(limit).collect::<String>() + "\n[diff truncated]", true)
    } else {
        (clean, false)
    };
    if truncated {
        say(ctx, Level::Warn, &format!("diff is larger than {limit} characters; sending the first part only"));
    }

    let mut model = match &args.model {
        Some(spec) => ModelRef::parse(spec)?,
        None => llm::model_for(&ctx.config, "commit")?,
    };
    gate::run(ctx, &mut model, &Task::commit(payload.len()))?;

    let recent = git::try_run(&root, &["log", "-5", "--format=%s"]).unwrap_or_default();
    let user = format!("Recent commit subjects (for style):\n{recent}\n\nStaged diff:\n{payload}");

    let mut message = generate(ctx, &model, &user)?;
    loop {
        show(ctx, &message);
        let (subject, _) = split_message(&message);
        if conventional::parse(&subject, "").kind == conventional::Kind::Other {
            say(ctx, Level::Warn, "the first line is not in Conventional Commits form (type(scope): description)");
        }
        if args.print {
            return Ok(());
        }
        if !ctx.interactive {
            return commit(ctx, &root, &message);
        }
        let choices = vec![
            Choice::new("Commit").key('c'),
            Choice::new("Edit subject").key('e'),
            Choice::new("Regenerate").key('r'),
            Choice::new("Abort").key('a'),
        ];
        match ui::select(ctx, "Use this commit message?", choices, 0, stat)? {
            0 => return commit(ctx, &root, &message),
            1 => {
                let (subject, body) = split_message(&message);
                let new = ui::input(ctx, "Subject line", InputOpts { default: subject, validate: Some(Box::new(|s: &str| if s.trim().is_empty() { Some("the subject cannot be empty".into()) } else { None })), ..Default::default() }, None)?;
                message = if body.is_empty() { new } else { format!("{new}\n\n{body}") };
            }
            2 => message = generate(ctx, &model, &user)?,
            _ => return Err(DevError::Cancelled.into()),
        }
    }
}

fn generate(ctx: &Ctx, model: &ModelRef, user: &str) -> Result<String> {
    let raw = llm::complete(ctx, model, SYSTEM, user, 400).map_err(|e| {
        let hint = if e.to_string().contains("could not reach") { "\n  is the server running? check with `dev doctor` or pick another model with `dev model`" } else { "" };
        anyhow!("{} could not write the message: {e:#}{hint}", model.spec())
    })?;
    let msg = clean_message(&raw);
    if msg.is_empty() {
        return Err(anyhow!("{} returned an empty message; try `dev model` to pick a different one", model.spec()));
    }
    Ok(msg)
}

fn show(ctx: &Ctx, message: &str) {
    println!();
    for line in message.lines() {
        println!("  {} {}", ctx.paint(ctx.theme.dim, &ctx.theme.sym.sep), line);
    }
    println!();
}

fn commit(ctx: &Ctx, root: &std::path::Path, message: &str) -> Result<()> {
    let (subject, body) = split_message(message);
    let mut args = vec!["commit", "-m", subject.as_str()];
    if !body.is_empty() {
        args.push("-m");
        args.push(body.as_str());
    }
    let out = git::run(root, &args)?;
    say(ctx, Level::Ok, out.lines().next().unwrap_or("committed"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_fences_quotes_and_labels() {
        assert_eq!(clean_message("```\nfeat: add x\n```"), "feat: add x");
        assert_eq!(clean_message("\"fix: y\""), "fix: y");
        assert_eq!(clean_message("Commit message: chore: z"), "chore: z");
        assert_eq!(clean_message("  \n feat(ui): a\n\n body \n"), "feat(ui): a\n\n body");
    }

    #[test]
    fn splits_subject_and_body() {
        assert_eq!(split_message("feat: a\n\nbody line"), ("feat: a".to_string(), "body line".to_string()));
        assert_eq!(split_message("feat: a"), ("feat: a".to_string(), String::new()));
    }
}
