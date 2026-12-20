use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, ext, out);
        } else if p.extension().map_or(false, |x| x == ext) {
            out.push(p);
        }
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn every_doc_pointer_in_the_source_exists() {
    let mut files = Vec::new();
    walk(&root().join("src"), "rs", &mut files);
    let mut missing = Vec::new();
    let mut count = 0;
    for f in files {
        let text = fs::read_to_string(&f).unwrap();
        for line in text.lines().take(3) {
            if let Some(path) = line.strip_prefix("//! Doc: ") {
                count += 1;
                if !root().join(path.trim()).exists() {
                    missing.push(format!("{} -> {}", f.display(), path));
                }
            }
        }
    }
    assert!(count > 30, "expected a Doc pointer in most source files, found {count}");
    assert!(missing.is_empty(), "dangling doc pointers:\n{}", missing.join("\n"));
}

#[test]
fn every_wikilink_in_the_docs_resolves_to_exactly_one_note() {
    let mut files = Vec::new();
    walk(&root().join("docs"), "md", &mut files);
    let mut stems: HashMap<String, usize> = HashMap::new();
    for f in &files {
        *stems.entry(f.file_stem().unwrap().to_string_lossy().to_string()).or_default() += 1;
    }
    let dupes: Vec<_> = stems.iter().filter(|(_, n)| **n > 1).map(|(s, _)| s.clone()).collect();
    assert!(dupes.is_empty(), "note names must be unique, duplicated: {dupes:?}");
    let mut broken = BTreeSet::new();
    for f in &files {
        let text = fs::read_to_string(f).unwrap();
        let mut rest = text.as_str();
        while let Some(i) = rest.find("[[") {
            let after = &rest[i + 2..];
            let Some(j) = after.find("]]") else { break };
            let target = after[..j].split('|').next().unwrap().split('#').next().unwrap().trim();
            if !target.is_empty() && !stems.contains_key(target) {
                broken.insert(format!("{} -> [[{target}]]", f.strip_prefix(root()).unwrap().display()));
            }
            rest = &after[j + 2..];
        }
    }
    assert!(broken.is_empty(), "broken wikilinks:\n{}", broken.into_iter().collect::<Vec<_>>().join("\n"));
}

#[test]
fn every_command_has_a_note_and_a_start_here() {
    for cmd in ["ship", "commit", "open", "status", "todo", "log", "new", "model", "provider", "key", "theme", "doctor", "config"] {
        assert!(root().join(format!("docs/commands/dev {cmd}.md")).exists(), "missing docs/commands/dev {cmd}.md");
    }
    for f in ["docs/START-HERE.md", "docs/NEXT-PHASE.md", "docs/_Index.md", "README.md", "CHANGELOG.md", "VERSION"] {
        assert!(root().join(f).exists(), "missing {f}");
    }
}
