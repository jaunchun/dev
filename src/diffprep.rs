//! Doc: docs/modules/diffprep.md
//!
//! Turns "whatever is staged" into the text a model should read: lockfiles left out, every file given a fair
//! share of a token budget, and, for the very first commit of a repository, a project overview instead of
//! one giant diff.
use crate::llm::tokens;
use std::fs;
use std::path::Path;

/// Machine-written files: left out of the prompt, listed with their line counts. Keep in sync with `git::NOISE_EXCLUDES`.
pub fn is_noise(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    matches!(
        name,
        "Cargo.lock" | "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "poetry.lock" | "uv.lock" | "Pipfile.lock" | "composer.lock" | "Gemfile.lock" | "go.sum"
    ) || name.ends_with(".min.js")
        || name.ends_with(".min.css")
        || name.ends_with(".map")
        || name.ends_with(".svg")
}

/// Split a unified diff into `(path, text)` per file, in the order git printed them.
pub fn split_diff(diff: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in diff.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let path = rest.split(" b/").last().unwrap_or(rest).trim().to_string();
            out.push((path, String::new()));
        }
        if let Some((_, text)) = out.last_mut() {
            if !line.starts_with("index ") {
                text.push_str(line);
            }
        }
    }
    out
}

pub struct Budgeted {
    pub text: String,
    /// Files that were cut short or reduced to a one-line stub.
    pub trimmed: usize,
}

/// Give every file a fair share of `budget_tokens`: small files are kept whole, and the big ones split what is
/// left evenly, so one huge file can no longer push every other file out of the prompt.
pub fn fair_share(files: &[(String, String)], budget_tokens: u32, line_cap: Option<usize>) -> Budgeted {
    let capped: Vec<(String, String, usize)> = files
        .iter()
        .map(|(p, t)| match line_cap {
            Some(cap) if t.lines().count() > cap => {
                let kept: String = t.split_inclusive('\n').take(cap).collect();
                (p.clone(), kept, t.lines().count() - cap)
            }
            _ => (p.clone(), t.clone(), 0),
        })
        .collect();
    let sizes: Vec<u32> = capped.iter().map(|(_, t, _)| tokens::estimate(t)).collect();
    let mut order: Vec<usize> = (0..capped.len()).collect();
    order.sort_by_key(|&i| sizes[i]);
    let mut alloc = vec![0u32; capped.len()];
    let (mut remaining, mut left) = (budget_tokens, capped.len() as u32);
    for &i in &order {
        let share = remaining / left.max(1);
        alloc[i] = sizes[i].min(share);
        remaining = remaining.saturating_sub(alloc[i]);
        left -= 1;
    }
    let mut text = String::new();
    let mut trimmed = 0;
    for (i, (path, body, capped_lines)) in capped.iter().enumerate() {
        if alloc[i] >= sizes[i] {
            text.push_str(body);
            if *capped_lines > 0 {
                trimmed += 1;
                text.push_str(&format!("[... {capped_lines} more lines of {path} not shown]\n"));
            }
        } else if alloc[i] < 40 {
            trimmed += 1;
            let (added, deleted) = (body.lines().filter(|l| l.starts_with('+') && !l.starts_with("+++")).count(), body.lines().filter(|l| l.starts_with('-') && !l.starts_with("---")).count());
            text.push_str(&format!("[{path}: +{added} -{deleted}, no room to show it]\n"));
        } else {
            trimmed += 1;
            let (cut, _) = tokens::trim_to_tokens(body, alloc[i]);
            let hidden = body.lines().count().saturating_sub(cut.lines().count()) + capped_lines;
            text.push_str(&cut);
            if !cut.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&format!("[... {hidden} more lines of {path} not shown]\n"));
        }
        if !text.ends_with('\n') {
            text.push('\n');
        }
    }
    Budgeted { text, trimmed }
}

pub struct Prepared {
    pub user: String,
    pub trimmed: usize,
    pub left_out: Vec<String>,
}

fn counts(a: u32, d: u32, initial: bool) -> String {
    if initial {
        format!("+{a}")
    } else {
        format!("+{a} -{d}")
    }
}

pub fn manifest_description(root: &Path) -> Option<String> {
    let cargo = fs::read_to_string(root.join("Cargo.toml")).ok().and_then(|t| t.parse::<toml::Value>().ok()).and_then(|v| v.get("package")?.get("description")?.as_str().map(str::to_string));
    let npm = || fs::read_to_string(root.join("package.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v.get("description")?.as_str().map(str::to_string));
    let py = || fs::read_to_string(root.join("pyproject.toml")).ok().and_then(|t| t.parse::<toml::Value>().ok()).and_then(|v| v.get("project")?.get("description")?.as_str().map(str::to_string));
    cargo.or_else(npm).or_else(py).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn readme_head(root: &Path) -> Option<String> {
    for name in ["README.md", "Readme.md", "readme.md", "README"] {
        if let Ok(text) = fs::read_to_string(root.join(name)) {
            let (cut, _) = tokens::trim_to_tokens(&text.lines().take(30).collect::<Vec<_>>().join("\n"), 350);
            let cut = cut.trim().to_string();
            if !cut.is_empty() {
                return Some(cut);
            }
        }
    }
    None
}

fn file_list(changes: &[(String, u32, u32)], initial: bool, max: usize) -> (String, Vec<String>) {
    let (noise, real): (Vec<_>, Vec<_>) = changes.iter().partition(|(p, _, _)| is_noise(p));
    let mut s = String::new();
    for (p, a, d) in real.iter().take(max) {
        s.push_str(&format!("- {p} ({})\n", counts(*a, *d, initial)));
    }
    if real.len() > max {
        s.push_str(&format!("- ... and {} more files\n", real.len() - max));
    }
    let left_out: Vec<String> = noise.iter().map(|(p, a, d)| format!("{p} ({})", counts(*a, *d, initial))).collect();
    (s, left_out)
}

/// Build the user message for the model. `budget_tokens` is what the whole message may cost.
pub fn prepare(root: &Path, project: &str, changes: &[(String, u32, u32)], diff: &str, initial: bool, budget_tokens: u32, recent: &str) -> Prepared {
    let (list, left_out) = file_list(changes, initial, 60);
    let (added, deleted): (u32, u32) = changes.iter().fold((0, 0), |acc, (_, a, d)| (acc.0 + a, acc.1 + d));
    let mut header = String::new();
    if initial {
        header.push_str("This is the FIRST commit of a new repository.\n\n");
        header.push_str(&format!("Project: {project}\n"));
        let kinds = crate::project::ecosystems(root);
        if !kinds.is_empty() {
            header.push_str(&format!("Built with: {}\n", kinds.join(", ")));
        }
        if let Some(d) = manifest_description(root) {
            header.push_str(&format!("Description: {d}\n"));
        }
        header.push_str(&format!("Totals: {} files, +{added} lines\n\nFiles:\n{list}", changes.len()));
    } else {
        header.push_str(&format!("Recent commit subjects (for style):\n{recent}\n\nChanged files ({} files, +{added} -{deleted}):\n{list}", changes.len()));
    }
    if !left_out.is_empty() {
        header.push_str(&format!("\nGenerated files (contents not shown): {}\n", left_out.join(", ")));
    }
    if initial {
        if let Some(r) = readme_head(root) {
            header.push_str(&format!("\nREADME (start):\n{r}\n"));
        }
    }
    let files = split_diff(diff);
    let room = budget_tokens.saturating_sub(tokens::estimate(&header)).max(200);
    let label = if initial { "\nStart of each file:\n" } else { "\nStaged diff:\n" };
    let b = if files.is_empty() {
        Budgeted { text: String::from("(only generated files changed)\n"), trimmed: 0 }
    } else {
        fair_share(&files, room, if initial { Some(120) } else { None })
    };
    Prepared { user: format!("{header}{label}{}", b.text), trimmed: b.trimmed, left_out }
}

/// Small models sometimes answer with JSON, a copy of the diff or prose instead of a message.
pub fn looks_malformed(msg: &str) -> bool {
    let t = msg.trim();
    let first = t.lines().next().unwrap_or("").trim();
    t.is_empty()
        || first.starts_with('{')
        || first.starts_with('[')
        || first.starts_with("diff ")
        || first.starts_with("@@")
        || first.starts_with("+++")
        || first.starts_with("---")
        || first.starts_with('+')
        || t.contains("\"diff\":")
        || first.chars().count() > 120
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, lines: usize) -> (String, String) {
        let mut t = format!("diff --git a/{path} b/{path}\nnew file mode 100644\nindex 000..111\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{lines} @@\n");
        for i in 0..lines {
            t.push_str(&format!("+let value_{i} = compute({i});\n"));
        }
        (path.to_string(), t)
    }

    #[test]
    fn lockfiles_and_generated_files_are_noise() {
        for p in ["Cargo.lock", "sub/package-lock.json", "a/b/yarn.lock", "go.sum", "app.min.js", "logo.svg", "x.js.map"] {
            assert!(is_noise(p), "{p}");
        }
        for p in ["src/main.rs", "Cargo.toml", "package.json", "locks.rs"] {
            assert!(!is_noise(p), "{p}");
        }
    }

    #[test]
    fn the_diff_is_split_per_file_without_index_lines() {
        let a = file("a.rs", 2);
        let b = file("dir/b.rs", 1);
        let parts = split_diff(&format!("{}{}", a.1, b.1));
        assert_eq!(parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["a.rs", "dir/b.rs"]);
        assert!(!parts[0].1.contains("index 000"));
        assert!(parts[0].1.contains("+let value_1"));
    }

    #[test]
    fn a_huge_file_no_longer_pushes_every_other_file_out() {
        let files = vec![file("a_big.rs", 4000), file("small1.rs", 5), file("small2.rs", 5), file("z_big.rs", 4000)];
        let b = fair_share(&files, 1500, None);
        assert!(b.text.contains("small1.rs") && b.text.contains("small2.rs"));
        let small = b.text.split("diff --git").find(|seg| seg.contains("small1.rs")).unwrap();
        assert!(small.contains("compute(4);") && !small.contains("not shown"), "small files are kept whole: {small}");
        assert!(b.text.contains("a_big.rs") && b.text.contains("z_big.rs"), "both big files get a share");
        assert!(b.text.contains("more lines of a_big.rs not shown"));
        assert_eq!(b.trimmed, 2);
        assert!(tokens::estimate(&b.text) <= 1600, "{}", tokens::estimate(&b.text));
    }

    #[test]
    fn with_no_room_files_shrink_to_stubs_but_stay_listed() {
        let files: Vec<_> = (0..30).map(|i| file(&format!("f{i}.rs"), 200)).collect();
        let b = fair_share(&files, 300, None);
        for i in 0..30 {
            assert!(b.text.contains(&format!("f{i}.rs")), "f{i}.rs missing");
        }
        assert!(b.text.contains("no room to show it"));
    }

    #[test]
    fn a_line_cap_keeps_wide_coverage_on_big_budgets() {
        let b = fair_share(&[file("a.rs", 500)], 100_000, Some(50));
        assert!(b.text.contains("456 more lines of a.rs not shown"), "{}", b.text.lines().last().unwrap());
        assert!(!b.text.contains("value_60"));
    }

    #[test]
    fn the_first_commit_prompt_describes_the_project_not_just_a_diff() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.1.0\"\ndescription = \"A demo tool\"\n").unwrap();
        fs::write(dir.path().join("README.md"), "# demo\n\nDoes demo things.\n").unwrap();
        let changes = vec![("Cargo.lock".to_string(), 900, 0), ("Cargo.toml".to_string(), 4, 0), ("src/main.rs".to_string(), 20, 0), ("README.md".to_string(), 3, 0)];
        let diff = format!("{}{}", file("Cargo.toml", 4).1, file("src/main.rs", 20).1);
        let p = prepare(dir.path(), "demo", &changes, &diff, true, 3000, "");
        assert!(p.user.starts_with("This is the FIRST commit of a new repository."));
        assert!(p.user.contains("Project: demo") && p.user.contains("Description: A demo tool"));
        assert!(p.user.contains("- src/main.rs (+20)") && p.user.contains("Does demo things."));
        assert!(p.user.contains("Generated files (contents not shown): Cargo.lock (+900)"));
        assert!(!p.user.contains("Cargo.lock\n+") && p.left_out.len() == 1);
    }

    #[test]
    fn manifests_without_a_description_or_package_do_not_panic() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"x\"\nversion = \"0.1.0\"\n").unwrap();
        assert_eq!(manifest_description(dir.path()), None);
        fs::write(dir.path().join("Cargo.toml"), "[workspace]\nmembers = [\"a\"]\n").unwrap();
        assert_eq!(manifest_description(dir.path()), None);
        fs::write(dir.path().join("package.json"), "{\"name\":\"x\"}").unwrap();
        assert_eq!(manifest_description(dir.path()), None);
        fs::write(dir.path().join("package.json"), "{\"description\":\" Hi \"}").unwrap();
        assert_eq!(manifest_description(dir.path()).as_deref(), Some("Hi"));
        fs::write(dir.path().join("pyproject.toml"), "[project]\nname=\"x\"\ndescription=\"Py\"\n").unwrap();
        fs::remove_file(dir.path().join("package.json")).unwrap();
        fs::write(dir.path().join("Cargo.toml"), "not toml at all [[[").unwrap();
        assert_eq!(manifest_description(dir.path()).as_deref(), Some("Py"));
    }

    #[test]
    fn a_normal_commit_prompt_lists_files_and_keeps_recent_subjects() {
        let dir = tempfile::tempdir().unwrap();
        let changes = vec![("src/a.rs".to_string(), 2, 1)];
        let p = prepare(dir.path(), "x", &changes, &file("src/a.rs", 2).1, false, 3000, "feat: earlier");
        assert!(p.user.contains("Recent commit subjects (for style):\nfeat: earlier"));
        assert!(p.user.contains("- src/a.rs (+2 -1)") && p.user.contains("Staged diff:"));
    }

    #[test]
    fn only_generated_files_still_gives_the_model_something_to_say() {
        let dir = tempfile::tempdir().unwrap();
        let changes = vec![("Cargo.lock".to_string(), 12, 3)];
        let p = prepare(dir.path(), "x", &changes, "", false, 3000, "");
        assert!(p.user.contains("only generated files changed") && p.user.contains("Cargo.lock (+12 -3)"));
    }

    #[test]
    fn json_diffs_and_prose_are_recognised_as_not_a_commit_message() {
        assert!(looks_malformed("{\n  \"diff\": \"diff --git a/x\"\n}"));
        assert!(looks_malformed("diff --git a/x b/x"));
        assert!(looks_malformed("+ added a line"));
        assert!(looks_malformed("   "));
        assert!(looks_malformed(&"word ".repeat(40)));
        assert!(!looks_malformed("feat: initial commit of a thing\n\n- cli: parses args\n- core: does work"));
        assert!(!looks_malformed("fix(ui): stop the popup flickering"));
    }
}
