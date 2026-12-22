//! Doc: docs/commands/dev docs.md
use super::{gate, util::say};
use crate::ctx::Ctx;
use crate::docsgen::{self, Asker, Budgets, Cache, Note};
use crate::error::{usage, DevError};
use crate::llm::fit::Task;
use crate::llm::tokens;
use crate::llm::{self, ModelRef};
use crate::project;
use crate::ui::{self, Choice, Level};
use anyhow::{anyhow, Result};
use clap::Args;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Args, Default)]
pub struct DocsArgs {
    #[arg(long, help = "Write new notes and replace notes dev docs wrote earlier without asking (hand-written files still get a diff popup)")]
    pub yes: bool,
    #[arg(long, help = "Print the notes instead of writing them")]
    pub print: bool,
    #[arg(long, value_name = "PROVIDER/MODEL", help = "Use this model just this once")]
    pub model: Option<String>,
    #[arg(long, value_name = "NOTE", help = "Only this note; repeat for several: readme, architecture, how-it-works, api, cli")]
    pub only: Vec<String>,
    #[arg(long, value_name = "DIR", default_value = "docs", help = "Where the notes go (the README always goes to the project root)")]
    pub out: PathBuf,
    #[arg(long, help = "Ignore remembered file summaries and ask the model about every file again")]
    pub refresh: bool,
    #[arg(long, help = "Show what would be read and written and call no model")]
    pub dry_run: bool,
}

struct LlmAsker<'a> {
    ctx: &'a Ctx,
    model: &'a ModelRef,
    window: u32,
}

impl Asker for LlmAsker<'_> {
    fn ask(&self, system: &str, user: &str, max_out: u32) -> Result<String> {
        llm::complete_streaming(self.ctx, self.model, system, user, max_out, self.window, &mut |_| {})
            .map(|t| t.trim().to_string())
            .map_err(|e| anyhow!("{} could not answer: {e:#}", self.model.spec()))
    }

    fn spec(&self) -> String {
        self.model.spec()
    }
}

/// One line that is rewritten in place while work goes on.
struct Status {
    on: bool,
    width: usize,
}

impl Status {
    fn update(&mut self, text: &str) {
        if !self.on {
            return;
        }
        let shown: String = text.chars().take(100).collect();
        let pad = self.width.saturating_sub(shown.chars().count());
        print!("\r  {shown}{}", " ".repeat(pad));
        let _ = std::io::stdout().flush();
        self.width = shown.chars().count();
    }

    fn clear(&mut self) {
        if self.on && self.width > 0 {
            print!("\r{}\r", " ".repeat(self.width + 2));
            let _ = std::io::stdout().flush();
            self.width = 0;
        }
    }
}

struct Generated {
    path: PathBuf,
    text: String,
}

pub fn run(args: &DocsArgs, ctx: &Ctx) -> Result<()> {
    let root = project::find_root(&ctx.cwd).ok_or_else(|| usage("dev docs: not inside a project (no .git, VERSION, Cargo.toml, package.json, pyproject.toml or .pil found)"))?;
    run_in(ctx, args, &root).map(|_| ())
}

/// The docs step of `dev ship`: the same run with its defaults, returning the files that were written.
pub fn regenerate(ctx: &Ctx, root: &Path) -> Result<Vec<PathBuf>> {
    run_in(ctx, &DocsArgs { out: PathBuf::from("docs"), ..Default::default() }, root)
}

/// Lines of a unified diff between two texts (without colour).
pub fn diff_lines(old: &str, new: &str) -> Vec<String> {
    let d = similar::TextDiff::from_lines(old, new);
    d.unified_diff().context_radius(3).header("current", "new").to_string().lines().map(str::to_string).collect()
}

fn show_diff(ctx: &Ctx, old: &str, new: &str) {
    let lines = diff_lines(old, new);
    for l in lines.iter().take(160) {
        let style = match l.chars().next() {
            Some('+') if !l.starts_with("+++") => ctx.theme.added,
            Some('-') if !l.starts_with("---") => ctx.theme.deleted,
            Some('@') => ctx.theme.accent,
            _ => ctx.theme.dim,
        };
        println!("    {}", ctx.paint(style, l));
    }
    if lines.len() > 160 {
        println!("    {}", ctx.paint(ctx.theme.dim, &format!("... {} more lines", lines.len() - 160)));
    }
}

fn without_marker(text: &str) -> &str {
    if docsgen::is_generated(text) {
        text.split_once('\n').map_or("", |x| x.1)
    } else {
        text
    }
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

pub fn run_in(ctx: &Ctx, args: &DocsArgs, root: &Path) -> Result<Vec<PathBuf>> {
    if !ctx.interactive && !args.yes && !args.print && !args.dry_run {
        return Err(usage("dev docs: needs an interactive terminal to review each file. Pass --yes (writes new notes and replaces ones dev docs wrote before), --print or --dry-run"));
    }
    let project_name = project::name_of(root);
    let out_dir = if args.out.is_absolute() { args.out.clone() } else { root.join(&args.out) };
    let out_rel = rel(root, &out_dir);

    let (sources, left_out) = docsgen::collect_sources(root, &out_rel);
    if sources.is_empty() {
        return Err(usage("dev docs: no source files found to document"));
    }
    if left_out > 0 {
        say(ctx, Level::Warn, &format!("this project has more than 400 source files: {left_out} deeper ones are left out of the notes"));
    }
    let cli = docsgen::has_cli(&sources);

    let wanted: Vec<Note> = if args.only.is_empty() {
        Note::ALL.to_vec()
    } else {
        let mut v = Vec::new();
        for o in &args.only {
            v.push(Note::parse(o).ok_or_else(|| usage(format!("dev docs: unknown note '{o}'. Choose from: readme, architecture, how-it-works, api, cli")))?);
        }
        v
    };
    let mut notes: Vec<Note> = wanted.into_iter().filter(|n| *n != Note::Cli || cli).collect();
    notes.sort();
    notes.dedup();
    if notes.is_empty() {
        return Err(usage("dev docs: this project has no command-line interface, so there is no CLI note to write"));
    }

    let mut model = match &args.model {
        Some(spec) => ModelRef::parse(spec)?,
        None => llm::model_for(&ctx.config, "docs")?,
    };
    let window = ctx.config.llm.docs_num_ctx;

    if args.dry_run {
        return dry_run(ctx, root, &out_dir, &model, &sources, &notes, window, args.refresh);
    }
    gate::run(ctx, &mut model, &Task::docs(window.saturating_sub(4000)))?;
    let factor = tokens::Calibration::load().factor(&model.spec());
    let budgets = Budgets { window, factor };
    let asker = LlmAsker { ctx, model: &model, window };
    let mut status = Status { on: ctx.interactive, width: 0 };

    // 1. a summary per file (remembered by content hash)
    let mut cache = if args.refresh { Cache { version: docsgen::PROMPT_VERSION, ..Default::default() } } else { Cache::load(root) };
    let mut cached = 0usize;
    let entries = {
        let mut progress = |i: usize, n: usize, path: &str, hit: bool| {
            if hit {
                cached += 1;
            }
            status.update(&format!("reading {i}/{n}  {path}{}", if hit { "  (remembered)" } else { "" }));
        };
        docsgen::build_entries(&asker, &sources, &mut cache, args.refresh, budgets.chunk(), &mut progress)
    };
    cache.save(root);
    status.clear();
    let entries = entries?;
    say(ctx, Level::Ok, &format!("read {} files ({} remembered from last time)", sources.len(), cached));

    // 2. make the summaries fit one request
    let facts = docsgen::facts(root, &project_name, &sources);
    let digest_budget = budgets.digest(&docsgen::note_system(Note::Architecture, &Note::ALL), &facts);
    status.update("condensing the summaries to fit the model...");
    let reduced = docsgen::reduce(&asker, entries, digest_budget, budgets.chunk());
    status.clear();
    let (entries, merged) = reduced?;
    if merged {
        say(ctx, Level::Info, &format!("the summaries were too long for one request ({window} tokens): merged them per directory"));
    }

    // 3. one note at a time
    let mut known = docsgen::existing_stems(&out_dir);
    for n in &notes {
        if *n != Note::Readme {
            known.insert(n.stem().to_string());
        }
    }
    let readme_links: BTreeMap<String, String> = notes.iter().filter(|n| **n != Note::Readme).map(|n| (n.stem().to_string(), format!("{out_rel}/{}.md", n.stem()))).collect();
    let linkable: Vec<Note> = Note::ALL.into_iter().filter(|n| notes.contains(n) || n.path(root, &out_dir).exists()).collect();
    let mut generated: Vec<Generated> = Vec::new();
    for (i, note) in notes.iter().enumerate() {
        status.update(&format!("writing {} ({}/{})...", note.stem(), i + 1, notes.len()));
        let others: Vec<Note> = linkable.iter().copied().filter(|n| n != note).collect();
        let raw = docsgen::synthesize(&asker, *note, &facts, &entries, &others);
        status.clear();
        let text = docsgen::finalize(*note, &project_name, &raw?, &model.spec(), &known, &readme_links)?;
        generated.push(Generated { path: note.path(root, &out_dir), text });
    }

    if args.print {
        for g in &generated {
            println!("----- {} -----\n{}", rel(root, &g.path), g.text);
        }
        return Ok(Vec::new());
    }

    // 4. write, showing a diff before replacing anything
    let mut written = Vec::new();
    let (mut kept, mut unchanged) = (0, 0);
    let mut yes_all = args.yes;
    for g in &generated {
        match write_one(ctx, root, g, &mut yes_all)? {
            Outcome::Written => written.push(g.path.clone()),
            Outcome::Unchanged => unchanged += 1,
            Outcome::Kept => kept += 1,
        }
    }
    say(ctx, Level::Ok, &format!("{} written, {unchanged} unchanged, {kept} kept as they were", written.len()));
    if !written.is_empty() {
        println!("{}", super::util::dim(ctx, "next: review the notes, then `dev commit`"));
    }
    Ok(written)
}

enum Outcome {
    Written,
    Unchanged,
    Kept,
}

fn write_file(root: &Path, g: &Generated) -> Result<()> {
    if let Some(dir) = g.path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(&g.path, &g.text).map_err(|e| anyhow!("could not write {}: {e}", rel(root, &g.path)))
}

fn write_one(ctx: &Ctx, root: &Path, g: &Generated, yes_all: &mut bool) -> Result<Outcome> {
    let name = rel(root, &g.path);
    let existing = fs::read_to_string(&g.path).ok();
    if let Some(old) = &existing {
        if without_marker(old).trim() == without_marker(&g.text).trim() {
            say(ctx, Level::Info, &format!("{name}: no changes"));
            return Ok(Outcome::Unchanged);
        }
    }
    let handwritten = existing.as_deref().map_or(false, |o| !docsgen::is_generated(o));
    // Without a person to ask, only new files and files dev docs wrote itself are touched.
    if *yes_all && !handwritten || !ctx.interactive && !handwritten {
        write_file(root, g)?;
        say(ctx, Level::Ok, &format!("wrote {name}"));
        return Ok(Outcome::Written);
    }
    if !ctx.interactive {
        say(ctx, Level::Warn, &format!("kept your hand-written {name}; run `dev docs` in a terminal to review a diff"));
        return Ok(Outcome::Kept);
    }
    let lines = g.text.lines().count();
    loop {
        let (question, choices) = match &existing {
            Some(_) => (
                format!("{name} already exists{}: replace it with the new version?", if handwritten { " (written by hand)" } else { "" }),
                vec![Choice::new("Write").key('w'), Choice::new("Show diff").key('d'), Choice::new("Skip").key('s')],
            ),
            None => (
                format!("Create {name} ({lines} lines)?"),
                vec![Choice::new("Write").key('w'), Choice::new("Preview").key('p'), Choice::new("Skip").key('s'), Choice::new("Write all remaining").key('a')],
            ),
        };
        match (ui::select(ctx, &question, choices, 0, None)?, existing.is_some()) {
            (0, _) => {
                write_file(root, g)?;
                say(ctx, Level::Ok, &format!("wrote {name}"));
                return Ok(Outcome::Written);
            }
            (1, true) => show_diff(ctx, existing.as_deref().unwrap_or(""), &g.text),
            (1, false) => {
                for l in g.text.lines().take(60) {
                    println!("    {}", ctx.paint(ctx.theme.dim, l));
                }
                if lines > 60 {
                    println!("    {}", ctx.paint(ctx.theme.dim, &format!("... {} more lines", lines - 60)));
                }
            }
            (2, _) => return Ok(Outcome::Kept),
            (3, false) => {
                *yes_all = true;
                write_file(root, g)?;
                say(ctx, Level::Ok, &format!("wrote {name}"));
                return Ok(Outcome::Written);
            }
            _ => return Err(DevError::Cancelled.into()),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn dry_run(ctx: &Ctx, root: &Path, out_dir: &Path, model: &ModelRef, sources: &[docsgen::Source], notes: &[Note], window: u32, refresh: bool) -> Result<Vec<PathBuf>> {
    let cache = Cache::load(root);
    let spec = model.spec();
    let remembered = if refresh { 0 } else { sources.iter().filter(|s| cache.get(&s.rel, &s.hash, &spec).is_some()).count() };
    let total_tokens: u32 = sources.iter().map(|s| tokens::estimate(&s.text)).sum();
    println!("dev docs {}  (dry run: no model is called, nothing is written)", project::name_of(root));
    println!("  {} model {spec}, {window} tokens of context", ctx.theme.sym.info);
    println!("  {} {} source files, about {total_tokens} tokens; {remembered} already summarised", ctx.theme.sym.info, sources.len());
    println!("  {} about {} model calls ({} file summaries, {} notes, plus merging if the summaries are long)", ctx.theme.sym.info, sources.len() - remembered + notes.len(), sources.len() - remembered, notes.len());
    for n in notes {
        let p = n.path(root, out_dir);
        let state = match fs::read_to_string(&p) {
            Ok(t) if docsgen::is_generated(&t) => "replaces an earlier generated version",
            Ok(_) => "exists and was written by hand: you will see a diff first",
            Err(_) => "new file",
        };
        println!("  {} {} ({state})", ctx.theme.sym.info, rel(root, &p));
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diffs_show_added_and_removed_lines_with_context() {
        let d = diff_lines("a\nb\nc\nd\n", "a\nB\nc\nd\n");
        assert!(d.iter().any(|l| l == "-b") && d.iter().any(|l| l == "+B"), "{d:?}");
        assert!(d.iter().any(|l| l.starts_with("@@")));
        assert!(diff_lines("same\n", "same\n").is_empty());
    }

    #[test]
    fn the_marker_line_is_ignored_when_comparing() {
        let a = format!("{}\n# T\nbody\n", docsgen::marker_line("m1"));
        let b = format!("{}\n# T\nbody\n", docsgen::marker_line("m2"));
        assert_eq!(without_marker(&a), without_marker(&b));
        assert_eq!(without_marker("# hand written\n"), "# hand written\n");
    }
}
