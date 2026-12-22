# Start here

Read this one note and you can work on `dev` without opening the codebase first. Everything else in `docs/` is reference you reach through [[_Index]].

## What dev is

A single Rust binary, `dev`, that you run from any terminal. It does the repetitive developer chores (versioning, release zips, commit messages, opening projects) and it **asks you instead of failing** when you leave a choice out. The questions appear as small rounded boxes drawn *inline* under your command, so your scrollback stays intact (see [[Popup Rules]]).

The idea behind it, and what that means for choosing a model, is in [[Main Idea]].

## The five ideas that explain the whole codebase

1. **Missing choice means popup.** A command that needs a decision checks its flags first. If the flag is there it never asks. If it is missing and the terminal is interactive it opens a popup. If it is missing and the terminal is not interactive it exits with code 2 and a message naming the flags. The popup engine is [[ui-popup]].
2. **Commands are thin.** Each file in `src/commands/` is one command: parse args, ask for what is missing, call helpers, print. The helpers (`git`, `project`, `zipper`, `llm/*`, `integrations/*`) hold the logic and have unit tests. See [[commands]].
3. **Themes are Lua files.** Every colour, border and symbol comes from a [[ui-theme]] struct that a `.lua` file can override one key at a time. See [[Writing a Theme]].
4. **Providers are data.** Anthropic, OpenAI, Ollama, your own LLM host and the rest are rows in one table plus an optional `[providers.<id>]` override in the config. One client speaks the OpenAI-compatible protocol and covers most of them. See [[providers]] and [[Provider Resolution]].
5. **Models are checked against the job.** Before dev sends your diff to a model it compares the model with the task and your GPU and warns, with a suggestion. See [[fit]] and [[Model Fit Warnings]].

## Repository map

```
Cargo.toml  VERSION  CHANGELOG.md  README.md
data/       models.json (bundled model table)  devrc.example.toml
themes/     default.lua midnight.lua light.lua mono.lua   (embedded in the binary)
src/
  main.rs cli.rs ctx.rs config.rs error.rs platform.rs   entry, clap, shared context, config file, exit codes, OS differences
  ui/         popup.rs theme.rs fuzzy.rs diffstat.rs ansi.rs   the inline popup engine
  commands/   ship commit docs ci template new open status todo log model provider key theme_cmd doctor config_cmd launcher gate util
  llm/        providers catalog fit hardware keys tokens http openai_compat ollama anthropic gemini
  integrations/ pil forge docker editors vault publish
  git.rs project.rs conventional.rs bump.rs changelog.rs zipper.rs redact.rs diffprep.rs docsgen.rs templates.rs
tests/        cli commit docs_cmd ship_publish templates_cmd (end-to-end)  docs (doc pointers and wikilinks)
install.sh  packaging/arch/PKGBUILD
docs/         this vault
```

Every source file starts with `//! Doc: <path>` pointing at its note. A test fails if the path is wrong. Code has almost no comments on purpose: the notes carry the explanations.

## How one command runs

`main` parses arguments with clap, loads [[ctx]] (config, theme, whether the terminal is interactive), then calls `commands::dispatch`. Bare `dev` opens [[launcher]]. Errors travel as `anyhow::Error`; the exit code comes from [[error]] ([[Exit Codes]]).

## Add a command in five steps

1. Create `src/commands/thing.rs` with an `Args` struct (clap `Args`) and `pub fn run(args: &ThingArgs, ctx: &Ctx) -> Result<()>`. First line of the file: `//! Doc: docs/commands/dev thing.md`.
2. Add `pub mod thing;` to `src/commands/mod.rs` and a match arm in `dispatch`.
3. Add a variant to `Cmd` in `src/cli.rs`.
4. Ask for missing choices with `ui::select`, `ui::confirm`, `ui::multi`, `ui::input` or `ui::fuzzy_pick`. Check `ctx.interactive` first and return `usage(...)` otherwise ([[Popup Rules]]).
5. Write `docs/commands/dev thing.md`, add it to [[_Index]], add an end-to-end test in `tests/cli.rs`.

If the command sends code to a model, call `commands::gate::run` first ([[model-gate]]) and `redact::redact` on the text ([[redact]]).

## Add a provider, a theme key, a config key

- Provider that speaks an existing protocol: a row in `BUILTIN` in `llm/providers.rs`, and optionally models in `data/models.json`. A new protocol needs a client file in `src/llm/` implementing the `LlmProvider` trait. See [[providers]].
- Theme key: a field in `Theme` plus a line in `apply()` in `ui/theme.rs`, a line in `themes/default.lua` and a row in [[Theme Reference]].
- Config key: a field in the matching struct in `config.rs`, its default, a line in `data/devrc.example.toml` and a row in [[Config Reference]]. `dev config set` finds it by itself.
- Language preset: a row in `BUILTINS` in `templates.rs` and a row in [[Presets]]; a test already checks that every built-in renders and that the ids are unique.

## Run, test, ship

```
cargo build            # needs a C compiler (Lua is compiled in); on Windows the MSVC build tools Rust already needs are enough
cargo test             # unit tests, end-to-end tests, docs consistency
cargo install --path . # puts `dev` on your PATH (or ./install.sh, which also installs shell completions)
dev doctor             # first thing to run on a new machine
```

More in [[Testing]]. To release dev itself: `dev ship --minor` (it ships itself).

## Known limits in v0.2.0

- Developed and tested on Linux (Ubuntu) in a pseudo-terminal and by the test-suite. **Not yet run on Windows or on a real Arch install.** The checklists are in [[Windows Notes]] and [[Linux Notes]].
- The pil and LLM-host integrations are built from what the notes say about those tools, not from their source. The assumptions are written down in [[pil contract]] and [[llmhost contract]]; verify them first.
- No full-screen dashboard yet: bare `dev` shows an inline launcher. `dev ask` is a placeholder.
- Publishing exists (`dev ship` steps, [[dev ci]]) but has only been exercised through dry-run wiring and fake tools, never against the real registries.

What changed in this release and why: [[Context Windows]] (the first-commit bug), [[Streaming and Retries]], [[Presets]] and [[Writing a Preset]], [[Linux Notes]]. Continue with [[NEXT-PHASE]].
