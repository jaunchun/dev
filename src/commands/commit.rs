//! Doc: docs/commands/dev commit.md
use super::{gate, util::say};
use crate::conventional;
use crate::ctx::Ctx;
use crate::diffprep;
use crate::error::{usage, DevError};
use crate::git;
use crate::llm::fit::Task;
use crate::llm::providers::{self, Kind};
use crate::llm::tokens;
use crate::llm::{self, ModelRef};
use crate::project;
use crate::redact;
use crate::ui::{self, Choice, InputOpts, Level};
use anyhow::{anyhow, Result};
use clap::Args;
use std::io::Write;

#[derive(Args)]
pub struct CommitArgs {
    #[arg(short, long, help = "Stage all changes first (git add -A)")]
    pub all: bool,
    #[arg(long, value_name = "PROVIDER/MODEL", help = "Use this model just this once")]
    pub model: Option<String>,
    #[arg(long, help = "Print the message and exit without committing")]
    pub print: bool,
}

pub const SYSTEM: &str = "You write git commit messages in the Conventional Commits format. \
You are given a list of changed files and a git diff. Describe what changed and why it matters; never repeat the diff.\n\
Rules:\n\
- First line: type(scope): description. At most 72 characters, imperative mood, lower case, no trailing period.\n\
- Types: feat, fix, perf, refactor, docs, style, test, build, ci, chore, revert.\n\
- The scope is optional: use the area of the code that changed (a directory or module name).\n\
- Add a blank line and a short body only when the change needs explanation. Wrap at 72 characters.\n\
- Mark breaking changes with ! after the type and add a BREAKING CHANGE: footer.\n\
- Output ONLY the commit message as plain text. No JSON, no code fences, no quotes, no diff, no commentary.\n\
Examples of good first lines:\n\
feat(auth): add token refresh on expiry\n\
fix(parser): handle empty input without panicking\n\
refactor(ui): split popup rendering from input handling\n\
chore(deps): update serde to 1.0.200";

/// Used when the repository has no commits yet: the whole project is "the diff", so the model is asked to
/// describe the project instead.
pub const SYSTEM_INITIAL: &str = "You write the commit message for the FIRST commit of a new git repository, in the Conventional Commits format. \
You are given the project name, its file list, its README and the start of each file.\n\
Rules:\n\
- First line: feat: initial commit of <what the project is>. At most 72 characters, lower case after the colon, no trailing period. \
<what the project is> is a short phrase such as \"a Rust CLI for shipping releases\".\n\
- Then a blank line and a body of 3 to 7 lines, each \"- <part>: <what it does>\", naming the real parts you can see \
(directories, modules, main files). Wrap at 72 characters.\n\
- Describe only what the files show. Do not invent features, files or names.\n\
- Output ONLY the commit message as plain text. No JSON, no code fences, no quotes, no diff, no commentary.\n\
Example:\n\
feat: initial commit of a markdown notes CLI\n\
\n\
- cli: argument parsing and the note, search and export commands\n\
- storage: SQLite-backed note store with full-text search\n\
- docs: README with install and usage instructions\n\
- tests: integration tests for every command";

const REMINDER: &str = "\n\nYour previous answer was not a commit message. Reply with ONLY the commit message text. The first line must look like `type(scope): description`.";
const MAX_OUT: u32 = 500;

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

/// Nothing changed since the last commit: say so, and say what that last commit was.
pub fn clean_tree_message(root: &std::path::Path) -> String {
    match git::try_run(root, &["log", "-1", "--format=%s"]).filter(|s| !s.is_empty()) {
        Some(last) => format!("dev commit: nothing to commit, the working tree is clean (the last commit is \"{last}\"). Change a file first, then run `dev commit` again"),
        None => "dev commit: nothing to commit: there are no files in this repository yet. Create or change a file first".to_string(),
    }
}

pub fn run(args: &CommitArgs, ctx: &Ctx) -> Result<()> {
    let root = git::root_of(&ctx.cwd).ok_or_else(|| usage("dev commit: not inside a git repository"))?;
    if args.all {
        git::run(&root, &["add", "-A"])?;
    }
    let mut changes = git::staged_numstat(&root);
    if changes.is_empty() && git::dirty_count(&root) == 0 {
        return Err(usage(clean_tree_message(&root)));
    }
    if changes.is_empty() {
        if ctx.interactive && ui::confirm(ctx, "Nothing is staged. Stage all changes (git add -A)?", true, None)? {
            git::run(&root, &["add", "-A"])?;
            changes = git::staged_numstat(&root);
        } else if !ctx.interactive {
            return Err(usage("dev commit: nothing is staged (use git add, or pass --all)"));
        }
        if changes.is_empty() {
            return Err(usage("dev commit: nothing to describe: the only changes are in files dev never sends to a model (.env files, *.pem, *.key)"));
        }
    }
    let initial = !git::has_commits(&root);
    let diff = git::staged_diff(&root);
    let stat = git::shortstat(&root, &["--cached"]);
    let recent = git::try_run(&root, &["log", "-5", "--format=%s"]).unwrap_or_default();
    let project_name = project::name_of(&root);
    let system = if initial { SYSTEM_INITIAL } else { SYSTEM };

    let mut model = match &args.model {
        Some(spec) => ModelRef::parse(spec)?,
        None => llm::model_for(&ctx.config, "commit")?,
    };
    let mut prepared = prepare(ctx, &model, system, &root, &project_name, &changes, &diff, initial, &recent)?;
    let estimated = tokens::estimate_for(&model.spec(), &format!("{system}{}", prepared.0.user));
    gate::run(ctx, &mut model, &Task::commit(estimated))?;
    if prepared.1 != model.spec() {
        prepared = prepare(ctx, &model, system, &root, &project_name, &changes, &diff, initial, &recent)?;
    }
    let (prep, _, redacted, budget) = (prepared.0, prepared.1, prepared.2, prepared.3);

    if initial {
        say(ctx, Level::Info, "first commit in this repository: asking for an initial-commit message that describes the project");
    }
    if redacted > 0 {
        say(ctx, Level::Info, &format!("redacted {redacted} secret-looking value{} before sending the changes", if redacted == 1 { "" } else { "s" }));
    }
    if !prep.left_out.is_empty() {
        say(ctx, Level::Info, &format!("left out generated files: {}", prep.left_out.join(", ")));
    }
    if prep.trimmed > 0 {
        say(ctx, Level::Warn, &format!("the changes need more than the {budget} tokens this model gets; every file is included, {} of them only in part", prep.trimmed));
    }

    let num_ctx = ctx.config.llm.num_ctx;
    let stream = ctx.interactive;
    let (mut message, mut shown) = generate(ctx, &model, system, &prep.user, num_ctx, stream)?;
    loop {
        if !shown {
            show(ctx, &message);
        }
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
        shown = false;
        match ui::select(ctx, "Use this commit message?", choices, 0, stat)? {
            0 => return commit(ctx, &root, &message),
            1 => {
                let (subject, body) = split_message(&message);
                let new = ui::input(ctx, "Subject line", InputOpts { default: subject, validate: Some(Box::new(|s: &str| if s.trim().is_empty() { Some("the subject cannot be empty".into()) } else { None })), ..Default::default() }, None)?;
                message = if body.is_empty() { new } else { format!("{new}\n\n{body}") };
            }
            2 => (message, shown) = generate(ctx, &model, system, &prep.user, num_ctx, stream)?,
            _ => return Err(DevError::Cancelled.into()),
        }
    }
}

/// Size the prompt to what the model can read. Returns the prepared prompt, the model it was sized for,
/// how many secrets were hidden and the token budget used.
#[allow(clippy::too_many_arguments)]
fn prepare(ctx: &Ctx, model: &ModelRef, system: &str, root: &std::path::Path, project_name: &str, changes: &[(String, u32, u32)], diff: &str, initial: bool, recent: &str) -> Result<(diffprep::Prepared, String, usize, u32)> {
    let spec = model.spec();
    let factor = tokens::Calibration::load().factor(&spec);
    let mut budget = (ctx.config.llm.max_diff_chars as f32 / 3.0) as u32;
    if providers::resolve(&ctx.config, &model.provider)?.kind == Kind::Ollama {
        // Ollama silently drops the START of a prompt that does not fit num_ctx, which removes the instructions.
        let reserved = (tokens::estimate(system) as f32 * factor) as u32 + MAX_OUT + 400;
        budget = budget.min(ctx.config.llm.num_ctx.saturating_sub(reserved));
    }
    let raw_budget = ((budget as f32 / factor) as u32).max(300);
    let mut prep = diffprep::prepare(root, project_name, changes, diff, initial, raw_budget, recent);
    let (clean, redacted) = redact::redact(&prep.user);
    prep.user = clean;
    Ok((prep, spec, redacted, budget))
}

/// Writes streamed text as the dim, indented block that `show` prints, so the message appears while it is written.
struct Printer {
    on: bool,
    started: bool,
    at_line_start: bool,
    prefix: String,
}

impl Printer {
    fn new(ctx: &Ctx, on: bool) -> Printer {
        Printer { on, started: false, at_line_start: true, prefix: format!("  {} ", ctx.paint(ctx.theme.dim, &ctx.theme.sym.sep)) }
    }

    fn push(&mut self, piece: &str) {
        if !self.on {
            return;
        }
        let mut out = std::io::stdout().lock();
        if !self.started {
            let _ = writeln!(out);
            self.started = true;
        }
        for ch in piece.chars() {
            if self.at_line_start && ch != '\n' {
                let _ = write!(out, "{}", self.prefix);
                self.at_line_start = false;
            }
            let _ = write!(out, "{ch}");
            if ch == '\n' {
                self.at_line_start = true;
            }
        }
        let _ = out.flush();
    }

    fn finish(&mut self) {
        if self.on && self.started {
            if !self.at_line_start {
                println!();
            }
            println!();
        }
    }
}

/// Returns the cleaned message and whether it is already on screen exactly as it will be committed.
fn generate(ctx: &Ctx, model: &ModelRef, system: &str, user: &str, num_ctx: u32, stream: bool) -> Result<(String, bool)> {
    let mut ask = user.to_string();
    for attempt in 0..2 {
        let mut printer = Printer::new(ctx, stream);
        let raw = llm::complete_streaming(ctx, model, system, &ask, MAX_OUT, num_ctx, &mut |t| printer.push(t)).map_err(|e| {
            let hint = if e.to_string().contains("could not reach") { "\n  is the server running? check with `dev doctor` or pick another model with `dev model`" } else { "" };
            anyhow!("{} could not write the message: {e:#}{hint}", model.spec())
        })?;
        printer.finish();
        let msg = clean_message(&raw);
        if msg.is_empty() {
            return Err(anyhow!("{} returned an empty message; try `dev model` to pick a different one", model.spec()));
        }
        if diffprep::looks_malformed(&msg) && attempt == 0 {
            say(ctx, Level::Warn, "that was not a commit message (small models sometimes answer with JSON or a copy of the diff); asking again");
            ask = format!("{user}{REMINDER}");
            continue;
        }
        let shown = printer.started && msg == raw.trim();
        return Ok((msg, shown));
    }
    unreachable!("the loop returns on its second pass")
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
