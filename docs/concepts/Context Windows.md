# Context windows, prompt sizes and the first-commit bug

A model reads a limited number of tokens at once, its **context window**. Anything beyond it is dropped. Where it is dropped from matters:

- Ollama keeps the **end** of a too-long prompt and silently discards the **beginning**. The beginning is where the instructions are ("write a Conventional Commit, output only the message"). A model that lost its instructions does whatever the text suggests, for example it continues a diff or answers with JSON.
- Ollama's default window is small, and dev asks for `llm.num_ctx` tokens (default 8192).

## What went wrong in v0.1.0

`dev commit` on a repository with no commits sent the whole project as one diff, sorted by path, and cut it at 24000 characters. That is about 8000 tokens, which together with the instructions did not fit in 8192, so Ollama cut the instructions off. The first 24000 characters were also mostly `Cargo.lock`, so the model saw nothing but checksums and invented a diff of its own. The answer on screen, a JSON object with a made-up `"diff"`, is exactly what you get from a model that has seen data and no instructions.

## How v0.2.0 prevents it

1. **Lockfiles and generated files are never sent** (`Cargo.lock`, `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml`, `poetry.lock`, `uv.lock`, `go.sum`, `*.min.js`, `*.map`, `*.svg`...). They are listed with their line counts so the model knows they changed ([[diffprep]]).
2. **Every file gets a fair share.** A token budget is divided so that small files are kept whole and large ones split the rest equally. One huge file can no longer push the others out.
3. **The prompt is sized to the window.** For Ollama the budget is `llm.num_ctx` minus the instructions, the answer and a margin. The same number is sent to Ollama as `num_ctx`, so what dev counts is what the server allows.
4. **The first commit of a repository has its own prompt**: project name, description, file list, README and the start of each file, with instructions to write `feat: initial commit of <what it is>` and a short body ([[dev commit]]).
5. **A wrong-looking answer is retried once** (JSON, a diff, a first line over 120 characters), with a reminder appended.

## Counting tokens

[[tokens]] estimates tokens from the text without a tokenizer (words, digits, punctuation and whitespace are counted differently; close to real tokenizers within roughly 20%). Providers report the real prompt size after each streamed call; dev keeps a per-model correction factor in `~/.dev/token-calibration.json` and applies it, so the estimate improves with use.

## When you change a model or window

- Bigger window: `dev config set llm.num_ctx 16384` (needs more memory on your GPU).
- Cloud providers have large windows; `llm.max_diff_chars` still caps what is sent.
- `dev docs` uses `llm.docs_num_ctx` (default 16384) because it sends far more text.
