//! End-to-end tests for `dev docs` against a mock OpenAI-compatible server that answers by kind of request.
use assert_cmd::Command;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command as Std;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tempfile::TempDir;

type Calls = Arc<Mutex<Vec<(String, String)>>>;

struct Mock {
    base: String,
    calls: Calls,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Mock {
    fn summaries(&self) -> usize {
        self.calls.lock().unwrap().iter().filter(|(s, _)| s.starts_with("You document source code")).count()
    }
    fn total(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
}

impl Drop for Mock {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn answer_for(system: &str, user: &str) -> String {
    if system.starts_with("You document source code") {
        let file = user.lines().next().unwrap_or("").trim_start_matches("File: ");
        format!("Purpose of {file}.\n- run: does the work of {file}")
    } else if system.starts_with("You condense") {
        "Condensed directory summary.".to_string()
    } else if system.contains("README for people") {
        "# demo\n\nA demo tool that greets people from the command line, nicely.\n\n## What it does\n\n- greets people\n- says goodbye\n\n## Documentation\n\nRead [[Architecture]] first, then [[Nope]].\n".to_string()
    } else if system.contains("architecture overview") {
        "# Architecture\n\nThe tool has a main module and a greeting module that work together closely.\n\nSee [[API]], [[how it works]] and [[Ghost]].\n".to_string()
    } else if system.contains("how it works") {
        "```markdown\n# How it works\n\nAt start-up main reads the arguments, then calls the greeting module to build the text and print it.\n```".to_string()
    } else if system.contains("API and function documentation") {
        "# API\n\n## src/greet.rs\n\n- greet: builds the greeting text for one person from their name\n- farewell: builds the goodbye text\n".to_string()
    } else {
        "# CLI\n\nThe command takes a name as its first argument and prints a greeting for that person on the terminal.\n\n## Example\n\ndemo Ada prints a friendly hello.\n".to_string()
    }
}

fn mock() -> Mock {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let calls: Calls = Arc::new(Mutex::new(Vec::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let (c2, s2) = (calls.clone(), stop.clone());
    let handle = std::thread::spawn(move || {
        while !s2.load(Ordering::Relaxed) {
            let Ok((mut s, _)) = listener.accept() else {
                std::thread::sleep(std::time::Duration::from_millis(3));
                continue;
            };
            s.set_nonblocking(false).unwrap();
            let mut data: Vec<u8> = Vec::new();
            let mut chunk = [0u8; 16384];
            loop {
                let n = s.read(&mut chunk).unwrap_or(0);
                data.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&data).to_string();
                if let Some(split) = text.find("\r\n\r\n") {
                    let len = text[..split].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                    if data.len() >= split + 4 + len {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let request = String::from_utf8_lossy(&data).to_string();
            let (ctype, body) = if request.starts_with("GET ") {
                ("application/json", r#"{"data":[{"id":"tiny"}]}"#.to_string())
            } else {
                let json: serde_json::Value = serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
                let system = json["messages"][0]["content"].as_str().unwrap_or("").to_string();
                let user = json["messages"][1]["content"].as_str().unwrap_or("").to_string();
                let answer = answer_for(&system, &user);
                c2.lock().unwrap().push((system, user));
                let piece = serde_json::json!({"choices": [{"delta": {"content": answer}}]}).to_string();
                ("text/event-stream", format!("data: {piece}\n\ndata: [DONE]\n\n"))
            };
            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
            let _ = s.write_all(resp.as_bytes());
        }
    });
    Mock { base: format!("http://{addr}/v1"), calls, stop, handle: Some(handle) }
}

fn git(cwd: &Path, args: &[&str]) {
    assert!(Std::new("git").args(args).current_dir(cwd).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").status().unwrap().success());
}

fn project(m: &Mock) -> (TempDir, TempDir) {
    let home = tempfile::tempdir().unwrap();
    fs::write(
        home.path().join(".devrc.toml"),
        format!("[llm]\nprovider = \"mock\"\nmodel = \"tiny\"\n\n[providers.mock]\nkind = \"openai\"\nbase_url = \"{}\"\nlocal = true\n", m.base),
    )
    .unwrap();
    let proj = tempfile::tempdir().unwrap();
    let r = proj.path();
    git(r, &["init", "-q", "-b", "main"]);
    fs::create_dir_all(r.join("src")).unwrap();
    fs::write(r.join("Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.1.0\"\ndescription = \"A demo tool\"\n").unwrap();
    fs::write(r.join("src/main.rs"), "use clap::Parser;\n\nfn main() {\n    let name = std::env::args().nth(1).unwrap_or_default();\n    println!(\"{}\", greet::greet(&name));\n}\n").unwrap();
    fs::write(r.join("src/greet.rs"), "pub fn greet(name: &str) -> String {\n    format!(\"hello {name}, welcome to the demo tool\")\n}\n\npub fn farewell(name: &str) -> String {\n    format!(\"goodbye {name}, see you soon\")\n}\n").unwrap();
    fs::write(r.join("src/util.rs"), "pub fn shout(text: &str) -> String {\n    text.to_uppercase() + \"!\"\n}\n\npub fn whisper(text: &str) -> String {\n    text.to_lowercase() + \"...\"\n}\n").unwrap();
    (home, proj)
}

fn dev(home: &Path, cwd: &Path) -> Command {
    let mut c = Command::cargo_bin("dev").unwrap();
    c.env("DEV_HOME", home).env("NO_COLOR", "1").current_dir(cwd);
    c
}

fn text(out: &assert_cmd::assert::Assert) -> String {
    format!("{}\n{}", String::from_utf8_lossy(&out.get_output().stdout), String::from_utf8_lossy(&out.get_output().stderr))
}

#[test]
fn docs_writes_every_note_with_repaired_links() {
    let m = mock();
    let (home, proj) = project(&m);
    let r = proj.path();
    let out = dev(home.path(), r).args(["docs", "--yes"]).assert().success();
    let t = text(&out);
    for f in ["README.md", "docs/Architecture.md", "docs/How it works.md", "docs/API.md", "docs/CLI.md"] {
        assert!(r.join(f).exists(), "{f} missing:\n{t}");
    }
    let readme = fs::read_to_string(r.join("README.md")).unwrap();
    assert!(readme.starts_with("<!-- generated by dev docs"), "{readme}");
    assert!(readme.contains("[Architecture](docs/Architecture.md)") && !readme.contains("[["), "{readme}");
    assert!(readme.contains("then Nope."), "unknown links become plain text: {readme}");
    let arch = fs::read_to_string(r.join("docs/Architecture.md")).unwrap();
    assert!(arch.contains("[[API]]") && arch.contains("[[How it works]]") && arch.contains("and Ghost."), "{arch}");
    let how = fs::read_to_string(r.join("docs/How it works.md")).unwrap();
    assert!(!how.contains("```markdown") && how.contains("# How it works"), "{how}");
    // every wikilink in the written notes points at a note that exists
    let stems: Vec<String> = fs::read_dir(r.join("docs")).unwrap().flatten().map(|e| e.path().file_stem().unwrap().to_string_lossy().to_string()).collect();
    for f in ["Architecture", "How it works", "API", "CLI"] {
        let body = fs::read_to_string(r.join(format!("docs/{f}.md"))).unwrap();
        let mut rest = body.as_str();
        while let Some(i) = rest.find("[[") {
            let after = &rest[i + 2..];
            let j = after.find("]]").unwrap();
            let target = after[..j].split(['|', '#']).next().unwrap();
            assert!(stems.contains(&target.to_string()), "{f}.md links to [[{target}]] which does not exist");
            rest = &after[j + 2..];
        }
    }
    assert_eq!(m.summaries(), 3, "one summary per source file");
    assert!(t.contains("5 written"), "{t}");
}

#[test]
fn a_second_run_reads_the_cache_and_changes_nothing() {
    let m = mock();
    let (home, proj) = project(&m);
    dev(home.path(), proj.path()).args(["docs", "--yes"]).assert().success();
    let before = m.summaries();
    let out = dev(home.path(), proj.path()).args(["docs", "--yes"]).assert().success();
    assert_eq!(m.summaries(), before, "unchanged files are not summarised again");
    let t = text(&out);
    assert!(t.contains("3 remembered") && t.contains("0 written, 5 unchanged"), "{t}");
    // editing one file asks about that file only
    fs::write(proj.path().join("src/util.rs"), "pub fn shout(text: &str) -> String {\n    text.to_uppercase() + \"!!\"\n}\n\npub fn whisper(text: &str) -> String {\n    text.to_lowercase() + \"...\"\n}\n").unwrap();
    dev(home.path(), proj.path()).args(["docs", "--yes"]).assert().success();
    assert_eq!(m.summaries(), before + 1);
    dev(home.path(), proj.path()).args(["docs", "--yes", "--refresh"]).assert().success();
    assert_eq!(m.summaries(), before + 1 + 3, "--refresh asks about every file");
}

#[test]
fn hand_written_files_are_never_replaced_without_a_person_to_ask() {
    let m = mock();
    let (home, proj) = project(&m);
    fs::write(proj.path().join("README.md"), "# My own README\n\nWritten by hand.\n").unwrap();
    fs::create_dir_all(proj.path().join("docs")).unwrap();
    fs::write(proj.path().join("docs/API.md"), "# API\n\nmine\n").unwrap();
    let out = dev(home.path(), proj.path()).args(["docs", "--yes"]).assert().success();
    let t = text(&out);
    assert!(t.contains("kept your hand-written README.md") && t.contains("kept your hand-written docs/API.md"), "{t}");
    assert_eq!(fs::read_to_string(proj.path().join("README.md")).unwrap(), "# My own README\n\nWritten by hand.\n");
    assert_eq!(fs::read_to_string(proj.path().join("docs/API.md")).unwrap(), "# API\n\nmine\n");
    assert!(proj.path().join("docs/Architecture.md").exists(), "the other notes are still written");
    assert!(t.contains("3 written") && t.contains("2 kept"), "{t}");
}

#[test]
fn without_a_terminal_or_yes_it_refuses_instead_of_guessing() {
    let m = mock();
    let (home, proj) = project(&m);
    let out = dev(home.path(), proj.path()).arg("docs").assert().code(2);
    assert!(text(&out).contains("--yes"), "{}", text(&out));
    assert_eq!(m.total(), 0);
    assert!(!proj.path().join("docs").exists());
}

#[test]
fn dry_run_calls_no_model_and_writes_nothing() {
    let m = mock();
    let (home, proj) = project(&m);
    fs::write(proj.path().join("README.md"), "# mine\n").unwrap();
    let out = dev(home.path(), proj.path()).args(["docs", "--dry-run"]).assert().success();
    let t = text(&out);
    assert!(t.contains("3 source files") && t.contains("docs/Architecture.md (new file)") && t.contains("README.md (exists and was written by hand"), "{t}");
    assert_eq!(m.total(), 0);
    assert!(!proj.path().join("docs").exists());
}

#[test]
fn only_and_print_select_and_show_notes() {
    let m = mock();
    let (home, proj) = project(&m);
    let out = dev(home.path(), proj.path()).args(["docs", "--print", "--only", "api"]).assert().success();
    let t = text(&out);
    assert!(t.contains("----- docs/API.md -----") && t.contains("farewell"), "{t}");
    assert!(!proj.path().join("docs").exists(), "--print writes nothing");
    dev(home.path(), proj.path()).args(["docs", "--yes", "--only", "api", "--only", "how-it-works"]).assert().success();
    assert!(proj.path().join("docs/API.md").exists() && proj.path().join("docs/How it works.md").exists());
    assert!(!proj.path().join("docs/Architecture.md").exists() && !proj.path().join("README.md").exists());
    dev(home.path(), proj.path()).args(["docs", "--yes", "--only", "poster"]).assert().code(2);
}

#[test]
fn a_project_without_a_cli_gets_no_cli_note() {
    let m = mock();
    let (home, proj) = project(&m);
    fs::write(proj.path().join("src/main.rs"), "fn main() {\n    println!(\"hello from the demo tool\");\n    println!(\"and a second line\");\n}\n").unwrap();
    dev(home.path(), proj.path()).args(["docs", "--yes"]).assert().success();
    assert!(!proj.path().join("docs/CLI.md").exists() && proj.path().join("docs/API.md").exists());
    dev(home.path(), proj.path()).args(["docs", "--yes", "--only", "cli"]).assert().code(2);
}

#[test]
fn big_projects_have_their_summaries_merged_per_directory() {
    let m = mock();
    let (home, proj) = project(&m);
    fs::write(home.path().join(".devrc.toml"), format!("{}\n", fs::read_to_string(home.path().join(".devrc.toml")).unwrap()).replace("[llm]\n", "[llm]\ndocs_num_ctx = 3000\n")).unwrap();
    for d in 0..6 {
        fs::create_dir_all(proj.path().join(format!("src/mod{d}"))).unwrap();
        for f in 0..4 {
            fs::write(proj.path().join(format!("src/mod{d}/file{f}.rs")), format!("pub fn function_{d}_{f}(value: u32) -> u32 {{\n    value * {f} + {d} + 1000\n}}\n\npub fn other_{d}_{f}() -> u32 {{\n    {d} + {f}\n}}\n")).unwrap();
        }
    }
    let out = dev(home.path(), proj.path()).args(["docs", "--yes", "--only", "api"]).assert().success();
    let t = text(&out);
    assert!(t.contains("merged them per directory"), "{t}");
    assert!(m.calls.lock().unwrap().iter().any(|(s, _)| s.starts_with("You condense")));
    let synth_user = m.calls.lock().unwrap().iter().rev().find(|(s, _)| s.contains("API and function documentation")).unwrap().1.clone();
    assert!(synth_user.contains("src/mod0/ (4 files)"), "{synth_user}");
}
