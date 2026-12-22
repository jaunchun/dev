# Testing

`cargo test` runs these layers (v0.2.0 counts):

1. **Unit tests** next to the code (202): popup key handling without a terminal, fuzzy scoring, theme parsing, sandboxing and hooks, diffstat parsing, bump math, Conventional Commit parsing, changelog rendering, version-file editing that keeps formatting, zip exclusions and permissions, redaction, provider resolution, model catalog merging, every fit rule, parsing and **streaming** of each provider's JSON, retry and backoff against a mock server, token estimation and calibration, diff budgeting, the docs engine with a fake model, the preset engine, config `set`, XDG paths, platform detection, key storage.
2. **End-to-end tests** (the real binary against temporary repos and mock servers, `DEV_HOME` pointing at a temp folder):
   - `tests/cli.rs` (17): `ship` flows, themes, `new` then `ship`, `status`, `log`, `config` including `set/get/unset`, `model --list` offline.
   - `tests/commit.rs` (6): first-commit prompt, lockfile never sent, normal prompt, JSON answer retried, only-lockfile change, Ollama prompt fits the window.
   - `tests/docs_cmd.rs` (8): `dev docs` writes five notes with repaired links, cache on the second run, hand-written files kept, dry run, `--only`, `--print`, merging for big projects.
   - `tests/ship_publish.rs` (15): tests-first ordering, publish dry runs, publish before zip, `dev ci init` for GitHub and GitLab. Fake `cargo`, `npm` and `python3` on PATH record every call, so nothing is really published. Unix only.
   - `tests/templates_cmd.rs` (11): every language is created and committed; generated projects are **built with the real toolchain** when it is installed (cargo, make/gcc, g++, python, node, go, javac, lua); custom presets and `--var`; save-from-project; the first-run screenshot cases; XDG; doctor.
3. **Docs tests** in `tests/docs.rs` (3): every `//! Doc:` pointer exists, every wikilink resolves to exactly one note, every command has a note.

Mock servers: `llm/http.rs` has a tiny in-process HTTP server for unit tests; the end-to-end files each carry one that routes by request (model list vs chat) and answers with streams.

## What the tests cannot see

The popup is verified by driving the real binary in a pseudo-terminal and reading the rendered screen (a throwaway Python harness in v0.1.0, not part of the repository; porting it to `tests/pty.rs` with `portable-pty` and `vt100` is in [[NEXT-PHASE]]). Streaming output into a real terminal was checked through the mock server, not by eye.

Not run: Windows ([[Windows Notes]]), a real Arch machine and `makepkg` ([[Linux Notes]]), a real Docker daemon, real publishing to crates.io/npm/PyPI (only dry-run wiring and shims), the Maven, .NET and CMake builds of the generated Java, C# and C++ projects (their files are checked for shape only; the C++ source is compiled with g++).
