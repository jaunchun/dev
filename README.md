# dev

A developer command center for the terminal. Type `dev ship` and it **asks** what kind of version bump you want in a small box under your command, instead of failing or guessing. Same for every command that needs a choice.

![dev terminal demo](.github/assets/demo-screenshot.png)

The box is drawn inline, so your scrollback stays intact; the answered question leaves one `✔` line behind. Arrow keys, Enter, number and letter hotkeys, and the mouse all work.

## What it does (v0.2.0)

| Command | |
|---|---|
| `dev ship` | tests first, bump version files, changelog, commit and tag, publish to crates.io/npm/PyPI (with dry runs), zip, optional GitHub/GitLab release, Docker image, `pil push` |
| `dev commit` | Conventional Commit message for the staged diff from an LLM, shown as it is written; knows about first commits, skips lockfiles |
| `dev docs` | README, architecture, how-it-works, API and CLI notes written by an LLM, reviewed file by file |
| `dev new`, `dev template` | 14 languages built in (rust, node, typescript, python, go, c, cpp, java, csharp, lua, bash, html...) and your own presets, or turn an existing project into one |
| `dev ci init` | a tag-triggered release workflow for GitHub Actions or GitLab CI |
| `dev model` | big model picker across Ollama, LM Studio, llama.cpp, vLLM, your own LLM host, OpenAI, Anthropic, Gemini, OpenRouter, Groq, Mistral, DeepSeek, xAI, Together, with warnings when a model does not suit the job or your GPU |
| `dev open`, `status`, `todo`, `log` | open projects, see git and pil state, list TODOs (optionally ranked by an LLM), write commits into an Obsidian daily note |
| `dev provider`, `key`, `theme`, `doctor`, `config` | providers, API keys, Lua themes (with time-of-day hooks), health check with install hints, config file (`dev config set llm.num_ctx 16384`) |
| `dev` | inline launcher for all of the above |

Themes are Lua files in `~/.dev/themes`. `dev theme new mine` starts one.

## Install

using cargo:
```
cargo install jaunchun-dev
```
or manualy
```
./install.sh            # Linux, macOS: builds, installs into ~/.local, adds bash/zsh/fish completions
cargo install --path .  # anywhere
dev doctor
```

Needs a Rust toolchain and a C compiler (Lua is compiled in; on Windows the MSVC build tools Rust already needs are enough). On Arch: `sudo pacman -S --needed rust base-devel git`, or `cd packaging/arch && makepkg -si`. Tested on Linux (Ubuntu); **not yet tested on Windows or on a real Arch install**: see `docs/concepts/Windows Notes.md` and `docs/concepts/Linux Notes.md`.

## Docs

Read `docs/START-HERE.md`. Next steps are in `docs/NEXT-PHASE.md`. The full map is `docs/_Index.md` (open the `docs` folder as an Obsidian vault if you like).

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for development and pull request guidance, including AI-use disclosure.
