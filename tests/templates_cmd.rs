//! `dev new`, `dev template`, and the fixes from the first-run screenshot (clean tree, `dev open`).
//! Generated projects are built with the real toolchain whenever it is installed on the machine running the tests.
use assert_cmd::Command;
use std::fs;
use std::path::Path;
use std::process::Command as Std;

fn on_path(tool: &str) -> bool {
    std::env::var_os("PATH").map_or(false, |p| std::env::split_paths(&p).any(|d| d.join(tool).is_file()))
}

fn dev(home: &Path, cwd: &Path) -> Command {
    let mut c = Command::cargo_bin("dev").unwrap();
    c.env("DEV_HOME", home).env("NO_COLOR", "1").env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").current_dir(cwd);
    c
}

fn out(a: &assert_cmd::assert::Assert) -> String {
    format!("{}\n{}", String::from_utf8_lossy(&a.get_output().stdout), String::from_utf8_lossy(&a.get_output().stderr))
}

fn run_in(cwd: &Path, program: &str, args: &[&str]) -> (bool, String) {
    let o = Std::new(program).args(args).current_dir(cwd).output().unwrap();
    (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn new_project(home: &Path, parent: &Path, name: &str, tpl: &str) -> std::path::PathBuf {
    dev(home, parent).args(["new", name, "--tpl", tpl]).assert().success();
    parent.join(name)
}

const ALL: &[&str] = &["rust", "rust-lib", "node", "typescript", "python", "go", "c", "cpp", "java", "csharp", "lua", "bash", "html", "blank"];

#[test]
fn every_built_in_language_can_be_created_and_gets_a_first_commit() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    for id in ALL {
        let name = format!("demo-{id}");
        let root = new_project(home.path(), work.path(), &name, id);
        assert!(root.join("README.md").exists() && root.join(".gitignore").exists() && root.join("CHANGELOG.md").exists() && root.join("docs/START-HERE.md").exists(), "{id}");
        let log = run_in(&root, "git", &["log", "--format=%s"]).1;
        assert_eq!(log.trim(), "chore: initial commit", "{id}");
        let status = run_in(&root, "git", &["status", "--porcelain"]).1;
        assert!(status.trim().is_empty(), "{id} left files uncommitted: {status}");
        let readme = fs::read_to_string(root.join("README.md")).unwrap();
        assert!(readme.starts_with(&format!("# {name}")), "{id}: {readme}");
    }
}

#[test]
fn generated_rust_projects_build_and_pass_their_tests() {
    if !on_path("cargo") {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    for id in ["rust", "rust-lib"] {
        let root = new_project(home.path(), work.path(), &format!("g-{id}"), id);
        let o = Std::new("cargo").args(["test", "--offline"]).env("CARGO_TARGET_DIR", target.path()).current_dir(&root).output().unwrap();
        assert!(o.status.success(), "{id}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    }
    let root = work.path().join("g-rust");
    let (ok, text) = run_in(&root, "cargo", &["run", "--offline", "-q"]);
    assert!(ok || text.contains("hello"), "{text}");
}

#[test]
fn generated_c_cpp_and_bash_projects_compile_and_run() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    if on_path("make") && (on_path("cc") || on_path("gcc")) {
        let root = new_project(home.path(), work.path(), "c-app", "c");
        let (ok, text) = run_in(&root, "make", &["run"]);
        assert!(ok && text.contains("hello from c-app"), "{text}");
        assert!(!run_in(&root, "git", &["status", "--porcelain"]).1.contains("build"), "build/ is ignored");
    }
    if on_path("g++") {
        let root = new_project(home.path(), work.path(), "cpp-app", "cpp");
        let bin = root.join("a.out");
        let (ok, text) = run_in(&root, "g++", &["-std=c++17", "-Wall", "src/main.cpp", "-o", bin.to_str().unwrap()]);
        assert!(ok, "{text}");
        assert!(run_in(&root, bin.to_str().unwrap(), &[]).1.contains("hello from cpp-app"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let root = new_project(home.path(), work.path(), "sh-app", "bash");
        assert_eq!(fs::metadata(root.join("main.sh")).unwrap().permissions().mode() & 0o111, 0o111, "main.sh must be executable");
        let (ok, text) = run_in(&root, "./main.sh", &[]);
        assert!(ok && text.contains("hello from sh-app"), "{text}");
    }
}

#[test]
fn generated_python_node_go_java_and_lua_projects_run() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    if on_path("python3") {
        let root = new_project(home.path(), work.path(), "py-app", "python");
        let o = Std::new("python3").args(["-m", "py_compile", "src/py_app/__init__.py", "src/py_app/__main__.py", "tests/test_basic.py"]).current_dir(&root).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let o = Std::new("python3").args(["-m", "py_app"]).env("PYTHONPATH", root.join("src")).current_dir(&root).output().unwrap();
        assert!(String::from_utf8_lossy(&o.stdout).contains("hello from py-app"), "{}", String::from_utf8_lossy(&o.stderr));
        let root = new_project(home.path(), work.path(), "2048", "python");
        assert!(root.join("src/_2048/__init__.py").exists(), "a name that starts with a digit gets a valid package folder");
    }
    if on_path("node") {
        let root = new_project(home.path(), work.path(), "js-app", "node");
        let (ok, text) = run_in(&root, "node", &["index.js"]);
        assert!(ok && text.contains("hello from js-app"), "{text}");
        let (ok, text) = run_in(&root, "node", &["--test"]);
        assert!(ok, "{text}");
    }
    if on_path("go") {
        let root = new_project(home.path(), work.path(), "go-app", "go");
        let (ok, text) = run_in(&root, "go", &["test", "./..."]);
        assert!(ok, "{text}");
    }
    if on_path("javac") {
        let root = new_project(home.path(), work.path(), "java-app", "java");
        let outdir = root.join("out");
        let (ok, text) = run_in(&root, "javac", &["-d", outdir.to_str().unwrap(), "src/main/java/java_app/Main.java"]);
        assert!(ok, "{text}");
    }
    if on_path("lua") {
        let root = new_project(home.path(), work.path(), "lua-app", "lua");
        assert!(run_in(&root, "lua", &["main.lua"]).1.contains("hello from lua-app"));
    }
}

#[test]
fn bad_names_and_unknown_presets_are_explained() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let o = dev(home.path(), work.path()).args(["new", "2048", "--tpl", "rust"]).assert().code(2);
    assert!(out(&o).contains("start with a digit") && out(&o).contains("app-2048"), "{}", out(&o));
    let o = dev(home.path(), work.path()).args(["new", "x", "--tpl", "cobol"]).assert().code(2);
    let t = out(&o);
    assert!(t.contains("unknown template 'cobol'") && t.contains("rust-lib") && t.contains("typescript"), "{t}");
    dev(home.path(), work.path()).args(["new", "x", "--template", "lua"]).assert().success();
    assert!(work.path().join("x/main.lua").exists(), "--template is an alias of --tpl");
    dev(home.path(), work.path()).args(["new", "x", "--tpl", "lua"]).assert().failure();
}

#[test]
fn custom_presets_are_made_listed_used_and_removed() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let o = dev(home.path(), work.path()).args(["template", "init", "my-api", "--from", "python", "--description", "python service"]).assert().success();
    assert!(out(&o).contains("created"), "{}", out(&o));
    let preset = home.path().join(".dev/templates/my-api");
    fs::write(preset.join("template.toml"), "description = \"python service\"\nextends = \"python\"\n[vars]\nport = \"8080\"\n").unwrap();
    fs::write(preset.join("Dockerfile"), "FROM python:3.12\nLABEL app=\"{{name}}\" by=\"{{author}}\"\nEXPOSE {{port}}\n").unwrap();
    let listing = out(&dev(home.path(), work.path()).args(["template", "list"]).assert().success());
    assert!(listing.contains("my-api") && listing.contains("yours, extends python") && listing.contains("typescript") && listing.contains("built in"), "{listing}");
    let shown = out(&dev(home.path(), work.path()).args(["template", "show", "my-api"]).assert().success());
    assert!(shown.contains("Dockerfile") && shown.contains("pyproject.toml") && shown.contains("port = 8080"), "{shown}");
    dev(home.path(), work.path()).args(["new", "svc", "--tpl", "my-api", "--var", "port=9000"]).assert().success();
    let docker = fs::read_to_string(work.path().join("svc/Dockerfile")).unwrap();
    assert!(docker.contains("LABEL app=\"svc\"") && docker.contains("EXPOSE 9000"), "{docker}");
    assert!(work.path().join("svc/pyproject.toml").exists() && work.path().join("svc/src/svc/__init__.py").exists());
    dev(home.path(), work.path()).args(["new", "svc2", "--tpl", "my-api"]).assert().success();
    assert!(fs::read_to_string(work.path().join("svc2/Dockerfile")).unwrap().contains("EXPOSE 8080"), "the default applies without --var");
    let o = dev(home.path(), work.path()).args(["new", "svc3", "--tpl", "my-api", "--var", "prot=1"]).assert().code(2);
    assert!(out(&o).contains("unknown variable") && out(&o).contains("port"), "{}", out(&o));
    assert!(!work.path().join("svc3").exists());
    let o = dev(home.path(), work.path()).args(["template", "remove", "my-api"]).assert().code(2);
    assert!(out(&o).contains("--yes"));
    dev(home.path(), work.path()).args(["template", "remove", "my-api", "--yes"]).assert().success();
    assert!(!preset.exists());
    dev(home.path(), work.path()).args(["template", "remove", "rust", "--yes"]).assert().code(2);
    let path = out(&dev(home.path(), work.path()).args(["template", "path"]).assert().success());
    assert!(path.trim().ends_with("templates"), "{path}");
}

#[test]
fn a_project_can_be_saved_as_a_preset_and_reused() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let orig = new_project(home.path(), work.path(), "my-tool", "rust");
    fs::write(orig.join("src/main.rs"), "fn main() {\n    println!(\"my-tool v1\");\n}\n").unwrap();
    fs::write(orig.join("rustfmt.toml"), "max_width = 100\n").unwrap();
    let o = dev(home.path(), &orig).args(["template", "save", "tool-kit", "--description", "my tool setup"]).assert().success();
    assert!(out(&o).contains("saved") && out(&o).contains("whole words only"), "{}", out(&o));
    assert!(!home.path().join(".dev/templates/tool-kit/target").exists());
    dev(home.path(), work.path()).args(["new", "other-thing", "--tpl", "tool-kit"]).assert().success();
    let main = fs::read_to_string(work.path().join("other-thing/src/main.rs")).unwrap();
    assert!(main.contains("other-thing v1") && !main.contains("my-tool"), "{main}");
    let cargo = fs::read_to_string(work.path().join("other-thing/Cargo.toml")).unwrap();
    assert!(cargo.contains("name = \"other-thing\""), "{cargo}");
    assert!(work.path().join("other-thing/rustfmt.toml").exists());
    dev(home.path(), &orig).args(["template", "save", "tool-kit"]).assert().code(2);
    dev(home.path(), &orig).args(["template", "save", "tool-kit", "--force", "--no-replace"]).assert().success();
}

#[test]
fn the_screenshot_case_a_fresh_project_has_nothing_to_commit() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let kaka = new_project(home.path(), work.path(), "kaka", "rust");
    let o = dev(home.path(), &kaka).arg("commit").assert().code(2);
    let t = out(&o);
    assert!(t.contains("nothing to commit, the working tree is clean") && t.contains("chore: initial commit"), "{t}");
    assert!(!t.contains("dev: dev commit"), "the doubled prefix is gone: {t}");
    assert!(!t.contains("Stage all changes"), "no pointless staging question on a clean tree");
    // with a real change the normal path is still there
    fs::write(kaka.join("src/main.rs"), "fn main() {\n    println!(\"changed\");\n}\n").unwrap();
    let o = dev(home.path(), &kaka).arg("commit").assert().code(2);
    assert!(out(&o).contains("nothing is staged (use git add, or pass --all)"), "{}", out(&o));
}

#[test]
fn open_finds_projects_two_levels_deep_and_suggests_the_right_folder() {
    let home = tempfile::tempdir().unwrap();
    let vsc = tempfile::tempdir().unwrap();
    for p in ["dev", "rust/kaka", "rust/other", "notes/not-a-project"] {
        fs::create_dir_all(vsc.path().join(p)).unwrap();
    }
    for p in ["dev", "rust/kaka", "rust/other"] {
        fs::write(vsc.path().join(p).join("Cargo.toml"), "[package]\nname=\"x\"\nversion=\"0.1.0\"\n").unwrap();
    }
    // 1. the configured folder (default ~/code) does not exist, and we stand inside a project
    let kaka = vsc.path().join("rust/kaka");
    let o = dev(home.path(), &kaka).args(["open", "kaka", "--path"]).assert().code(2);
    let t = out(&o);
    assert!(t.contains("no projects found") && t.contains("dev config set projects_dir"), "{t}");
    assert!(t.contains(&vsc.path().to_string_lossy().to_string()), "the best folder (the one with 3 projects) is suggested: {t}");
    // 2. once configured, projects in group folders are found
    dev(home.path(), &kaka).args(["config", "set", "projects_dir", &vsc.path().to_string_lossy()]).assert().success();
    let o = dev(home.path(), &kaka).args(["open", "kaka", "--path"]).assert().success();
    assert!(out(&o).trim().ends_with("rust/kaka") || out(&o).trim().ends_with("rust\\kaka"), "{}", out(&o));
    let o = dev(home.path(), &kaka).args(["open", "dev", "--path"]).assert().success();
    assert!(out(&o).trim().ends_with("dev"));
}

#[test]
fn on_linux_the_xdg_config_folder_is_used_when_asked_for() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let xdg = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let mut c = Command::cargo_bin("dev").unwrap();
    c.env_remove("DEV_HOME").env("HOME", home.path()).env("XDG_CONFIG_HOME", xdg.path()).env("NO_COLOR", "1").current_dir(work.path());
    c.args(["config", "set", "llm.num_ctx", "4096"]).assert().success();
    let written = fs::read_to_string(xdg.path().join("dev/config.toml")).unwrap();
    assert!(written.contains("num_ctx = 4096"), "{written}");
    assert!(!home.path().join(".devrc.toml").exists());
    // without the variable and without an existing XDG file, the classic dotfile is used
    let home2 = tempfile::tempdir().unwrap();
    let mut c = Command::cargo_bin("dev").unwrap();
    c.env_remove("DEV_HOME").env_remove("XDG_CONFIG_HOME").env("HOME", home2.path()).env("NO_COLOR", "1").current_dir(work.path());
    c.args(["config", "set", "llm.num_ctx", "2048"]).assert().success();
    assert!(home2.path().join(".devrc.toml").exists());
}

#[test]
fn doctor_explains_a_terminal_that_cannot_draw_unicode_and_suggests_installs() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let o = dev(home.path(), work.path()).env("DEV_ASCII", "1").env("PATH", "/nonexistent").arg("doctor").assert().success();
    let t = out(&o);
    assert!(t.contains("plain ASCII") && t.contains("DEV_UNICODE=1"), "{t}");
    assert!(t.contains("API keys are stored in:"), "{t}");
    assert!(t.contains("system:"), "{t}");
}
