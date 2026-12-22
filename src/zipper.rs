//! Doc: docs/modules/zipper.md
use anyhow::{Context, Result};
use ignore::WalkBuilder;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const EXCLUDED_DIRS: &[&str] = &[
    "node_modules", "target", ".venv", "venv", "__pycache__", ".git", ".pil", "dist", ".idea", ".vs",
];

pub fn is_excluded(name: &str) -> bool {
    EXCLUDED_DIRS.contains(&name) || name == ".env" || name.starts_with(".env.")
}

pub fn collect(root: &Path, out_file: &Path) -> Vec<PathBuf> {
    let out_file = out_file.to_path_buf();
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(true)
        .require_git(false)
        .filter_entry(move |e| {
            let name = e.file_name().to_string_lossy();
            e.path() != out_file && !is_excluded(&name)
        })
        .build();
    let mut files: Vec<PathBuf> = walker
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .map(|e| e.into_path())
        .collect();
    files.sort();
    files
}

/// Keep the executable bit (and the rest of the permissions) of a file on Unix, so scripts in a release zip
/// still run after unzipping on Linux and macOS.
#[cfg(unix)]
fn file_options(opts: SimpleFileOptions, path: &Path) -> SimpleFileOptions {
    use std::os::unix::fs::PermissionsExt;
    match fs::metadata(path) {
        Ok(m) => opts.unix_permissions(m.permissions().mode() & 0o777),
        Err(_) => opts,
    }
}

#[cfg(not(unix))]
fn file_options(opts: SimpleFileOptions, _path: &Path) -> SimpleFileOptions {
    opts
}

pub fn build(root: &Path, out_file: &Path, top_dir: &str) -> Result<usize> {
    if let Some(parent) = out_file.parent() {
        fs::create_dir_all(parent)?;
    }
    let files = collect(root, out_file);
    let file = File::create(out_file).with_context(|| format!("creating {}", out_file.display()))?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for path in &files {
        let rel = path.strip_prefix(root).unwrap_or(path);
        let name = format!(
            "{top_dir}/{}",
            rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
        );
        zip.start_file(name, file_options(opts, path))?;
        let mut f = File::open(path).with_context(|| format!("reading {}", path.display()))?;
        io::copy(&mut f, &mut zip)?;
    }
    zip.finish()?.flush()?;
    Ok(files.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn exclusion_rules() {
        for n in ["node_modules", "target", ".venv", ".git", ".env", ".env.local", "dist", ".pil"] {
            assert!(is_excluded(n), "{n}");
        }
        for n in ["src", ".gitignore", ".github", "environment.md", ".envrc.md"] {
            assert!(!is_excluded(n), "{n}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn executable_files_stay_executable_inside_the_zip() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        fs::write(r.join("run.sh"), "#!/bin/sh\necho hi\n").unwrap();
        fs::set_permissions(r.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(r.join("notes.txt"), "x").unwrap();
        fs::set_permissions(r.join("notes.txt"), fs::Permissions::from_mode(0o644)).unwrap();
        let out = r.join("dist/p.zip");
        build(r, &out, "p").unwrap();
        let mut zip = zip::ZipArchive::new(File::open(&out).unwrap()).unwrap();
        assert_eq!(zip.by_name("p/run.sh").unwrap().unix_mode().unwrap() & 0o777, 0o755);
        assert_eq!(zip.by_name("p/notes.txt").unwrap().unix_mode().unwrap() & 0o777, 0o644);
    }

    #[test]
    fn zip_honours_gitignore_and_hard_excludes() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        fs::create_dir_all(r.join("src")).unwrap();
        fs::create_dir_all(r.join("node_modules/x")).unwrap();
        fs::create_dir_all(r.join("secret_out")).unwrap();
        fs::write(r.join("src/main.rs"), "fn main(){}").unwrap();
        fs::write(r.join("node_modules/x/i.js"), "x").unwrap();
        fs::write(r.join(".env"), "KEY=1").unwrap();
        fs::write(r.join(".gitignore"), "secret_out/\n").unwrap();
        fs::write(r.join("secret_out/a.txt"), "x").unwrap();
        let out = r.join("dist/app-v0.1.0.zip");
        let n = build(r, &out, "app-v0.1.0").unwrap();
        let mut zip = zip::ZipArchive::new(File::open(&out).unwrap()).unwrap();
        let names: Vec<String> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().to_string()).collect();
        assert_eq!(n, names.len());
        assert!(names.contains(&"app-v0.1.0/src/main.rs".to_string()));
        assert!(names.contains(&"app-v0.1.0/.gitignore".to_string()));
        assert!(!names.iter().any(|n| n.contains("node_modules") || n.contains(".env") || n.contains("secret_out") || n.contains("dist/")));
        let mut s = String::new();
        zip.by_name("app-v0.1.0/src/main.rs").unwrap().read_to_string(&mut s).unwrap();
        assert_eq!(s, "fn main(){}");
    }
}
