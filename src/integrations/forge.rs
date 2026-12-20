//! Doc: docs/modules/integration-forge.md
use super::{available, run_visible};
use anyhow::{bail, Result};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forge {
    GitHub,
    GitLab,
}

impl Forge {
    pub fn label(self) -> &'static str {
        match self {
            Forge::GitHub => "GitHub",
            Forge::GitLab => "GitLab",
        }
    }

    pub fn cli(self) -> &'static str {
        match self {
            Forge::GitHub => "gh",
            Forge::GitLab => "glab",
        }
    }
}

pub fn detect(remote_url: &str) -> Option<Forge> {
    let u = remote_url.to_lowercase();
    if u.contains("github.com") {
        Some(Forge::GitHub)
    } else if u.contains("gitlab") {
        Some(Forge::GitLab)
    } else {
        None
    }
}

pub fn usable(remote_url: Option<&str>, github: bool, gitlab: bool) -> Option<Forge> {
    let forge = detect(remote_url?)?;
    let enabled = match forge {
        Forge::GitHub => github,
        Forge::GitLab => gitlab,
    };
    (enabled && available(forge.cli())).then_some(forge)
}

pub fn release(forge: Forge, root: &Path, tag: &str, notes_file: &Path, asset: Option<&Path>) -> Result<()> {
    let notes = notes_file.to_string_lossy().to_string();
    let asset_s = asset.map(|a| a.to_string_lossy().to_string());
    match forge {
        Forge::GitHub => {
            let mut args = vec!["release", "create", tag, "--title", tag, "--notes-file", notes.as_str()];
            if let Some(a) = &asset_s {
                args.push(a.as_str());
            }
            run_visible("gh", &args, root)
        }
        Forge::GitLab => {
            let mut args = vec!["release", "create", tag, "--name", tag, "--notes-file", notes.as_str()];
            if let Some(a) = &asset_s {
                args.push(a.as_str());
            }
            run_visible("glab", &args, root)
        }
    }
}

pub fn push_tag(root: &Path, tag: &str) -> Result<()> {
    if crate::git::remote_url(root).is_none() {
        bail!("no 'origin' remote to push the tag to");
    }
    run_visible("git", &["push", "origin", tag], root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_forges_from_remote_urls() {
        assert_eq!(detect("https://github.com/jaunchun/Codezy.git"), Some(Forge::GitHub));
        assert_eq!(detect("git@gitlab.com:me/x.git"), Some(Forge::GitLab));
        assert_eq!(detect("git@gitlab.example.org:me/x.git"), Some(Forge::GitLab));
        assert_eq!(detect("ssh://nas/x.git"), None);
    }
}
