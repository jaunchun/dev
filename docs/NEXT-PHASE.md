# Next phase (v0.3.0) handoff

Written so you can start a fresh chat or carry on alone. Read [[START-HERE]] first, then work down this list. Each item says what to build, where it plugs in, and how you know it is done. What v0.2.0 did is in `CHANGELOG.md`.

## 0. Verify before building

| Check | How | If it fails |
|---|---|---|
| Streaming against your real Ollama | `dev commit` in a repo with a change: text should appear line by line | The tests use mock servers. Compare with `curl localhost:11434/api/chat -d '{"model":"qwen2.5-coder:7b","messages":[{"role":"user","content":"hi"}],"stream":true}'` and adjust `apply_stream_line` in `llm/ollama.rs` |
| First-commit message quality | `dev new x --tpl rust`, delete `.git`, `git init`, `git add -A`, `dev commit` | If the 7B model still rambles: see item 1 below (structured output) |
| `dev docs` on dev itself | `dev docs --dry-run`, then `dev docs --only api` with your model | Prompts are in `docsgen::note_system` and `SYSTEM_FILE`; context size is `llm.docs_num_ctx` |
| Arch install | `./install.sh`, `dev doctor`, then `cd packaging/arch && makepkg -si` | `PKGBUILD` was written from the conventions, never run; fix paths and `depends` there. `docs/concepts/Linux Notes.md` is the checklist |
| Real publish rehearsal | in a throwaway crate: `dev ship --patch --publish-dry-run` | `integrations/publish.rs` (commands) and `commands/ship.rs` (order) |
| Windows and PowerShell | [[Windows Notes]] | `ui/popup.rs`, `integrations/mod.rs` |
| pil and LLM-host contracts | [[pil contract]], [[llmhost contract]] | adjust the integration file only |

## 1. Structured commit messages (removes the failure class from the screenshot)

Ollama can force a JSON shape (`"format": {JSON schema}`), OpenAI-compatible servers have `response_format`. Ask for `{type, scope, description, body[]}` and assemble the message in code: a small model then cannot answer with a diff or prose. Add a `format` field to `ChatRequest`, send it in `ollama::request_body`, keep `looks_malformed` as the fallback for servers without support, then build the subject in `commit.rs`. Done when `tests/commit.rs` has a mock that returns the structured form and the message is still valid when the model adds extra words around it.

## 2. Full-screen dashboard for bare `dev`

Still open from v0.2.0 (you chose publish steps and docs first). Alternate-screen ratatui app: projects on the left (`project::discover`), details on the right (`commands::status::gather`, make it `pub`), actions below. Enter leaves the alternate screen and runs the command in that project. Keep the inline launcher for narrow terminals and `dev --inline`. Reuse `Theme`; add `panel`, `panel_title` keys to [[Theme Reference]].

## 3. Presets: sharing and after-create commands

- `dev new x --tpl github:user/repo` or a git URL: clone a preset folder (read `template.toml`, ignore `.git`). Ask before running anything.
- `after = ["npm install"]` in `template.toml`, shown and confirmed before it runs (never silent: a preset can come from the internet).
- `dev template export ID` (zip) and `import`.
- Ids for more languages (kotlin, zig, swift, php, ruby, godot) are one row each in `templates::BUILTINS`; keep every new one buildable and add its toolchain to `tests/templates_cmd.rs`.

## 4. CI recipes for the other languages

`dev ci init` only knows Rust, Node and Python ([[dev ci]]). Add Go (`go test`, `go build`, cross-compile matrix), C/C++ (CMake, ctest) and Java (Maven) to `commands/ci.rs::Ecos` with `render_*` branches and the YAML-parse tests.

## 5. Linux keychain through the Secret Service (optional)

Keys are in a mode-600 file on Linux ([[keys]]). Add an optional cargo feature using the `keyring` crate's Secret Service backend (needs `libdbus`; on Arch the `dbus` package) and make `pick_store` prefer it when `DEV_KEY_STORE=keychain`. Test on a desktop with GNOME Keyring or KWallet.

## 6. `dev docs` follow-ups

- Regenerate only the notes whose inputs changed (cache a hash of the digest per note).
- One API note per module for big projects instead of one long file.
- A `--check` mode that fails (exit 1) when the generated docs are stale: useful in CI.
- Use the structured-output trick from item 1 for the per-file summaries.

## 7. Integrations you mentioned

- CODEZY, `clx` (Code Learn) and your Obsidian glossary vault: `dev open` could list them as projects; `dev log` could write into the vault ([[integration-vault]]). Ask which of these you want first.
- `dev ask`: a one-shot question about the current project using the same summaries `dev docs` caches (so it needs no extra indexing).

## 8. Smaller things noticed

- `dev commit --split`: propose several commits when the staged change is unrelated pieces.
- `dev status` could show unpushed commits and the latest CI result.
- Windows: PowerShell completions install script (`install.ps1`) to mirror `install.sh`.
- A permanent PTY test (`tests/pty.rs`, `portable-pty` + `vt100`) for the popup, see [[Testing]].
