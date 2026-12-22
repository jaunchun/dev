//! Doc: docs/modules/git.md
use crate::ui::DiffStat;
use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct RawCommit {
    pub hash: String,
    pub subject: String,
    pub body: String,
}

pub fn run(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .arg("-c")
        .arg("core.quotepath=off")
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| anyhow!("could not run git: {e}"))?;
    if !out.status.success() {
        return Err(anyhow!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

pub fn try_run(dir: &Path, args: &[&str]) -> Option<String> {
    run(dir, args).ok().filter(|s| !s.is_empty())
}

pub fn root_of(dir: &Path) -> Option<PathBuf> {
    try_run(dir, &["rev-parse", "--show-toplevel"]).map(PathBuf::from)
}

pub fn last_tag(root: &Path) -> Option<String> {
    try_run(root, &["describe", "--tags", "--abbrev=0", "--match", "v[0-9]*"])
}

pub fn commits_since(root: &Path, tag: Option<&str>) -> Vec<RawCommit> {
    let range = tag.map(|t| format!("{t}..HEAD")).unwrap_or_else(|| "HEAD".into());
    let Some(text) = try_run(root, &["log", "--format=%H%x1f%s%x1f%b%x1e", &range]) else {
        return Vec::new();
    };
    parse_log(&text)
}

pub fn parse_log(text: &str) -> Vec<RawCommit> {
    text.split('\u{1e}')
        .filter_map(|rec| {
            let rec = rec.trim_start_matches('\n');
            let mut parts = rec.splitn(3, '\u{1f}');
            let hash = parts.next()?.trim().to_string();
            if hash.is_empty() {
                return None;
            }
            Some(RawCommit {
                hash,
                subject: parts.next()?.trim().to_string(),
                body: parts.next().unwrap_or("").trim().to_string(),
            })
        })
        .collect()
}

pub fn shortstat(root: &Path, args: &[&str]) -> Option<DiffStat> {
    let mut full = vec!["diff", "--shortstat"];
    full.extend_from_slice(args);
    DiffStat::parse_shortstat(&try_run(root, &full)?)
}

pub fn dirty_count(root: &Path) -> usize {
    try_run(root, &["status", "--porcelain"]).map(|s| s.lines().count()).unwrap_or(0)
}

pub fn branch(root: &Path) -> String {
    try_run(root, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_else(|| "?".into())
}

pub fn ahead_behind(root: &Path) -> Option<(u32, u32)> {
    let text = try_run(root, &["rev-list", "--left-right", "--count", "@{u}...HEAD"])?;
    let mut it = text.split_whitespace();
    let behind = it.next()?.parse().ok()?;
    let ahead = it.next()?.parse().ok()?;
    Some((ahead, behind))
}

pub fn stale_branches(root: &Path, days: i64, now_unix: i64) -> Vec<(String, i64)> {
    let Some(text) = try_run(root, &["for-each-ref", "--format=%(refname:short) %(committerdate:unix)", "refs/heads"]) else {
        return Vec::new();
    };
    let current = branch(root);
    text.lines()
        .filter_map(|l| {
            let (name, ts) = l.rsplit_once(' ')?;
            let age = (now_unix - ts.parse::<i64>().ok()?) / 86_400;
            (age > days && name != current).then(|| (name.to_string(), age))
        })
        .collect()
}

pub fn remote_url(root: &Path) -> Option<String> {
    try_run(root, &["remote", "get-url", "origin"])
}

pub const SECRET_EXCLUDES: &[&str] =
    &[":(exclude).env*", ":(exclude)**/.env*", ":(exclude)*.pem", ":(exclude)*.key", ":(exclude)**/*.key", ":(exclude)**/*.pem"];

/// Files that are huge, machine-written and say nothing about what a change means. They are left out of
/// the text sent to the model (but listed with their line counts). Keep in sync with `diffprep::is_noise`.
pub const NOISE_EXCLUDES: &[&str] = &[
    ":(exclude)Cargo.lock", ":(exclude)**/Cargo.lock", ":(exclude)package-lock.json", ":(exclude)**/package-lock.json",
    ":(exclude)yarn.lock", ":(exclude)**/yarn.lock", ":(exclude)pnpm-lock.yaml", ":(exclude)**/pnpm-lock.yaml",
    ":(exclude)poetry.lock", ":(exclude)**/poetry.lock", ":(exclude)uv.lock", ":(exclude)**/uv.lock",
    ":(exclude)Pipfile.lock", ":(exclude)**/Pipfile.lock", ":(exclude)composer.lock", ":(exclude)**/composer.lock",
    ":(exclude)Gemfile.lock", ":(exclude)**/Gemfile.lock", ":(exclude)go.sum", ":(exclude)**/go.sum",
    ":(exclude)*.min.js", ":(exclude)*.min.css", ":(exclude)*.map", ":(exclude)*.svg",
];

/// True once the repository has at least one commit (HEAD exists). A fresh `git init` has none.
pub fn has_commits(root: &Path) -> bool {
    try_run(root, &["rev-parse", "--verify", "-q", "HEAD"]).is_some()
}

/// What changed in the index, one entry per file: `(path, added, deleted)`; binary files count as 0/0.
pub fn staged_numstat(root: &Path) -> Vec<(String, u32, u32)> {
    let mut args = vec!["diff", "--cached", "--numstat", "--no-renames", "--no-color", "--", "."];
    args.extend_from_slice(SECRET_EXCLUDES);
    try_run(root, &args).map(|t| parse_numstat(&t)).unwrap_or_default()
}

pub fn parse_numstat(text: &str) -> Vec<(String, u32, u32)> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.splitn(3, '\t');
            let (a, d, path) = (it.next()?, it.next()?, it.next()?);
            Some((path.trim().to_string(), a.parse().unwrap_or(0), d.parse().unwrap_or(0)))
        })
        .collect()
}

/// The staged diff without secret files and without lockfiles or generated files.
pub fn staged_diff(root: &Path) -> String {
    let mut args = vec!["diff", "--cached", "--no-color", "--no-renames", "--", "."];
    args.extend_from_slice(SECRET_EXCLUDES);
    args.extend_from_slice(NOISE_EXCLUDES);
    try_run(root, &args).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numstat_lines_become_path_and_counts() {
        let n = parse_numstat("12\t3\tsrc/a.rs\n-\t-\tlogo.png\n");
        assert_eq!(n, vec![("src/a.rs".to_string(), 12, 3), ("logo.png".to_string(), 0, 0)]);
    }

    #[test]
    fn parses_log_records() {
        let text = "abc\u{1f}feat: add x\u{1f}body line\u{1e}\ndef\u{1f}fix: y\u{1f}\u{1e}";
        let c = parse_log(text);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].subject, "feat: add x");
        assert_eq!(c[0].body, "body line");
        assert_eq!(c[1].hash, "def");
    }
}
