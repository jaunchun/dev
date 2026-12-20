# Next phase (v0.2.0) handoff

Written so you can start a fresh chat or carry on alone. Read [[START-HERE]] first, then work down this list. Each item says what to build, where it plugs in, and how you know it is done.

## 0. Verify before building (30 minutes, do this first)

| Check | How | If it fails |
|---|---|---|
| Windows and PowerShell work | Follow [[Windows Notes]] | Fix in `ui/popup.rs` (inline viewport) or `integrations/mod.rs` (command shims) |
| pil contract holds | Run `pil status` and `pil push` in a pil project, compare with [[pil contract]] | Adjust `integrations/pil.rs` only |
| LLM host speaks the OpenAI protocol | `dev provider add llmhost`, then `dev provider test llmhost` | If it differs, add a client in `src/llm/` like `ollama.rs`; see [[llmhost contract]] |
| Your real Ollama works with the picker | `dev model` with Ollama running: installed models should show `● ready` | Check `llm/ollama.rs` parsing against `curl localhost:11434/api/tags` |

## 1. `dev docs` (the placeholder command)

Generate README, architecture overview, API and function docs, CLI docs and "how it works" for the current project, as notes in `docs/`.
- New file `src/commands/docs.rs`; replace the `Cmd::Docs` stub arm in `commands/mod.rs`.
- Reuse `gate::run` with a new `Task::docs()` in `llm/fit.rs` (long context needed, quality over speed, so reasoning models are fine).
- Walk the project with the same filters as `todo::scan` and `zipper::collect`; chunk by file; summarise per file, then synthesise.
- Never overwrite without showing a diff: popup `Write / Show diff / Skip` per file.
- `dev ship` should offer a "regenerate docs first" step once this exists (add it in `choose_steps`).
- Done when: running it on `dev` itself produces notes whose wikilinks pass `tests/docs.rs`.

## 2. Full-screen dashboard for bare `dev`

You asked for a TUI when you type `dev`. v0.1.0 ships the inline launcher ([[launcher]]).
- Alternate-screen ratatui app: projects on the left (from `project::discover`), details on the right (reuse `commands::status::gather`, make it `pub`), actions below.
- Enter on an action leaves the alternate screen and runs that command in that project's folder.
- Keep the inline launcher for non-wide terminals and for `dev --inline`.
- Reuse `Theme`; add keys `panel`, `panel_title` to [[Theme Reference]].

## 3. Publish steps for CI and package managers

Version syncing for `Cargo.toml`, `package.json` and `pyproject.toml` already works ([[project]]). Missing:
- Optional ship steps: run the project's tests first (`cargo test`, `npm test`, `pytest`), `cargo publish`, `npm publish`, `twine upload`. Each is a `Check` in `choose_steps` and a `ShipSteps` field.
- `dev ci init`: write `.github/workflows/release.yml` or `.gitlab-ci.yml` that builds on tag push.
- Done when: a dry run lists the steps and a real run on a throwaway repo works with `--dry-run` publish flags of each tool.

## 4. Deeper pil integration

- If a project has `.pil` but no `.git`, `dev ship` currently has no history, so no recommendation and no tag. Teach [[integration-pil]] to read `pil log` (needs a stable output format; ask for a `--json` flag in pil).
- `dev status`: show `pil status` per project, not only the current one.
- `dev open`: show whether the pil host has newer commits.

## 5. Other things you code with me

v0.1.0 integrates pil, your LLM host, and your Obsidian vault. These are natural next hooks but I did not have their command contracts, so I did not guess:
- CODEZY: `dev open --with codezy` or a `dev codezy` hand-off, plus sharing the model setting (both default to the same Ollama coder model).
- Code Learn (`clx`): a `dev learn` shortcut.
- Your Obsidian glossary vault: link `dev log` entries to glossary notes.

## 6. Quality of life

- Streaming responses so `dev commit` shows text as it arrives (needs SSE parsing in `llm/openai_compat.rs`, line-delimited JSON in `ollama.rs`).
- Retry with backoff on HTTP 429 and 5xx in `llm/http.rs`.
- Token counting instead of the characters-divided-by-three estimate in `llm/fit.rs`.
- `dev config set key value` using `config::set_value`.
- Lua themes: a `hooks` table (for example a function that picks colours from the time of day).

## Known weak spots to be aware of

- The bundled model table in `data/models.json` goes stale; live lists correct existence, context and local size but not price. See [[catalog]].
- `small` and `patch` are the same bump arithmetic and differ only in intent ([[Bump Types]]). Decide whether you want them merged.
- `ship` pushes only the tag for releases, never the branch ([[dev ship]]).

## Release checklist for v0.2.0

`dev ship --minor` in the dev repo, check `CHANGELOG.md` has "How:" lines for every entry (that is the house style here), update this note, zip as `dev-v0.2.0.zip`.
