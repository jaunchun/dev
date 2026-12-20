# dev

A developer command center for the terminal. Type `dev ship` and it **asks** what kind of version bump you want in a small box under your command, instead of failing or guessing. Same for every command that needs a choice.

```
 2 files  +130 -40  ■■■■■
╭──────────────────────────────────────────────────────╮
│ What kind of version bump is this? (now 0.1.0)       │
│                                                      │
│  1 small  │  2 patch  │  3 minor ★  │  4 major       │
│ • 0.1.0 → 0.2.0 · new features · recommended: 1 feat │
│                                                      │
│ ← → move options   ↵ select   esc cancel             │
╰──────────────────────────────────────────────────────╯
```

The box is drawn inline, so your scrollback stays intact; the answered question leaves one `✔` line behind. Arrow keys, Enter, number and letter hotkeys, and the mouse all work.

## What it does (v0.1.0)

| Command | |
|---|---|
| `dev ship` | bump version files, write the changelog, commit and tag, zip, optional GitHub/GitLab release, Docker image, `pil push` |
| `dev commit` | Conventional Commit message for the staged diff from an LLM, with review |
| `dev model` | big model picker across Ollama, LM Studio, llama.cpp, vLLM, your own LLM host, OpenAI, Anthropic, Gemini, OpenRouter, Groq, Mistral, DeepSeek, xAI, Together, with warnings when a model does not suit the job or your GPU |
| `dev open`, `status`, `todo`, `log`, `new` | open projects, see git and pil state, list TODOs (optionally ranked by an LLM), write commits into an Obsidian daily note, scaffold projects |
| `dev provider`, `key`, `theme`, `doctor`, `config` | providers, keychain keys, Lua themes, health check, config file |
| `dev` | inline launcher for all of the above |

Themes are Lua files in `~/.dev/themes`. `dev theme new mine` starts one.

## Install

```
cargo install --path .
dev doctor
```

Needs a Rust toolchain and a C compiler (Lua is compiled in; on Windows the MSVC build tools Rust already needs are enough). Built and tested with Rust 1.91 on Linux; **not yet tested on Windows**, see `docs/concepts/Windows Notes.md`.

## Docs

Read `docs/START-HERE.md`. Next steps are in `docs/NEXT-PHASE.md`. The full map is `docs/_Index.md` (open the `docs` folder as an Obsidian vault if you like).
