//! Doc: docs/modules/changelog.md
use crate::conventional::{Kind, Parsed};
use crate::git::RawCommit;
use anyhow::Result;
use std::fs;
use std::path::Path;

pub fn render_section(version: &str, date: &str, commits: &[(RawCommit, Parsed)], small: bool) -> String {
    let mut out = format!("## [{version}] - {date}\n\n");
    let groups: [(&str, Box<dyn Fn(&Parsed) -> bool>); 4] = [
        ("Breaking changes", Box::new(|p| p.breaking)),
        ("Features", Box::new(|p| !p.breaking && p.kind == Kind::Feat)),
        ("Fixes", Box::new(|p| !p.breaking && matches!(p.kind, Kind::Fix | Kind::Perf))),
        ("Other", Box::new(|p| !p.breaking && !matches!(p.kind, Kind::Feat | Kind::Fix | Kind::Perf))),
    ];
    let mut wrote = false;
    for (title, pick) in &groups {
        let items: Vec<&(RawCommit, Parsed)> = commits.iter().filter(|(_, p)| pick(p)).collect();
        if items.is_empty() {
            continue;
        }
        wrote = true;
        out.push_str(&format!("### {title}\n\n"));
        for (raw, p) in items {
            let scope = p.scope.as_ref().map(|s| format!("**{s}:** ")).unwrap_or_default();
            let short = &raw.hash[..raw.hash.len().min(7)];
            out.push_str(&format!("- {scope}{} ({short})\n", p.description));
        }
        out.push('\n');
    }
    if !wrote {
        out.push_str(if small { "- Small change.\n\n" } else { "- No commits since the last release.\n\n" });
    }
    out
}

pub fn prepend(path: &Path, section: &str) -> Result<()> {
    let existing = fs::read_to_string(path).unwrap_or_default();
    let header = "# Changelog\n\n";
    let body = existing.strip_prefix(header).unwrap_or(&existing);
    let body = if existing.starts_with("# Changelog") && !existing.starts_with(header) {
        existing.splitn(2, '\n').nth(1).unwrap_or("").trim_start_matches('\n')
    } else {
        body
    };
    fs::write(path, format!("{header}{section}{body}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conventional::parse;

    fn pair(subject: &str) -> (RawCommit, Parsed) {
        (RawCommit { hash: "abcdef123456".into(), subject: subject.into(), body: String::new() }, parse(subject, ""))
    }

    #[test]
    fn groups_commits_by_kind() {
        let s = render_section("0.2.0", "2026-12-19", &[pair("feat(ui): popup"), pair("fix: crash"), pair("chore: tidy")], false);
        assert!(s.starts_with("## [0.2.0] - 2026-12-19"));
        assert!(s.contains("### Features\n\n- **ui:** popup (abcdef1)"));
        assert!(s.contains("### Fixes\n\n- crash (abcdef1)"));
        assert!(s.contains("### Other\n\n- tidy (abcdef1)"));
    }

    #[test]
    fn empty_small_release_still_says_something() {
        assert!(render_section("0.1.1", "d", &[], true).contains("Small change"));
    }

    #[test]
    fn prepend_keeps_one_header_and_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("CHANGELOG.md");
        prepend(&p, "## [0.1.0]\n\n- a\n\n").unwrap();
        prepend(&p, "## [0.1.1]\n\n- b\n\n").unwrap();
        let t = fs::read_to_string(&p).unwrap();
        assert_eq!(t.matches("# Changelog").count(), 1);
        assert!(t.find("0.1.1").unwrap() < t.find("0.1.0").unwrap());
    }
}
