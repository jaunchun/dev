//! `dev ship` test and publish steps, and `dev ci init`. Fake `cargo`, `npm` and `python3` programs are put
//! first on PATH; they write down how they were called, so nothing is ever really published.
#![cfg(unix)]
use assert_cmd::Command;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command as Std;
use tempfile::TempDir;

fn git(cwd: &Path, args: &[&str]) {
    assert!(Std::new("git").args(args).current_dir(cwd).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").status().unwrap().success());
}

struct Env {
    home: TempDir,
    proj: TempDir,
    shims: TempDir,
}

impl Env {
    fn log(&self) -> String {
        fs::read_to_string(self.shims.path().join("log")).unwrap_or_default()
    }
    fn log_lines(&self) -> Vec<String> {
        self.log().lines().map(str::to_string).collect()
    }
    fn dev(&self) -> Command {
        let mut c = Command::cargo_bin("dev").unwrap();
        let path = format!("{}:{}", self.shims.path().display(), std::env::var("PATH").unwrap());
        c.env("DEV_HOME", self.home.path()).env("NO_COLOR", "1").env("PATH", path).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").env("SHIM_LOG", self.shims.path().join("log")).current_dir(self.proj.path());
        c
    }
    fn root(&self) -> PathBuf {
        self.proj.path().to_path_buf()
    }
}

fn shim(dir: &Path, name: &str, body: &str) {
    let p = dir.join(name);
    fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Every call is logged with the version Cargo.toml says at that moment, the tags that exist and the files in dist/.
const RECORD: &str = r#"echo "$(basename "$0") $* | version=$(grep -m1 '^version' Cargo.toml 2>/dev/null | tr -d ' "') | tags=$(git tag -l | tr '\n' ',') | dist=$(ls dist 2>/dev/null | tr '\n' ',')" >> "$SHIM_LOG""#;

fn env(extra_files: &[(&str, &str)], config: &str) -> Env {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join(".devrc.toml"), config).unwrap();
    let proj = tempfile::tempdir().unwrap();
    let r = proj.path();
    git(r, &["init", "-q", "-b", "main"]);
    fs::create_dir_all(r.join("src")).unwrap();
    fs::write(r.join("Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.1.0\"\ndescription = \"d\"\nlicense = \"MIT\"\n").unwrap();
    fs::write(r.join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(r.join(".gitignore"), "target\ndist\n").unwrap();
    for (f, c) in extra_files {
        if let Some(d) = Path::new(f).parent() {
            fs::create_dir_all(r.join(d)).unwrap();
        }
        fs::write(r.join(f), c).unwrap();
    }
    git(r, &["add", "-A"]);
    git(r, &["commit", "-q", "-m", "chore: init"]);
    git(r, &["tag", "-a", "v0.1.0", "-m", "x"]);
    fs::write(r.join("src/lib.rs"), "pub fn a() {}\n").unwrap();
    git(r, &["add", "-A"]);
    git(r, &["commit", "-q", "-m", "feat: add a"]);
    let shims = tempfile::tempdir().unwrap();
    shim(shims.path(), "cargo", &format!("{RECORD}\n[ \"$1\" = \"test\" ] && [ -n \"$FAIL_TESTS\" ] && exit 1\nexit 0"));
    shim(shims.path(), "npm", &format!("{RECORD}\nexit 0"));
    shim(
        shims.path(),
        "python3",
        &format!("{RECORD}\ncase \"$*\" in\n  \"-c \"*) exit 0;;\n  *\"-m build --outdir \"*) dir=$(echo \"$*\" | sed 's/.*--outdir //'); mkdir -p \"$dir\"; touch \"$dir/demo-0.2.0-py3-none-any.whl\";;\nesac\nexit 0"),
    );
    Env { home, proj, shims }
}

const NO_STEPS: &str = "";

#[test]
fn tests_run_first_before_anything_is_changed() {
    let e = env(&[], NO_STEPS);
    e.dev().args(["ship", "--minor", "--test"]).assert().success();
    let lines = e.log_lines();
    assert!(lines[0].starts_with("cargo test |"), "{lines:?}");
    assert!(lines[0].contains("version=version=0.1.0") && lines[0].contains("tags=v0.1.0,"), "the tests ran against the old version: {}", lines[0]);
    assert!(fs::read_to_string(e.root().join("Cargo.toml")).unwrap().contains("version = \"0.2.0\""));
}

#[test]
fn failing_tests_stop_the_release_and_change_nothing() {
    let e = env(&[], NO_STEPS);
    let out = e.dev().env("FAIL_TESTS", "1").args(["ship", "--minor", "--test"]).assert().failure();
    let err = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(err.contains("cargo tests failed") && err.contains("nothing was changed"), "{err}");
    assert!(fs::read_to_string(e.root().join("Cargo.toml")).unwrap().contains("version = \"0.1.0\""));
    assert!(!e.root().join("CHANGELOG.md").exists());
    let tags = Std::new("git").args(["tag", "-l"]).current_dir(e.root()).output().unwrap();
    assert!(!String::from_utf8_lossy(&tags.stdout).contains("v0.2.0"));
}

#[test]
fn the_test_step_can_come_from_config() {
    let e = env(&[], "[ship.steps]\ntest = true\n");
    e.dev().args(["ship", "--patch"]).assert().success();
    assert!(e.log_lines()[0].starts_with("cargo test"), "{:?}", e.log_lines());
}

#[test]
fn the_dry_run_plan_lists_the_commands_and_runs_none_of_them() {
    let e = env(&[("package.json", r#"{"name":"demo","version":"0.1.0","scripts":{"test":"jest"}}"#)], "[ship.steps]\ntest = true\npublish_cargo = true\npublish_npm = true\n");
    let out = e.dev().args(["ship", "--minor", "--dry-run"]).assert().success();
    let t = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(t.contains("run the tests first: cargo test") && t.contains("run the tests first: npm test"), "{t}");
    assert!(t.contains("publish (crates.io): cargo publish") && t.contains("publish (npm): npm publish"), "{t}");
    assert!(!t.contains("--dry-run\n") || t.contains("dry run: nothing was changed"));
    assert!(e.log().is_empty(), "a dry run must not call any tool: {}", e.log());
}

#[test]
fn publish_dry_run_rehearses_after_the_tag_and_before_the_zip() {
    let e = env(&[], NO_STEPS);
    let out = e.dev().args(["ship", "--minor", "--publish-dry-run"]).assert().success();
    let t = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(t.contains("crates.io dry run passed (nothing was uploaded)"), "{t}");
    let publish: Vec<String> = e.log_lines().into_iter().filter(|l| l.starts_with("cargo publish")).collect();
    assert_eq!(publish.len(), 1, "{:?}", e.log_lines());
    assert!(publish[0].starts_with("cargo publish --dry-run |"), "{}", publish[0]);
    assert!(publish[0].contains("tags=v0.1.0,v0.2.0,"), "the tag exists before publishing: {}", publish[0]);
    assert!(publish[0].ends_with("dist="), "the zip is built after publishing, so cargo sees a clean tree: {}", publish[0]);
    assert!(fs::read_dir(e.root().join("dist")).unwrap().flatten().any(|f| f.path().extension().map_or(false, |x| x == "zip")));
}

#[test]
fn a_configured_publish_runs_for_real_without_a_terminal_prompt() {
    let e = env(&[], "[ship.steps]\npublish_cargo = true\n");
    let out = e.dev().args(["ship", "--patch"]).assert().success();
    assert!(String::from_utf8_lossy(&out.get_output().stdout).contains("published to crates.io"));
    assert!(e.log_lines().iter().any(|l| l.starts_with("cargo publish |")), "{:?}", e.log_lines());
}

#[test]
fn things_that_cannot_be_published_are_skipped_with_a_reason() {
    let e = env(&[("package.json", r#"{"name":"demo","version":"0.1.0","private":true}"#)], "[ship.steps]\npublish_npm = true\npublish_pypi = true\n");
    let out = e.dev().args(["ship", "--patch"]).assert().success();
    let t = format!("{}{}", String::from_utf8_lossy(&out.get_output().stdout), String::from_utf8_lossy(&out.get_output().stderr));
    assert!(t.contains("not publishing to npm: package.json says \"private\": true"), "{t}");
    assert!(t.contains("not publishing to PyPI: no pyproject.toml in this project"), "{t}");
    assert!(!e.log_lines().iter().any(|l| l.contains("publish")), "{:?}", e.log_lines());
}

#[test]
fn a_crate_marked_publish_false_is_not_published() {
    let e = env(&[], "[ship.steps]\npublish_cargo = true\n");
    fs::write(e.root().join("Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.1.0\"\npublish = false\n").unwrap();
    git(&e.root(), &["commit", "-qam", "chore: private"]);
    let out = e.dev().args(["ship", "--patch"]).assert().success();
    let t = format!("{}{}", String::from_utf8_lossy(&out.get_output().stdout), String::from_utf8_lossy(&out.get_output().stderr));
    assert!(t.contains("not publishing to crates.io: Cargo.toml says publish = false"), "{t}");
}

#[test]
fn python_packages_are_built_into_their_own_folder_and_checked_with_twine() {
    let e = env(&[("pyproject.toml", "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n")], NO_STEPS);
    e.dev().args(["ship", "--minor", "--publish-dry-run"]).assert().success();
    let lines = e.log_lines();
    let build = lines.iter().find(|l| l.contains("-m build --outdir")).expect("build was called");
    assert!(build.contains("dist/pypi"), "{build}");
    assert!(lines.iter().any(|l| l.contains("-m twine check") && l.contains("dist/pypi/*")), "{lines:?}");
    assert!(!lines.iter().any(|l| l.contains("twine upload")), "{lines:?}");
    assert!(e.root().join("dist/pypi/demo-0.2.0-py3-none-any.whl").exists());
}

#[test]
fn stale_python_artifacts_are_never_uploaded_again() {
    let e = env(&[("pyproject.toml", "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n")], "[ship.steps]\npublish_pypi = true\n");
    fs::create_dir_all(e.root().join("dist/pypi")).unwrap();
    fs::write(e.root().join("dist/pypi/demo-0.0.1-old.whl"), "x").unwrap();
    e.dev().args(["ship", "--patch"]).assert().success();
    assert!(!e.root().join("dist/pypi/demo-0.0.1-old.whl").exists());
    assert!(e.log_lines().iter().any(|l| l.contains("-m twine upload")), "{:?}", e.log_lines());
}

// ---------- dev ci init ----------

fn ci_project(remote: Option<&str>, files: &[(&str, &str)]) -> (TempDir, TempDir) {
    let home = tempfile::tempdir().unwrap();
    let proj = tempfile::tempdir().unwrap();
    let r = proj.path();
    git(r, &["init", "-q", "-b", "main"]);
    for (f, c) in files {
        fs::create_dir_all(r.join(f).parent().unwrap()).unwrap();
        fs::write(r.join(f), c).unwrap();
    }
    if let Some(u) = remote {
        git(r, &["remote", "add", "origin", u]);
    }
    (home, proj)
}

fn dev_in(home: &Path, cwd: &Path) -> Command {
    let mut c = Command::cargo_bin("dev").unwrap();
    c.env("DEV_HOME", home).env("NO_COLOR", "1").current_dir(cwd);
    c
}

const CARGO: &[(&str, &str)] = &[("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n"), ("src/main.rs", "fn main() {}\n")];

#[test]
fn ci_init_picks_github_from_the_remote_and_writes_a_tag_triggered_workflow() {
    let (home, proj) = ci_project(Some("git@github.com:me/demo.git"), CARGO);
    dev_in(home.path(), proj.path()).args(["ci", "init"]).assert().success();
    let y = fs::read_to_string(proj.path().join(".github/workflows/release.yml")).unwrap();
    assert!(y.contains("tags: ['v*']") && y.contains("cargo build --release") && y.contains("softprops/action-gh-release"), "{y}");
    assert!(!y.contains("publish-cargo"));
}

#[test]
fn ci_init_uses_gitlab_for_a_gitlab_remote_and_can_add_publish_jobs() {
    let (home, proj) = ci_project(Some("https://gitlab.com/me/demo.git"), CARGO);
    let out = dev_in(home.path(), proj.path()).args(["ci", "init", "--publish"]).assert().success();
    let y = fs::read_to_string(proj.path().join(".gitlab-ci.yml")).unwrap();
    assert!(y.contains("$CI_COMMIT_TAG") && y.contains("publish-cargo"), "{y}");
    assert!(String::from_utf8_lossy(&out.get_output().stdout).contains("CARGO_REGISTRY_TOKEN"));
}

#[test]
fn ci_init_needs_a_provider_when_the_remote_does_not_say() {
    let (home, proj) = ci_project(None, CARGO);
    let out = dev_in(home.path(), proj.path()).args(["ci", "init"]).assert().code(2);
    assert!(String::from_utf8_lossy(&out.get_output().stderr).contains("--provider"));
    dev_in(home.path(), proj.path()).args(["ci", "init", "--provider", "github"]).assert().success();
    assert!(proj.path().join(".github/workflows/release.yml").exists());
}

#[test]
fn ci_init_never_overwrites_a_different_file_without_force() {
    let (home, proj) = ci_project(Some("git@github.com:me/demo.git"), CARGO);
    fs::create_dir_all(proj.path().join(".github/workflows")).unwrap();
    fs::write(proj.path().join(".github/workflows/release.yml"), "name: mine\n").unwrap();
    let out = dev_in(home.path(), proj.path()).args(["ci", "init"]).assert().code(2);
    assert!(String::from_utf8_lossy(&out.get_output().stderr).contains("--force"));
    assert_eq!(fs::read_to_string(proj.path().join(".github/workflows/release.yml")).unwrap(), "name: mine\n");
    dev_in(home.path(), proj.path()).args(["ci", "init", "--force"]).assert().success();
    assert!(fs::read_to_string(proj.path().join(".github/workflows/release.yml")).unwrap().contains("generated by dev ci init"));
    let out = dev_in(home.path(), proj.path()).args(["ci", "init"]).assert().success();
    assert!(String::from_utf8_lossy(&out.get_output().stdout).contains("already up to date"));
}

#[test]
fn ci_init_has_nothing_to_build_without_a_manifest() {
    let (home, proj) = ci_project(Some("git@github.com:me/demo.git"), &[("notes.txt", "x")]);
    dev_in(home.path(), proj.path()).args(["ci", "init"]).assert().code(2);
}
