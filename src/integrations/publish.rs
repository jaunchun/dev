//! Doc: docs/modules/integration-publish.md
//!
//! Plans (and runs) the commands behind `dev ship`'s test and publish steps. Planning is pure: it looks at the
//! files in the project and at which programs exist, and returns the commands it would run.
use super::{available, capture, run_visible};
use anyhow::Result;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub label: String,
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

impl Step {
    fn new(label: &str, program: &str, args: &[&str], cwd: &Path) -> Step {
        Step { label: label.to_string(), program: program.to_string(), args: args.iter().map(|s| s.to_string()).collect(), cwd: cwd.to_path_buf() }
    }

    /// The command as you would type it.
    pub fn display(&self) -> String {
        format!("{} {}", self.program, self.args.join(" ")).trim().to_string()
    }

    pub fn run(&self) -> Result<()> {
        let args: Vec<&str> = self.args.iter().map(String::as_str).collect();
        run_visible(&self.program, &args, &self.cwd)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eco {
    Cargo,
    Npm,
    Pypi,
}

impl Eco {
    pub const ALL: [Eco; 3] = [Eco::Cargo, Eco::Npm, Eco::Pypi];

    pub fn label(self) -> &'static str {
        match self {
            Eco::Cargo => "crates.io",
            Eco::Npm => "npm",
            Eco::Pypi => "PyPI",
        }
    }

    pub fn manifest(self) -> &'static str {
        match self {
            Eco::Cargo => "Cargo.toml",
            Eco::Npm => "package.json",
            Eco::Pypi => "pyproject.toml",
        }
    }
}

/// `python3` or `python`, whichever exists (Windows installs usually only have `python`).
pub fn python_program(has: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    let order = if cfg!(windows) { ["python", "python3"] } else { ["python3", "python"] };
    order.into_iter().find(|p| has(p))
}

fn read(root: &Path, file: &str) -> Option<String> {
    std::fs::read_to_string(root.join(file)).ok()
}

/// The commands that run the project's own tests. Empty when nothing is detected.
pub fn test_steps(root: &Path, has: &dyn Fn(&str) -> bool) -> Vec<Step> {
    let mut out = Vec::new();
    if root.join("Cargo.toml").exists() && has("cargo") {
        out.push(Step::new("cargo tests", "cargo", &["test"], root));
    }
    if let Some(text) = read(root, "package.json") {
        let script = serde_json::from_str::<serde_json::Value>(&text).ok().and_then(|v| v["scripts"]["test"].as_str().map(str::to_string));
        if let Some(s) = script {
            if !s.contains("no test specified") && has("npm") {
                out.push(Step::new("npm tests", "npm", &["test"], root));
            }
        }
    }
    if let Some(py) = python_program(has) {
        let has_dir = root.join("tests").is_dir() || root.join("test").is_dir();
        let configured = read(root, "pyproject.toml").map_or(false, |t| t.contains("[tool.pytest")) || root.join("pytest.ini").exists();
        if root.join("pyproject.toml").exists() && (has_dir || configured) {
            out.push(Step::new("pytest", py, &["-m", "pytest"], root));
        }
    }
    out
}

/// Why this ecosystem cannot be published right now, or `None` when it can.
/// `py_modules_ok` says whether `build` and `twine` can be imported (only asked for PyPI).
pub fn publish_blocker(root: &Path, eco: Eco, has: &dyn Fn(&str) -> bool, py_modules_ok: bool) -> Option<String> {
    let text = read(root, eco.manifest())?;
    match eco {
        Eco::Cargo => {
            let v: toml::Value = match text.parse() {
                Ok(v) => v,
                Err(e) => return Some(format!("Cargo.toml does not parse: {e}")),
            };
            if v.get("package").is_none() {
                return Some("Cargo.toml has no [package] (a workspace root); publish its crates one by one".into());
            }
            let publish = v["package"].get("publish");
            if publish.and_then(|p| p.as_bool()) == Some(false) || publish.and_then(|p| p.as_array()).map_or(false, |a| a.is_empty()) {
                return Some("Cargo.toml says publish = false".into());
            }
            (!has("cargo")).then(|| "cargo is not installed".into())
        }
        Eco::Npm => {
            let v: serde_json::Value = match serde_json::from_str(&text) {
                Ok(v) => v,
                Err(e) => return Some(format!("package.json does not parse: {e}")),
            };
            if v["private"].as_bool() == Some(true) {
                return Some("package.json says \"private\": true".into());
            }
            (!has("npm")).then(|| "npm is not installed".into())
        }
        Eco::Pypi => {
            if python_program(has).is_none() {
                return Some("python is not installed".into());
            }
            if !text.contains("[project]") && !text.contains("[tool.poetry]") {
                return Some("pyproject.toml has no [project] table".into());
            }
            (!py_modules_ok).then(|| "needs the build and twine packages (pip install build twine)".into())
        }
    }
}

/// Which ecosystems have a manifest here, each with the reason it cannot be published (if any).
pub fn detect(root: &Path) -> Vec<(Eco, Option<String>)> {
    Eco::ALL
        .into_iter()
        .filter(|e| root.join(e.manifest()).exists())
        .map(|e| {
            let modules_ok = e != Eco::Pypi || python_program(&available).map_or(false, |py| capture(py, &["-c", "import build, twine"], root).is_ok());
            (e, publish_blocker(root, e, &available, modules_ok))
        })
        .collect()
}

/// The commands that publish. With `dry` they use each tool's own rehearsal mode and upload nothing.
/// PyPI artifacts are built into `<out_dir>/pypi` so they never collide with the release zip.
pub fn publish_plan(root: &Path, eco: Eco, dry: bool, out_dir: &Path, has: &dyn Fn(&str) -> bool) -> Vec<Step> {
    match eco {
        Eco::Cargo => {
            let mut args = vec!["publish"];
            if dry {
                args.push("--dry-run");
            }
            vec![Step::new("cargo publish", "cargo", &args, root)]
        }
        Eco::Npm => {
            let mut args = vec!["publish"];
            if dry {
                args.push("--dry-run");
            }
            vec![Step::new("npm publish", "npm", &args, root)]
        }
        Eco::Pypi => {
            let py = python_program(has).unwrap_or("python");
            let dir = out_dir.join("pypi");
            let dir_s = dir.to_string_lossy().to_string();
            let files = dir.join("*").to_string_lossy().to_string();
            let mut steps = vec![Step::new("build the Python package", py, &["-m", "build", "--outdir", &dir_s], root)];
            if dry {
                steps.push(Step::new("twine check", py, &["-m", "twine", "check", &files], root));
            } else {
                steps.push(Step::new("twine upload", py, &["-m", "twine", "upload", &files], root));
            }
            steps
        }
    }
}

/// Start PyPI builds from an empty folder so an old artifact is never uploaded again.
pub fn clean_pypi_dir(out_dir: &Path) -> Result<()> {
    let dir = out_dir.join("pypi");
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    std::fs::create_dir_all(&dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn all(_: &str) -> bool {
        true
    }
    fn none(_: &str) -> bool {
        false
    }

    #[test]
    fn tests_are_detected_per_ecosystem() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        assert!(test_steps(r, &all).is_empty());
        fs::write(r.join("Cargo.toml"), "[package]\nname=\"a\"\nversion=\"0.1.0\"\n").unwrap();
        fs::write(r.join("package.json"), r#"{"scripts":{"test":"jest"}}"#).unwrap();
        fs::write(r.join("pyproject.toml"), "[project]\nname=\"a\"\n").unwrap();
        fs::create_dir(r.join("tests")).unwrap();
        let steps = test_steps(r, &all);
        let shown: Vec<String> = steps.iter().map(Step::display).collect();
        assert_eq!(shown[0], "cargo test");
        assert_eq!(shown[1], "npm test");
        assert!(shown[2].ends_with("-m pytest"), "{shown:?}");
        assert!(test_steps(r, &none).is_empty(), "no tools, no steps");
    }

    #[test]
    fn npms_placeholder_test_script_is_not_a_test() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("package.json"), r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1"}}"#).unwrap();
        assert!(test_steps(d.path(), &all).is_empty());
    }

    #[test]
    fn python_without_tests_gets_no_pytest_step() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("pyproject.toml"), "[project]\nname=\"a\"\n").unwrap();
        assert!(test_steps(d.path(), &all).is_empty());
        fs::write(d.path().join("pyproject.toml"), "[project]\nname=\"a\"\n[tool.pytest.ini_options]\n").unwrap();
        assert_eq!(test_steps(d.path(), &all).len(), 1);
    }

    #[test]
    fn publish_blockers_explain_themselves() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        fs::write(r.join("Cargo.toml"), "[package]\nname=\"a\"\nversion=\"0.1.0\"\n").unwrap();
        assert_eq!(publish_blocker(r, Eco::Cargo, &all, true), None);
        assert!(publish_blocker(r, Eco::Cargo, &none, true).unwrap().contains("not installed"));
        fs::write(r.join("Cargo.toml"), "[package]\nname=\"a\"\nversion=\"0.1.0\"\npublish = false\n").unwrap();
        assert!(publish_blocker(r, Eco::Cargo, &all, true).unwrap().contains("publish = false"));
        fs::write(r.join("Cargo.toml"), "[workspace]\nmembers=[\"x\"]\n").unwrap();
        assert!(publish_blocker(r, Eco::Cargo, &all, true).unwrap().contains("workspace"));
        fs::write(r.join("package.json"), r#"{"name":"a","private":true}"#).unwrap();
        assert!(publish_blocker(r, Eco::Npm, &all, true).unwrap().contains("private"));
        fs::write(r.join("package.json"), r#"{"name":"a"}"#).unwrap();
        assert_eq!(publish_blocker(r, Eco::Npm, &all, true), None);
        fs::write(r.join("pyproject.toml"), "[project]\nname=\"a\"\n").unwrap();
        assert!(publish_blocker(r, Eco::Pypi, &all, false).unwrap().contains("twine"));
        assert_eq!(publish_blocker(r, Eco::Pypi, &all, true), None);
        assert_eq!(publish_blocker(r, Eco::Npm, &all, true), None);
        assert_eq!(publish_blocker(d.path().join("nothing").as_path(), Eco::Npm, &all, true), None, "no manifest is not a blocker, it is simply absent");
    }

    #[test]
    fn dry_runs_use_each_tools_own_rehearsal_mode() {
        let r = Path::new("/p");
        let out = Path::new("/p/dist");
        assert_eq!(publish_plan(r, Eco::Cargo, true, out, &all)[0].display(), "cargo publish --dry-run");
        assert_eq!(publish_plan(r, Eco::Cargo, false, out, &all)[0].display(), "cargo publish");
        assert_eq!(publish_plan(r, Eco::Npm, true, out, &all)[0].display(), "npm publish --dry-run");
        let dry = publish_plan(r, Eco::Pypi, true, out, &all);
        assert!(dry[0].display().contains("-m build --outdir") && dry[0].display().contains("pypi"));
        assert!(dry[1].display().contains("twine check") && !dry.iter().any(|s| s.display().contains("upload")));
        let real = publish_plan(r, Eco::Pypi, false, out, &all);
        assert!(real[1].display().contains("twine upload"));
    }

    #[test]
    fn the_pypi_folder_is_emptied_before_a_build() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("pypi")).unwrap();
        fs::write(d.path().join("pypi/old-0.0.1.tar.gz"), "x").unwrap();
        clean_pypi_dir(d.path()).unwrap();
        assert!(d.path().join("pypi").is_dir() && fs::read_dir(d.path().join("pypi")).unwrap().count() == 0);
    }
}
