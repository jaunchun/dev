//! End-to-end tests for `dev commit` against a mock OpenAI-compatible server.
//! They cover the first-commit bug: a repository with no commits, a huge lockfile and a small model.
use assert_cmd::Command;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command as Std;
use std::thread::JoinHandle;
use tempfile::TempDir;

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

/// A mock LLM server. GET requests (model lists, health checks) get a model list that suits both OpenAI-style and
/// Ollama-style clients; every POST gets the next canned answer, streamed. Returns the raw POST requests.
fn mock_server(ollama: bool, answers: Vec<&'static str>) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let mut seen = Vec::new();
        let mut answers = answers.into_iter();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut next = answers.next();
        while next.is_some() && std::time::Instant::now() < deadline {
            let Ok((mut s, _)) = listener.accept() else {
                std::thread::sleep(std::time::Duration::from_millis(5));
                continue;
            };
            s.set_nonblocking(false).unwrap();
            let mut data: Vec<u8> = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let n = s.read(&mut chunk).unwrap_or(0);
                data.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&data).to_string();
                if let Some(split) = text.find("\r\n\r\n") {
                    let len = text[..split]
                        .lines()
                        .find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                        .unwrap_or(0);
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
                ("application/json", r#"{"data":[{"id":"tiny"}],"models":[{"name":"tiny","size":1000000000,"details":{"parameter_size":"7B"}}]}"#.to_string())
            } else {
                seen.push(request);
                let answer = next.take().unwrap();
                next = answers.next();
                if ollama {
                    let line = serde_json::json!({"message": {"content": answer}, "done": false}).to_string();
                    ("application/x-ndjson", format!("{line}\n{{\"message\":{{\"content\":\"\"}},\"done\":true,\"prompt_eval_count\":50,\"eval_count\":3}}\n"))
                } else {
                    let piece = serde_json::json!({"choices": [{"delta": {"content": answer}}]}).to_string();
                    ("text/event-stream", format!("data: {piece}\n\ndata: [DONE]\n\n"))
                }
            };
            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
            let _ = s.write_all(resp.as_bytes());
        }
        seen
    });
    (format!("http://{addr}"), handle)
}

fn mock_llm(answers: Vec<&'static str>) -> (String, JoinHandle<Vec<String>>) {
    let (base, h) = mock_server(false, answers);
    (format!("{base}/v1"), h)
}

fn setup(base_url: &str) -> (TempDir, TempDir) {
    let home = tempfile::tempdir().unwrap();
    fs::write(
        home.path().join(".devrc.toml"),
        format!("[llm]\nprovider = \"mock\"\nmodel = \"tiny\"\n\n[providers.mock]\nkind = \"openai\"\nbase_url = \"{base_url}\"\nlocal = true\n"),
    )
    .unwrap();
    let proj = tempfile::tempdir().unwrap();
    git(proj.path(), &["init", "-q", "-b", "main"]);
    (home, proj)
}

fn dev(home: &Path, cwd: &Path) -> Command {
    let mut c = Command::cargo_bin("dev").unwrap();
    c.env("DEV_HOME", home).env("NO_COLOR", "1").current_dir(cwd);
    c
}

fn write_project(root: &Path) {
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.1.0\"\ndescription = \"A demo tool for testing\"\n").unwrap();
    let lock: String = (0..3000).map(|i| format!("name = \"LOCKFILE_MARKER_{i}\"\nchecksum = \"{:064x}\"\n", i)).collect();
    fs::write(root.join("Cargo.lock"), lock).unwrap();
    fs::write(root.join("README.md"), "# demo\n\nA demo tool that greets people.\n").unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {\n    println!(\"hello from demo\");\n}\n").unwrap();
    fs::write(root.join("src/greet.rs"), "pub fn greet(name: &str) -> String {\n    format!(\"hi {name}\")\n}\n").unwrap();
}

fn body_of(request: &str) -> String {
    request.split("\r\n\r\n").nth(1).unwrap_or("").to_string()
}

#[test]
fn a_first_commit_gets_the_initial_commit_instructions_and_never_sees_the_lockfile() {
    let (base, handle) = mock_llm(vec!["feat: initial commit of a demo greeting tool\n\n- cli: main entry point that prints a greeting\n- greet: builds the greeting text"]);
    let (home, proj) = setup(&base);
    write_project(proj.path());
    git(proj.path(), &["add", "-A"]);
    let out = dev(home.path(), proj.path()).args(["commit", "--print"]).assert().success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(stdout.contains("feat: initial commit of a demo greeting tool"), "{stdout}\n{stderr}");
    assert!(stdout.contains("- greet: builds the greeting text"), "{stdout}");
    let request = body_of(&handle.join().unwrap()[0]);
    let json: serde_json::Value = serde_json::from_str(&request).unwrap();
    let system = json["messages"][0]["content"].as_str().unwrap();
    let user = json["messages"][1]["content"].as_str().unwrap();
    assert!(system.contains("FIRST commit of a new git repository"), "{system}");
    assert!(user.starts_with("This is the FIRST commit of a new repository."), "{user}");
    assert!(user.contains("Project: ") && user.contains("Description: A demo tool for testing"), "{user}");
    assert!(user.contains("src/main.rs") && user.contains("hello from demo") && user.contains("greets people"), "{user}");
    assert!(!user.contains("LOCKFILE_MARKER"), "the lockfile must not be sent");
    assert!(user.contains("Generated files (contents not shown): Cargo.lock"), "{user}");
    assert!(stdout.contains("first commit") || stderr.contains("first commit"), "{stdout}\n{stderr}");
}

#[test]
fn later_commits_use_the_normal_instructions_with_recent_subjects() {
    let (base, handle) = mock_llm(vec!["feat(greet): add a farewell"]);
    let (home, proj) = setup(&base);
    write_project(proj.path());
    git(proj.path(), &["add", "-A"]);
    git(proj.path(), &["commit", "-q", "-m", "feat: initial commit of demo"]);
    fs::write(proj.path().join("src/greet.rs"), "pub fn greet(name: &str) -> String {\n    format!(\"hi {name}\")\n}\npub fn bye(name: &str) -> String {\n    format!(\"bye {name}\")\n}\n").unwrap();
    git(proj.path(), &["add", "-A"]);
    dev(home.path(), proj.path()).args(["commit", "--print"]).assert().success();
    let json: serde_json::Value = serde_json::from_str(&body_of(&handle.join().unwrap()[0])).unwrap();
    let system = json["messages"][0]["content"].as_str().unwrap();
    let user = json["messages"][1]["content"].as_str().unwrap();
    assert!(!system.contains("FIRST commit") && system.contains("Conventional Commits"), "{system}");
    assert!(user.contains("Recent commit subjects (for style):\nfeat: initial commit of demo"), "{user}");
    assert!(user.contains("+pub fn bye") && user.contains("src/greet.rs (+3 -0)"), "{user}");
}

#[test]
fn a_json_answer_is_rejected_and_the_model_is_asked_again() {
    let (base, handle) = mock_llm(vec!["{\n  \"diff\": \"diff --git a/Cargo.toml b/Cargo.toml\"\n}", "feat: initial commit of a demo tool"]);
    let (home, proj) = setup(&base);
    write_project(proj.path());
    git(proj.path(), &["add", "-A"]);
    let out = dev(home.path(), proj.path()).args(["commit", "--print"]).assert().success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(stdout.contains("feat: initial commit of a demo tool") && !stdout.contains("\"diff\""), "{stdout}");
    let seen = handle.join().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(body_of(&seen[1]).contains("not a commit message"), "the retry must carry the reminder");
}

#[test]
fn a_huge_lockfile_alone_no_longer_drowns_the_real_change() {
    let (base, handle) = mock_llm(vec!["fix(greet): say hello properly"]);
    let (home, proj) = setup(&base);
    write_project(proj.path());
    git(proj.path(), &["add", "-A"]);
    git(proj.path(), &["commit", "-q", "-m", "feat: initial commit of demo"]);
    let lock: String = (0..3000).map(|i| format!("name = \"LOCKFILE_MARKER_{i}b\"\nchecksum = \"{:064x}\"\n", i + 1)).collect();
    fs::write(proj.path().join("Cargo.lock"), lock).unwrap();
    fs::write(proj.path().join("src/greet.rs"), "pub fn greet(name: &str) -> String {\n    format!(\"hello {name}\")\n}\n").unwrap();
    git(proj.path(), &["add", "-A"]);
    dev(home.path(), proj.path()).args(["commit", "--print"]).assert().success();
    let json: serde_json::Value = serde_json::from_str(&body_of(&handle.join().unwrap()[0])).unwrap();
    let user = json["messages"][1]["content"].as_str().unwrap();
    assert!(user.contains("+    format!(\"hello {name}\")"), "{user}");
    assert!(!user.contains("LOCKFILE_MARKER"), "lockfile text leaked into the prompt");
    assert!(user.contains("Generated files (contents not shown): Cargo.lock (+"), "{user}");
}

#[test]
fn only_a_lockfile_changed_still_produces_a_prompt() {
    let (base, handle) = mock_llm(vec!["chore(deps): update cargo lockfile"]);
    let (home, proj) = setup(&base);
    write_project(proj.path());
    git(proj.path(), &["add", "-A"]);
    git(proj.path(), &["commit", "-q", "-m", "feat: initial commit of demo"]);
    fs::write(proj.path().join("Cargo.lock"), "name = \"changed\"\n").unwrap();
    git(proj.path(), &["add", "-A"]);
    let out = dev(home.path(), proj.path()).args(["commit", "--print"]).assert().success();
    assert!(String::from_utf8_lossy(&out.get_output().stdout).contains("chore(deps)"));
    let json: serde_json::Value = serde_json::from_str(&body_of(&handle.join().unwrap()[0])).unwrap();
    assert!(json["messages"][1]["content"].as_str().unwrap().contains("only generated files changed"));
}

#[test]
fn an_ollama_sized_prompt_always_fits_the_requested_context_window() {
    // The reported bug: 24000 characters (about 8000 tokens) into an 8192-token window cut the instructions off.
    let (base, handle) = mock_server(true, vec!["feat: x"]);
    let addr = base.trim_start_matches("http://").to_string();
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join(".devrc.toml"), format!("[llm]\nprovider = \"ollama\"\nmodel = \"tiny\"\nmax_diff_chars = 100000\n\n[providers.ollama]\nbase_url = \"http://{addr}\"\n")).unwrap();
    let proj = tempfile::tempdir().unwrap();
    git(proj.path(), &["init", "-q", "-b", "main"]);
    git(proj.path(), &["commit", "-q", "--allow-empty", "-m", "chore: start"]);
    for i in 0..40 {
        let body: String = (0..400).map(|j| format!("let v_{i}_{j} = compute({j}) + other_function_call({i}, {j});\n")).collect();
        fs::write(proj.path().join(format!("f{i}.rs")), body).unwrap();
    }
    git(proj.path(), &["add", "-A"]);
    let out = dev(home.path(), proj.path()).args(["commit", "--print"]).assert().success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(stdout.contains("feat: x"), "{stdout}");
    let request = handle.join().unwrap().remove(0);
    let json: serde_json::Value = serde_json::from_str(&body_of(&request)).unwrap();
    assert_eq!(json["options"]["num_ctx"], 8192);
    let prompt = format!("{}{}", json["messages"][0]["content"].as_str().unwrap(), json["messages"][1]["content"].as_str().unwrap());
    let tokens = prompt.len() / 3; // pessimistic: 3 characters per token
    assert!(tokens < 8192 - 400, "prompt of about {tokens} tokens would not fit the 8192 window");
    let user = json["messages"][1]["content"].as_str().unwrap();
    for i in [0, 13, 39] {
        assert!(user.contains(&format!("f{i}.rs")), "f{i}.rs should still be represented");
    }
    assert!(stdout.contains("every file is included") || String::from_utf8_lossy(&out.get_output().stderr).contains("every file is included"));
}
