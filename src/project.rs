//! Doc: docs/modules/project.md
use anyhow::{Context, Result};
use regex::Regex;
use semver::Version;
use std::fs;
use std::path::{Path, PathBuf};

pub const MARKERS: &[&str] = &[".git", ".pil", "VERSION", "Cargo.toml", "package.json", "pyproject.toml"];

pub fn find_root(start: &Path) -> Option<PathBuf> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        if MARKERS.iter().any(|m| d.join(m).exists()) {
            return Some(d.to_path_buf());
        }
        dir = d.parent();
    }
    None
}

pub fn name_of(root: &Path) -> String {
    root.file_name().and_then(|n| n.to_str()).unwrap_or("project").to_string()
}

pub fn has_pil(root: &Path) -> bool {
    root.join(".pil").is_dir()
}

pub fn has_git(root: &Path) -> bool {
    root.join(".git").exists()
}

pub fn ecosystems(root: &Path) -> Vec<&'static str> {
    let mut out = Vec::new();
    for (file, name) in [
        ("Cargo.toml", "cargo"),
        ("package.json", "npm"),
        ("pyproject.toml", "pip"),
        ("Dockerfile", "docker"),
    ] {
        if root.join(file).exists() {
            out.push(name);
        }
    }
    if root.join(".github/workflows").is_dir() {
        out.push("github-actions");
    }
    if root.join(".gitlab-ci.yml").exists() {
        out.push("gitlab-ci");
    }
    out
}

/// Projects inside `projects_dir`: its folders that look like projects, and (one level deeper) the projects inside
/// folders that are only groups, such as `~/code/rust/*` or `~/code/work/*`.
pub fn discover(projects_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    discover_into(projects_dir, 2, &mut out);
    out.sort();
    out
}

fn discover_into(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for p in rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or(".");
        if name.starts_with('.') || matches!(name, "node_modules" | "target" | "venv" | "__pycache__") {
            continue;
        }
        if MARKERS.iter().any(|m| p.join(m).exists()) {
            out.push(p);
        } else if depth > 1 {
            discover_into(&p, depth - 1, out);
        }
    }
}

fn parse_version(text: &str) -> Option<Version> {
    Version::parse(text.trim().trim_start_matches('v')).ok()
}

pub fn read_version(root: &Path) -> Option<(Version, &'static str)> {
    if let Ok(t) = fs::read_to_string(root.join("VERSION")) {
        if let Some(v) = parse_version(&t) {
            return Some((v, "VERSION"));
        }
    }
    if let Ok(t) = fs::read_to_string(root.join("Cargo.toml")) {
        if let Some(v) = t
            .parse::<toml_edit::DocumentMut>()
            .ok()
            .and_then(|d| d["package"]["version"].as_str().and_then(parse_version))
        {
            return Some((v, "Cargo.toml"));
        }
    }
    if let Ok(t) = fs::read_to_string(root.join("package.json")) {
        if let Some(v) = serde_json::from_str::<serde_json::Value>(&t)
            .ok()
            .and_then(|j| j["version"].as_str().and_then(parse_version))
        {
            return Some((v, "package.json"));
        }
    }
    if let Ok(t) = fs::read_to_string(root.join("pyproject.toml")) {
        if let Ok(d) = t.parse::<toml_edit::DocumentMut>() {
            let v = d["project"]["version"].as_str().or_else(|| d["tool"]["poetry"]["version"].as_str());
            if let Some(v) = v.and_then(parse_version) {
                return Some((v, "pyproject.toml"));
            }
        }
    }
    None
}

fn set_str(item: &mut toml_edit::Item, text: &str) {
    let mut new = toml_edit::Value::from(text);
    if let Some(old) = item.as_value() {
        *new.decor_mut() = old.decor().clone();
    }
    *item = toml_edit::Item::Value(new);
}

pub fn write_version(root: &Path, new: &Version) -> Result<Vec<PathBuf>> {
    let mut touched = Vec::new();
    let text = new.to_string();

    let version_file = root.join("VERSION");
    let others_exist = ["Cargo.toml", "package.json", "pyproject.toml"].iter().any(|f| root.join(f).exists());
    if version_file.exists() || !others_exist {
        fs::write(&version_file, format!("{text}\n"))?;
        touched.push(version_file);
    }

    let cargo = root.join("Cargo.toml");
    if cargo.exists() {
        let src = fs::read_to_string(&cargo)?;
        let mut doc = src.parse::<toml_edit::DocumentMut>().with_context(|| "parsing Cargo.toml")?;
        if doc.get("package").and_then(|p| p.get("version")).is_some() {
            set_str(&mut doc["package"]["version"], &text);
            fs::write(&cargo, doc.to_string())?;
            touched.push(cargo);
        }
    }

    let pkg = root.join("package.json");
    if pkg.exists() {
        let src = fs::read_to_string(&pkg)?;
        let re = Regex::new(r#"("version"\s*:\s*")[^"]*(")"#).unwrap();
        if re.is_match(&src) {
            let out = re.replace(&src, format!("${{1}}{text}${{2}}")).to_string();
            fs::write(&pkg, out)?;
            touched.push(pkg);
        }
    }

    let py = root.join("pyproject.toml");
    if py.exists() {
        let src = fs::read_to_string(&py)?;
        let mut doc = src.parse::<toml_edit::DocumentMut>().with_context(|| "parsing pyproject.toml")?;
        let mut changed = false;
        if doc.get("project").and_then(|p| p.get("version")).is_some() {
            set_str(&mut doc["project"]["version"], &text);
            changed = true;
        }
        if doc.get("tool").and_then(|t| t.get("poetry")).and_then(|p| p.get("version")).is_some() {
            set_str(&mut doc["tool"]["poetry"]["version"], &text);
            changed = true;
        }
        if changed {
            fs::write(&py, doc.to_string())?;
            touched.push(py);
        }
    }
    Ok(touched)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn writes_every_version_file_it_finds_and_keeps_formatting() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        fs::write(r.join("VERSION"), "0.1.0\n").unwrap();
        fs::write(r.join("Cargo.toml"), "[package]\nname = \"x\"\nversion = \"0.1.0\" # keep\n").unwrap();
        fs::write(r.join("package.json"), "{\n  \"name\": \"x\",\n  \"version\": \"0.1.0\"\n}\n").unwrap();
        fs::write(r.join("pyproject.toml"), "[project]\nname = \"x\"\nversion = \"0.1.0\"\n").unwrap();
        let touched = write_version(r, &v("0.2.0")).unwrap();
        assert_eq!(touched.len(), 4);
        assert!(fs::read_to_string(r.join("Cargo.toml")).unwrap().contains("version = \"0.2.0\" # keep"));
        assert!(fs::read_to_string(r.join("package.json")).unwrap().contains("\"version\": \"0.2.0\""));
        assert_eq!(read_version(r).unwrap().0, v("0.2.0"));
    }

    #[test]
    fn creates_version_file_only_when_nothing_else_holds_the_version() {
        let d = tempfile::tempdir().unwrap();
        write_version(d.path(), &v("0.1.0")).unwrap();
        assert!(d.path().join("VERSION").exists());
        let d2 = tempfile::tempdir().unwrap();
        fs::write(d2.path().join("Cargo.toml"), "[package]\nname=\"x\"\nversion=\"1.0.0\"\n").unwrap();
        write_version(d2.path(), &v("1.0.1")).unwrap();
        assert!(!d2.path().join("VERSION").exists());
    }

    #[test]
    fn reads_v_prefix_and_priority() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("VERSION"), "v2.0.0").unwrap();
        fs::write(d.path().join("Cargo.toml"), "[package]\nname=\"x\"\nversion=\"1.0.0\"\n").unwrap();
        assert_eq!(read_version(d.path()), Some((v("2.0.0"), "VERSION")));
    }
}
