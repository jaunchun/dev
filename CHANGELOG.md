# Changelog

Every entry says what changed and **how** it was done.

## [0.1.0] - 2026-12-20

First code release. The earlier `dev-prompt-v0.1.0` was a written spec with no code; this is a rebuild around your notes on it.

### Added

- **Inline popups for every missing choice** (select, multi-select, text, confirm, fuzzy list).
  How: a ratatui inline viewport (`src/ui/popup.rs`) draws the box at the cursor without the alternate screen, so scrollback survives; a `Prompt` trait keeps key handling testable without a terminal; commands call `ui::select` and friends only when a flag is missing and `ctx.interactive` is true, otherwise they exit 2 naming the flags.
- **Diffstat strip (files, +added, -deleted, five squares) above popups.**
  How: `git diff --shortstat` parsed by `DiffStat::parse_shortstat`; `dev ship` diffs against the last tag, `dev commit` against the index; position set by `ui.diffstat`.
- **Themes as Lua files with docs.**
  How: `mlua` with Lua 5.4 compiled in; a theme returns a table (or a function receiving `env`) and overrides only the keys it names on top of the default; sandboxed to string/table/math with no file loading, a step limit and a memory cap; `dev theme new/preview/check/use`.
- **`dev ship` with a bump popup that shows the next version and a recommendation.**
  How: Conventional Commit parsing of commits since the last `v*` tag decides the star; steps are a checkbox popup including Dry run (not mixed into the bump list); only touched files go into the release commit.
- **Model picker for 14 providers with fit warnings.**
  How: one OpenAI-compatible client plus Ollama, Anthropic and Gemini clients; live model lists fetched in parallel threads and cached, merged over a bundled table (`data/models.json`); `fit::check` compares model and task (context, VRAM from `nvidia-smi`, size class, reasoning, vision, price, cloud) and suggests a better installed model.
- **Your LLM host as a provider (`llmhost`).**
  How: treated as OpenAI-compatible with no default URL; `dev provider add llmhost` asks for the URL and lists its models as a test. Assumptions are in `docs/integrations/llmhost contract.md`.
- **pil integration.**
  How: shell-out to the `pil` binary when a project has `.pil`: `pil status` in `dev status`, `pil push` as a ship step, `pil init` in `dev new`. Assumptions are in `docs/integrations/pil contract.md`.
- **Editor, GitHub/GitLab, Docker, Obsidian, cargo/npm/pip integrations.**
  How: external tools are run, never linked; each feature switches itself off when its tool is missing. Package-manager support is version syncing only (formatting-preserving edits through `toml_edit`).
- **`dev commit`, `open`, `status`, `todo`, `log`, `new`, `doctor`, `config`, `key`, completions, launcher.**
  How: one file per command in `src/commands/`, helpers shared; secrets are redacted from diffs before any model sees them; API keys live in the OS keychain or environment variables.
- **A docs vault whose consistency is tested.**
  How: every source file starts with a `//! Doc:` pointer; `tests/docs.rs` fails on a missing pointer target, a broken wikilink, a duplicate note name or an undocumented command.

### Known gaps

Windows untested; full-screen dashboard, `dev docs`, `dev ask`, publish steps, streaming responses: see `docs/NEXT-PHASE.md`.
