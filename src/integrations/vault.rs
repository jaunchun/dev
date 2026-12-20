//! Doc: docs/modules/integration-vault.md
use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

pub const START: &str = "<!-- dev:log:start -->";
pub const END: &str = "<!-- dev:log:end -->";

pub fn daily_note(vault: &Path, format: &str, date: &chrono::NaiveDate) -> PathBuf {
    vault.join(format!("{}.md", date.format(format)))
}

pub fn upsert_section(existing: &str, body: &str) -> String {
    let block = format!("{START}\n## dev log\n\n{body}\n{END}");
    match (existing.find(START), existing.find(END)) {
        (Some(s), Some(e)) if e > s => {
            let after = &existing[e + END.len()..];
            format!("{}{}{}", &existing[..s], block, after)
        }
        _ => {
            if existing.trim().is_empty() {
                format!("{block}\n")
            } else {
                format!("{}\n\n{block}\n", existing.trim_end())
            }
        }
    }
}

pub fn write(path: &Path, body: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let existing = fs::read_to_string(path).unwrap_or_default();
    fs::write(path, upsert_section(&existing, body))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_when_missing_and_replaces_in_place_when_present() {
        let first = upsert_section("# 2026-12-19\n\nnotes", "- a");
        assert!(first.starts_with("# 2026-12-19\n\nnotes\n\n<!-- dev:log:start -->"));
        let second = upsert_section(&first, "- b");
        assert_eq!(second.matches(START).count(), 1);
        assert!(second.contains("- b") && !second.contains("- a"));
        assert!(second.starts_with("# 2026-12-19"));
    }

    #[test]
    fn text_after_the_block_survives() {
        let doc = format!("top\n{START}\nold\n{END}\n\n## my own section\nkeep");
        let out = upsert_section(&doc, "new");
        assert!(out.ends_with("## my own section\nkeep"));
        assert!(out.contains("new") && !out.contains("old"));
    }

    #[test]
    fn note_path_uses_the_configured_format() {
        let d = chrono::NaiveDate::from_ymd_opt(2026, 12, 19).unwrap();
        assert_eq!(daily_note(Path::new("/v"), "%Y-%m-%d", &d), PathBuf::from("/v/2026-12-19.md"));
    }
}
