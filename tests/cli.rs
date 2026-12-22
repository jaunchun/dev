use assert_cmd::Command;
use std::fs;
use std::path::Path;
use std::process::Command as Std;
use tempfile::TempDir;

fn dev(home: &Path, cwd: &Path) -> Command {
    let mut c = Command::cargo_bin("dev").unwrap();
    c.env("DEV_HOME", home)
        .env("NO_COLOR", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .current_dir(cwd);
    c
}

fn git(cwd: &Path, args: &[&str]) {
    let ok = Std::new("git")
        .args(args)
        .current_dir(cwd)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?} failed");
}

fn repo(version: &str) -> (TempDir, TempDir) {
    let home = tempfile::tempdir().unwrap();
    let proj = tempfile::tempdir().unwrap();
    let r = proj.path();
    git(r, &["init", "-q", "-b", "main"]);
    fs::write(r.join("VERSION"), format!("{version}\n")).unwrap();
    fs::write(r.join("README.md"), "x").unwrap();
    fs::write(r.join(".gitignore"), "ignored.txt\n").unwrap();
    fs::write(r.join("ignored.txt"), "no").unwrap();
    git(r, &["add", "-A"]);
    git(r, &["commit", "-q", "-m", "chore: init"]);
    git(r, &["tag", "-a", &format!("v{version}"), "-m", "x"]);
    fs::write(r.join("a.txt"), "a").unwrap();
    git(r, &["add", "-A"]);
    git(r, &["commit", "-q", "-m", "feat(core): add a"]);
    (home, proj)
}

#[test]
fn ship_without_a_bump_type_in_a_pipe_fails_with_a_clear_message() {
    let (home, proj) = repo("0.1.0");
    let out = dev(home.path(), proj.path()).arg("ship").assert().code(2);
    let err = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(err.contains("choose a bump type with --small, --patch, --minor or --major"), "{err}");
}

#[test]
fn ship_rejects_two_bump_flags() {
    let (home, proj) = repo("0.1.0");
    dev(home.path(), proj.path()).args(["ship", "--minor", "--major"]).assert().failure();
}

#[test]
fn ship_dry_run_changes_nothing() {
    let (home, proj) = repo("0.1.0");
    let out = dev(home.path(), proj.path()).args(["ship", "--minor", "--dry-run"]).assert().success();
    let text = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(text.contains("0.1.0 → 0.2.0"), "{text}");
    assert!(text.contains("dry run"));
    assert_eq!(fs::read_to_string(proj.path().join("VERSION")).unwrap().trim(), "0.1.0");
    assert!(!proj.path().join("CHANGELOG.md").exists());
    assert!(!proj.path().join("dist").exists());
}

#[test]
fn ship_minor_bumps_commits_tags_and_zips() {
    let (home, proj) = repo("0.1.0");
    let r = proj.path();
    dev(home.path(), r).args(["ship", "--minor"]).assert().success();
    assert_eq!(fs::read_to_string(r.join("VERSION")).unwrap().trim(), "0.2.0");
    let changelog = fs::read_to_string(r.join("CHANGELOG.md")).unwrap();
    assert!(changelog.contains("## [0.2.0]") && changelog.contains("**core:** add a"), "{changelog}");
    let tags = Std::new("git").args(["tag", "-l"]).current_dir(r).output().unwrap();
    assert!(String::from_utf8_lossy(&tags.stdout).contains("v0.2.0"));
    let last = Std::new("git").args(["log", "-1", "--format=%s"]).current_dir(r).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&last.stdout).trim(), "chore(release): v0.2.0");
    let zip_path = fs::read_dir(r.join("dist")).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().map_or(false, |e| e == "zip")).expect("zip in dist/");
    let name = zip_path.file_name().unwrap().to_string_lossy().to_string();
    assert!(name.ends_with("-v0.2.0.zip"), "{name}");
    let mut z = zip::ZipArchive::new(fs::File::open(&zip_path).unwrap()).unwrap();
    let names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().to_string()).collect();
    assert!(names.iter().any(|n| n.ends_with("/VERSION")));
    assert!(!names.iter().any(|n| n.contains("ignored.txt") || n.contains(".git/") || n.contains("dist/")), "{names:?}");
}

#[test]
fn ship_refuses_an_existing_tag() {
    let (home, proj) = repo("0.1.0");
    git(proj.path(), &["tag", "-a", "v0.2.0", "-m", "x"]);
    let out = dev(home.path(), proj.path()).args(["ship", "--minor"]).assert().failure();
    assert!(String::from_utf8_lossy(&out.get_output().stderr).contains("already exists"));
}

#[test]
fn ship_small_works_with_no_new_commits_and_keeps_other_files_out_of_the_commit() {
    let (home, proj) = repo("0.3.0");
    let r = proj.path();
    fs::write(r.join("wip.txt"), "uncommitted").unwrap();
    dev(home.path(), r).args(["ship", "--small"]).assert().success();
    assert_eq!(fs::read_to_string(r.join("VERSION")).unwrap().trim(), "0.3.1");
    let files = Std::new("git").args(["show", "--name-only", "--format=", "HEAD"]).current_dir(r).output().unwrap();
    let files = String::from_utf8_lossy(&files.stdout).to_string();
    assert!(files.contains("VERSION") && files.contains("CHANGELOG.md") && !files.contains("wip.txt"), "{files}");
}

#[test]
fn ship_outside_a_project_is_a_usage_error() {
    let home = tempfile::tempdir().unwrap();
    let nowhere = tempfile::tempdir().unwrap();
    let out = dev(home.path(), nowhere.path()).args(["ship", "--patch"]).assert().code(2);
    assert!(String::from_utf8_lossy(&out.get_output().stderr).contains("not inside a project"));
}

#[test]
fn theme_commands_roundtrip_through_a_user_theme() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    dev(home.path(), cwd.path()).args(["theme", "new", "mine"]).assert().success();
    let file = home.path().join(".dev/themes/mine.lua");
    assert!(file.exists());
    dev(home.path(), cwd.path()).args(["theme", "check", file.to_str().unwrap()]).assert().success();
    dev(home.path(), cwd.path()).args(["theme", "use", "mine"]).assert().success();
    let cfg = fs::read_to_string(home.path().join(".devrc.toml")).unwrap();
    assert!(cfg.contains("theme = \"mine\""), "{cfg}");
    let out = dev(home.path(), cwd.path()).args(["theme", "list"]).assert().success();
    assert!(String::from_utf8_lossy(&out.get_output().stdout).contains("your file"));
    fs::write(&file, "return { ok = 'banana' }").unwrap();
    dev(home.path(), cwd.path()).args(["theme", "check", file.to_str().unwrap()]).assert().failure();
}

#[test]
fn a_broken_theme_never_bricks_dev() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    fs::create_dir_all(home.path().join(".dev/themes")).unwrap();
    fs::write(home.path().join(".dev/themes/bad.lua"), "this is not lua (((").unwrap();
    fs::write(home.path().join(".devrc.toml"), "[ui]\ntheme = \"bad\"\n").unwrap();
    let out = dev(home.path(), cwd.path()).args(["theme", "list"]).assert().success();
    let _ = out;
}

#[test]
fn new_scaffolds_a_project_that_ship_can_release() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    dev(home.path(), work.path()).args(["new", "demo", "--tpl", "rust"]).assert().success();
    let p = work.path().join("demo");
    assert!(p.join("Cargo.toml").exists() && p.join("docs/START-HERE.md").exists() && p.join(".git").exists());
    git(&p, &["config", "user.email", "t@t"]);
    git(&p, &["config", "user.name", "t"]);
    let _ = Std::new("git").args(["commit", "-q", "-am", "chore: init"]).current_dir(&p).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").status();
    dev(home.path(), &p).args(["ship", "--minor"]).assert().success();
    let cargo = fs::read_to_string(p.join("Cargo.toml")).unwrap();
    assert!(cargo.contains("version = \"0.2.0\""), "{cargo}");
    assert!(!p.join("VERSION").exists());
}

#[test]
fn status_and_log_work_against_a_projects_dir() {
    let (home, proj) = repo("0.1.0");
    let projects = tempfile::tempdir().unwrap();
    let vault = tempfile::tempdir().unwrap();
    let link = projects.path().join("one");
    fs::create_dir_all(&link).unwrap();
    git(&link, &["init", "-q", "-b", "main"]);
    fs::write(link.join("f"), "1").unwrap();
    git(&link, &["add", "-A"]);
    git(&link, &["commit", "-q", "-m", "feat: today"]);
    fs::write(
        home.path().join(".devrc.toml"),
        format!("projects_dir = {:?}\nvault = {:?}\n", projects.path().to_str().unwrap(), vault.path().to_str().unwrap()),
    )
    .unwrap();
    let out = dev(home.path(), proj.path()).arg("status").assert().success();
    let text = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(text.contains("one") && text.contains("main"), "{text}");
    dev(home.path(), proj.path()).args(["log"]).assert().success();
    let note = fs::read_dir(vault.path()).unwrap().flatten().next().expect("daily note written").path();
    let body = fs::read_to_string(note).unwrap();
    assert!(body.contains("dev:log:start"), "{body}");
}

#[test]
fn config_init_and_show_work() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    dev(home.path(), cwd.path()).args(["config", "init"]).assert().success();
    let out = dev(home.path(), cwd.path()).args(["config", "show"]).assert().success();
    assert!(String::from_utf8_lossy(&out.get_output().stdout).contains("qwen2.5-coder:7b"));
    dev(home.path(), cwd.path()).args(["config", "init"]).assert().failure();
}

#[test]
fn model_list_works_offline_and_shows_the_bundled_table() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    let out = dev(home.path(), cwd.path()).args(["model", "--list"]).env("OPENAI_API_KEY", "").assert().success();
    let text = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(text.contains("Providers") && text.contains("ollama/qwen2.5-coder:7b"), "{text}");
}

#[test]
fn unfinished_commands_say_when_they_are_coming() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    let out = dev(home.path(), cwd.path()).arg("ask").assert().code(2);
    assert!(String::from_utf8_lossy(&out.get_output().stderr).contains("v0.3.0"));
}

#[test]
fn config_set_get_unset_roundtrip_and_keep_comments() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    fs::write(home.path().join(".devrc.toml"), "# my notes\n[llm]\nmodel = \"x\"  # keep me\n").unwrap();
    dev(home.path(), cwd.path()).args(["config", "set", "llm.num_ctx", "16384"]).assert().success();
    dev(home.path(), cwd.path()).args(["config", "set", "llm.stream", "off"]).assert().success();
    dev(home.path(), cwd.path()).args(["config", "set", "ship.steps.test", "yes"]).assert().success();
    let text = fs::read_to_string(home.path().join(".devrc.toml")).unwrap();
    assert!(text.contains("# my notes") && text.contains("# keep me"), "{text}");
    assert!(text.contains("num_ctx = 16384") && text.contains("stream = false") && text.contains("test = true"), "{text}");
    let got = dev(home.path(), cwd.path()).args(["config", "get", "llm.num_ctx"]).assert().success();
    assert_eq!(String::from_utf8_lossy(&got.get_output().stdout).trim(), "16384");
    let got = dev(home.path(), cwd.path()).args(["config", "get", "llm.model"]).assert().success();
    assert_eq!(String::from_utf8_lossy(&got.get_output().stdout).trim(), "x");
    dev(home.path(), cwd.path()).args(["config", "unset", "llm.num_ctx"]).assert().success();
    let got = dev(home.path(), cwd.path()).args(["config", "get", "llm.num_ctx"]).assert().success();
    assert_eq!(String::from_utf8_lossy(&got.get_output().stdout).trim(), "8192", "the default applies again");
    assert!(!fs::read_to_string(home.path().join(".devrc.toml")).unwrap().contains("num_ctx"));
}

#[test]
fn config_set_rejects_typos_and_bad_values_without_touching_the_file() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    let before = "[llm]\nmodel = \"x\"\n";
    fs::write(home.path().join(".devrc.toml"), before).unwrap();
    let out = dev(home.path(), cwd.path()).args(["config", "set", "llm.num_cxt", "5"]).assert().code(2);
    assert!(String::from_utf8_lossy(&out.get_output().stderr).contains("Did you mean 'llm.num_ctx'?"));
    dev(home.path(), cwd.path()).args(["config", "set", "llm.num_ctx", "lots"]).assert().code(2);
    dev(home.path(), cwd.path()).args(["config", "set", "llm.stream", "maybe"]).assert().code(2);
    let out = dev(home.path(), cwd.path()).args(["config", "set", "llm.num_ctx", "-5"]).assert().code(2);
    assert!(String::from_utf8_lossy(&out.get_output().stderr).contains("nothing was changed"));
    dev(home.path(), cwd.path()).args(["config", "set", "ship", "x"]).assert().code(2);
    assert_eq!(fs::read_to_string(home.path().join(".devrc.toml")).unwrap(), before);
}

#[test]
fn config_set_creates_the_file_and_supports_custom_providers() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    dev(home.path(), cwd.path()).args(["config", "set", "providers.llmhost.base_url", "http://192.168.1.15:8080/v1"]).assert().success();
    dev(home.path(), cwd.path()).args(["config", "set", "providers.llmhost.local", "true"]).assert().success();
    dev(home.path(), cwd.path()).args(["config", "set", "llm.commands.commit", "llmhost/qwen"]).assert().success();
    let text = fs::read_to_string(home.path().join(".devrc.toml")).unwrap();
    assert!(text.contains("[providers.llmhost]") && text.contains("local = true") && text.contains("commit = \"llmhost/qwen\""), "{text}");
}
