//! Doc: docs/commands/dev ship.md
use super::util::{dim, say};
use crate::bump::{self, Bump};
use crate::changelog;
use crate::config::ShipSteps;
use crate::conventional::{self, Parsed};
use crate::ctx::Ctx;
use crate::error::usage;
use crate::git::{self, RawCommit};
use crate::integrations::{self, docker, forge, forge::Forge, pil};
use crate::project;
use crate::ui::{self, Check, Choice, DiffStat, Level};
use crate::zipper;
use anyhow::{bail, Context, Result};
use clap::{ArgGroup, Args};
use semver::Version;
use std::fs;
use std::path::{Path, PathBuf};

const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

#[derive(Args)]
#[command(group(ArgGroup::new("bump").args(["small", "patch", "minor", "major"]).multiple(false)))]
pub struct ShipArgs {
    #[arg(long, help = "Tiny change: patch-level bump that works even with no new commits")]
    pub small: bool,
    #[arg(long, help = "Bug fixes: x.y.Z")]
    pub patch: bool,
    #[arg(long, help = "New backwards-compatible features: x.Y.0")]
    pub minor: bool,
    #[arg(long, help = "Breaking changes: X.0.0")]
    pub major: bool,
    #[arg(long, help = "Show the plan and change nothing")]
    pub dry_run: bool,
    #[arg(long, value_name = "DIR", help = "Where to write the zip (default: ship.out_dir)")]
    pub out: Option<PathBuf>,
}

impl ShipArgs {
    fn bump_flag(&self) -> Option<Bump> {
        if self.small {
            Some(Bump::Small)
        } else if self.patch {
            Some(Bump::Patch)
        } else if self.minor {
            Some(Bump::Minor)
        } else if self.major {
            Some(Bump::Major)
        } else {
            None
        }
    }
}

struct Avail {
    git: bool,
    forge: Option<Forge>,
    docker: bool,
    pil: bool,
}

pub fn bump_choices(current: &Version, rec: Option<Bump>, reason: &str, star: &str) -> Vec<Choice> {
    [
        (Bump::Small, "tiny change, ships even with no new commits"),
        (Bump::Patch, "bug fixes"),
        (Bump::Minor, "new features, backwards compatible"),
        (Bump::Major, "breaking changes"),
    ]
    .into_iter()
    .map(|(b, desc)| {
        let next = bump::apply(current, b);
        let mut hint = format!("{current} → {next} · {desc}");
        let mut c = Choice::new(b.label());
        if Some(b) == rec {
            c = c.badge(star);
            hint.push_str(&format!(" · recommended: {reason}"));
        }
        c.hint(hint)
    })
    .collect()
}

pub fn run(args: &ShipArgs, ctx: &Ctx) -> Result<()> {
    let root = project::find_root(&ctx.cwd).ok_or_else(|| usage("dev ship: not inside a project (no .git, VERSION, Cargo.toml, package.json, pyproject.toml or .pil found)"))?;
    let name = project::name_of(&root);
    let git_top = git::root_of(&root);
    let is_git = git_top.as_ref().map(|g| g == &root || g.canonicalize().ok() == root.canonicalize().ok()).unwrap_or(false);
    if git_top.is_some() && !is_git {
        say(ctx, Level::Info, "this project sits inside a larger git repository: commit, tag and release steps are skipped");
    }

    let (current, source) = project::read_version(&root).unwrap_or((Version::new(0, 0, 0), "none"));
    let last_tag = if is_git { git::last_tag(&root) } else { None };
    let raw: Vec<RawCommit> = if is_git { git::commits_since(&root, last_tag.as_deref()) } else { Vec::new() };
    let parsed: Vec<Parsed> = conventional::parse_all(&raw);
    let rec = conventional::recommend(&parsed);
    let reason = conventional::recommendation_reason(&parsed);
    let stat: Option<DiffStat> = if is_git {
        let base = last_tag.clone().unwrap_or_else(|| EMPTY_TREE.to_string());
        git::shortstat(&root, &[&base])
    } else {
        None
    };

    let bump_flag = args.bump_flag();
    let chosen = match bump_flag {
        Some(b) => b,
        None => {
            if !ctx.interactive {
                return Err(usage("dev ship: choose a bump type with --small, --patch, --minor or --major (the popup needs an interactive terminal)"));
            }
            let choices = bump_choices(&current, rec, &reason, &ctx.theme.sym.star);
            let default = rec.map(|r| choices.iter().position(|c| c.label == r.label()).unwrap_or(1)).unwrap_or(0);
            let q = format!("What kind of version bump is this? (now {current})");
            let idx = ui::select(ctx, &q, choices, default, stat)?;
            [Bump::Small, Bump::Patch, Bump::Minor, Bump::Major][idx]
        }
    };
    let next = bump::apply(&current, chosen);
    let tag = format!("v{next}");

    let version_files: Vec<&str> = ["VERSION", "Cargo.toml", "package.json", "pyproject.toml"].into_iter().filter(|f| root.join(f).exists()).collect();
    let version_files_label = if version_files.is_empty() { "VERSION (new)".to_string() } else { version_files.join(", ") };

    let cfg = &ctx.config;
    let avail = Avail {
        git: is_git,
        forge: if is_git { forge::usable(git::remote_url(&root).as_deref(), cfg.integrations.github, cfg.integrations.gitlab) } else { None },
        docker: docker::usable(&root, cfg.integrations.docker),
        pil: pil::usable(&root, cfg.integrations.pil),
    };

    let mut steps = cfg.ship.steps.clone();
    let mut dry_run = args.dry_run;
    if bump_flag.is_none() {
        let (new_steps, dry) = choose_steps(ctx, &steps, &avail, dry_run, stat, &version_files_label)?;
        steps = new_steps;
        dry_run = dry;
    }
    if !avail.git {
        steps.commit_tag = false;
        steps.release = false;
    }
    if avail.forge.is_none() {
        steps.release = false;
    }
    if !avail.docker {
        steps.docker = false;
    }
    if !avail.pil {
        steps.pil_push = false;
    }
    if steps.release && !steps.commit_tag {
        steps.release = false;
    }

    if steps.commit_tag && git::try_run(&root, &["tag", "-l", &tag]).is_some() {
        bail!("tag {tag} already exists; pick a different bump or delete the tag first");
    }

    let out_dir = match &args.out {
        Some(p) if p.is_absolute() => p.clone(),
        Some(p) => ctx.cwd.join(p),
        None => root.join(&cfg.ship.out_dir),
    };
    let zip_name = format!("{name}-{tag}.zip");
    let zip_path = out_dir.join(&zip_name);
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let pairs: Vec<(RawCommit, Parsed)> = raw.into_iter().zip(parsed).collect();
    let section = changelog::render_section(&next.to_string(), &date, &pairs, chosen == Bump::Small);

    println!(
        "{} {}  {} → {} ({}){}",
        ctx.paint(ctx.theme.question, "dev ship"),
        name,
        current,
        ctx.paint(ctx.theme.accent, &next.to_string()),
        chosen.label(),
        if source == "none" { dim(ctx, "  (no version found, starting from 0.0.0)") } else { String::new() }
    );
    let mut plan: Vec<String> = Vec::new();
    if steps.version_files {
        plan.push(format!("update {version_files_label}"));
    }
    if steps.changelog {
        plan.push(format!("CHANGELOG.md: {} commit{} since {}", pairs.len(), if pairs.len() == 1 { "" } else { "s" }, last_tag.as_deref().unwrap_or("the beginning")));
    }
    if steps.commit_tag {
        plan.push(format!("git commit \"chore(release): {tag}\" and tag {tag}"));
        let dirty = git::dirty_count(&root);
        if dirty > 0 && !steps.include_uncommitted {
            plan.push(format!("note: {dirty} uncommitted file{} stay out of the release commit (but are in the zip)", if dirty == 1 { "" } else { "s" }));
        }
    }
    if steps.zip {
        plan.push(format!("zip {}", display_rel(&root, &zip_path)));
    }
    if steps.docker {
        plan.push(format!("docker build {}:{next}", docker::image_name(&name)));
    }
    if steps.release {
        plan.push(format!("push tag {tag} and create a {} release", avail.forge.map(|f| f.label()).unwrap_or("")));
    }
    if steps.pil_push {
        plan.push("pil push".to_string());
    }
    for p in &plan {
        println!("  {} {p}", ctx.theme.sym.info);
    }

    if dry_run {
        say(ctx, Level::Info, "dry run: nothing was changed");
        return Ok(());
    }

    let mut touched: Vec<PathBuf> = Vec::new();
    if steps.version_files {
        touched.extend(project::write_version(&root, &next)?);
        if touched.iter().any(|p| p.ends_with("Cargo.toml")) && root.join("Cargo.lock").exists() && integrations::available("cargo") {
            let _ = integrations::capture("cargo", &["update", "--workspace", "--offline"], &root);
            if git::try_run(&root, &["ls-files", "--error-unmatch", "Cargo.lock"]).is_some() {
                touched.push(root.join("Cargo.lock"));
            }
        }
        say(ctx, Level::Ok, &format!("version files now say {next}"));
    }
    if steps.changelog {
        let path = root.join("CHANGELOG.md");
        changelog::prepend(&path, &section)?;
        touched.push(path);
        say(ctx, Level::Ok, "CHANGELOG.md updated");
    }
    if steps.commit_tag {
        commit_and_tag(&root, &touched, &tag, steps.include_uncommitted)?;
        say(ctx, Level::Ok, &format!("committed and tagged {tag}"));
    }
    if steps.zip {
        let n = zipper::build(&root, &zip_path, &format!("{name}-{tag}")).context("building the zip")?;
        let size = fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);
        say(ctx, Level::Ok, &format!("{} ({n} files, {})", display_rel(&root, &zip_path), human_size(size)));
    }
    if steps.docker {
        let image = docker::build(&root, &name, &next.to_string())?;
        say(ctx, Level::Ok, &format!("docker image {image}"));
    }
    if steps.release {
        let notes = out_dir.join(format!("RELEASE_NOTES-{tag}.md"));
        fs::create_dir_all(&out_dir)?;
        fs::write(&notes, &section)?;
        forge::push_tag(&root, &tag)?;
        let asset = if steps.zip { Some(zip_path.as_path()) } else { None };
        forge::release(avail.forge.expect("checked above"), &root, &tag, &notes, asset)?;
        say(ctx, Level::Ok, &format!("{} release {tag} created", avail.forge.map(|f| f.label()).unwrap_or("")));
    }
    if steps.pil_push {
        pil::push(&root)?;
        say(ctx, Level::Ok, "pushed with pil");
    }
    if steps.commit_tag && !steps.release && git::remote_url(&root).is_some() {
        println!("{}", dim(ctx, &format!("next: git push --follow-tags   (ship never pushes the branch for you)")));
    }
    Ok(())
}

fn choose_steps(ctx: &Ctx, defaults: &ShipSteps, avail: &Avail, dry_flag: bool, stat: Option<DiffStat>, version_files: &str) -> Result<(ShipSteps, bool)> {
    let mut keys: Vec<&str> = Vec::new();
    let mut items: Vec<Check> = Vec::new();
    let mut add = |key: &'static str, label: &str, hint: &str, on: bool| {
        keys.push(key);
        items.push(Check::new(label, on).hint(hint));
    };
    add("version_files", "Update version files", version_files, defaults.version_files);
    add("changelog", "Write CHANGELOG.md", "from commits since the last tag", defaults.changelog);
    if avail.git {
        add("commit_tag", "Commit and tag", "release commit with only the touched files", defaults.commit_tag);
    }
    add("zip", "Build the zip", "name-vX.Y.Z.zip, .gitignore respected", defaults.zip);
    if let Some(f) = avail.forge {
        add("release", &format!("{} release", f.label()), &format!("pushes the tag, uses {}", f.cli()), defaults.release);
    }
    if avail.docker {
        add("docker", "Docker image", "docker build -t name:X.Y.Z", defaults.docker);
    }
    if avail.pil {
        add("pil_push", "pil push", "send this project to your pil host", defaults.pil_push);
    }
    if avail.git {
        add("include_uncommitted", "Include uncommitted changes in the release commit", "git add -A", defaults.include_uncommitted);
    }
    add("dry_run", "Dry run", "show the plan, change nothing", dry_flag);
    let result = ui::multi(ctx, "What should ship do?", items, stat)?;
    let on = |key: &str| keys.iter().position(|k| *k == key).map(|i| result[i]).unwrap_or(false);
    let steps = ShipSteps {
        version_files: on("version_files"),
        changelog: on("changelog"),
        commit_tag: on("commit_tag"),
        zip: on("zip"),
        release: on("release"),
        docker: on("docker"),
        pil_push: on("pil_push"),
        include_uncommitted: on("include_uncommitted"),
    };
    Ok((steps, on("dry_run")))
}

fn commit_and_tag(root: &Path, touched: &[PathBuf], tag: &str, all: bool) -> Result<()> {
    let msg = format!("chore(release): {tag}");
    if all {
        git::run(root, &["add", "-A"])?;
        git::run(root, &["commit", "-m", &msg])?;
    } else {
        let rels: Vec<String> = touched
            .iter()
            .map(|p| p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/"))
            .collect();
        let mut add = vec!["add", "--"];
        add.extend(rels.iter().map(String::as_str));
        git::run(root, &add)?;
        let mut commit = vec!["commit", "-m", msg.as_str(), "--only", "--"];
        commit.extend(rels.iter().map(String::as_str));
        git::run(root, &commit)?;
    }
    git::run(root, &["tag", "-a", tag, "-m", tag])?;
    Ok(())
}

fn display_rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

fn human_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_show_the_next_version_and_mark_the_recommendation() {
        let v = Version::new(0, 1, 0);
        let c = bump_choices(&v, Some(Bump::Minor), "2 feat", "★");
        let labels: Vec<&str> = c.iter().map(|x| x.label.as_str()).collect();
        assert_eq!(labels, ["small", "patch", "minor", "major"]);
        assert!(c[0].hint.contains("0.1.0 → 0.1.1"));
        assert!(c[2].hint.contains("0.1.0 → 0.2.0") && c[2].hint.contains("recommended: 2 feat"));
        assert_eq!(c[2].badge.as_deref(), Some("★"));
        assert!(c[1].badge.is_none());
        assert!(c[3].hint.contains("1.0.0"));
    }

    #[test]
    fn human_sizes() {
        assert_eq!(human_size(2048), "2.0 KB");
        assert_eq!(human_size(3 * 1_048_576), "3.0 MB");
    }
}
