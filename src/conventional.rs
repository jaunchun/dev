//! Doc: docs/modules/conventional.md
use crate::bump::Bump;
use crate::git::RawCommit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Feat,
    Fix,
    Perf,
    Refactor,
    Docs,
    Style,
    Test,
    Build,
    Ci,
    Chore,
    Revert,
    Other,
}

#[derive(Debug, Clone)]
pub struct Parsed {
    pub kind: Kind,
    pub scope: Option<String>,
    pub breaking: bool,
    pub description: String,
}

fn kind_of(word: &str) -> Option<Kind> {
    Some(match word {
        "feat" => Kind::Feat,
        "fix" => Kind::Fix,
        "perf" => Kind::Perf,
        "refactor" => Kind::Refactor,
        "docs" => Kind::Docs,
        "style" => Kind::Style,
        "test" | "tests" => Kind::Test,
        "build" => Kind::Build,
        "ci" => Kind::Ci,
        "chore" => Kind::Chore,
        "revert" => Kind::Revert,
        _ => return None,
    })
}

pub fn parse(subject: &str, body: &str) -> Parsed {
    let breaking_footer = body
        .lines()
        .any(|l| l.starts_with("BREAKING CHANGE:") || l.starts_with("BREAKING-CHANGE:"));
    if let Some((head, desc)) = subject.split_once(':') {
        let mut head = head.trim();
        let bang = head.ends_with('!');
        if bang {
            head = &head[..head.len() - 1];
        }
        let (word, scope) = match head.split_once('(') {
            Some((w, rest)) if rest.ends_with(')') => (w, Some(rest[..rest.len() - 1].to_string())),
            _ => (head, None),
        };
        if let Some(kind) = kind_of(&word.to_lowercase()) {
            return Parsed { kind, scope, breaking: bang || breaking_footer, description: desc.trim().to_string() };
        }
    }
    Parsed { kind: Kind::Other, scope: None, breaking: breaking_footer, description: subject.trim().to_string() }
}

pub fn parse_all(commits: &[RawCommit]) -> Vec<Parsed> {
    commits.iter().map(|c| parse(&c.subject, &c.body)).collect()
}

pub fn recommend(parsed: &[Parsed]) -> Option<Bump> {
    if parsed.is_empty() {
        return None;
    }
    if parsed.iter().any(|p| p.breaking) {
        return Some(Bump::Major);
    }
    if parsed.iter().any(|p| p.kind == Kind::Feat) {
        return Some(Bump::Minor);
    }
    Some(Bump::Patch)
}

pub fn recommendation_reason(parsed: &[Parsed]) -> String {
    let feats = parsed.iter().filter(|p| p.kind == Kind::Feat).count();
    let fixes = parsed.iter().filter(|p| p.kind == Kind::Fix).count();
    let breaking = parsed.iter().filter(|p| p.breaking).count();
    let mut parts = Vec::new();
    if breaking > 0 {
        parts.push(format!("{breaking} breaking"));
    }
    if feats > 0 {
        parts.push(format!("{feats} feat"));
    }
    if fixes > 0 {
        parts.push(format!("{fixes} fix"));
    }
    if parts.is_empty() {
        parts.push(format!("{} commit{}", parsed.len(), if parsed.len() == 1 { "" } else { "s" }));
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_types_scopes_and_bang() {
        let p = parse("feat(ui): add popup", "");
        assert_eq!((p.kind, p.scope.as_deref(), p.breaking), (Kind::Feat, Some("ui"), false));
        assert_eq!(p.description, "add popup");
        assert!(parse("fix!: drop old flag", "").breaking);
    }

    #[test]
    fn breaking_footer_counts() {
        assert!(parse("refactor: x", "text\n\nBREAKING CHANGE: api moved").breaking);
    }

    #[test]
    fn non_conventional_subjects_are_other() {
        let p = parse("Merge branch 'main'", "");
        assert_eq!(p.kind, Kind::Other);
        assert_eq!(p.description, "Merge branch 'main'");
        assert_eq!(parse("note: something", "").kind, Kind::Other);
    }

    #[test]
    fn recommendation_follows_the_spec() {
        let c = |s: &str| parse(s, "");
        assert_eq!(recommend(&[]), None);
        assert_eq!(recommend(&[c("chore: x"), c("fix: y")]), Some(Bump::Patch));
        assert_eq!(recommend(&[c("fix: y"), c("feat: z")]), Some(Bump::Minor));
        assert_eq!(recommend(&[c("feat: z"), c("feat!: big")]), Some(Bump::Major));
    }

    #[test]
    fn reason_text_is_short_and_countable() {
        let c = |s: &str| parse(s, "");
        assert_eq!(recommendation_reason(&[c("feat: a"), c("feat: b"), c("fix: c")]), "2 feat, 1 fix");
    }
}
