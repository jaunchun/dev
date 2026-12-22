# dev commit

Write a Conventional Commit message for the staged changes with an LLM, show it as it is written, and commit when you agree.

```
dev commit [-a|--all] [--model PROVIDER/MODEL] [--print]
```

## Flow

1. Needs a git repository ([[git]]).
2. **Clean tree?** If nothing changed since the last commit it says so and names that commit: `nothing to commit, the working tree is clean (the last commit is "chore: initial commit")`. It does not ask whether to stage anything. (`dev new` already makes the first commit for you, which is why a brand-new project has nothing to commit; v0.1.0 asked "Stage all changes?" and then failed with a confusing message.)
3. **Changes but nothing staged?** A popup asks to stage all (`git add -A`), or exit 2 when not interactive. `--all` stages first. Files that dev never sends (`.env*`, `*.pem`, `*.key`) are ignored when deciding.
4. Builds the prompt with [[diffprep]]: lockfiles and generated files are left out (listed with their line counts), every file gets a fair share of a token budget, and the budget fits the model's context window ([[Context Windows]]). Secrets are redacted by [[redact]] first; it tells you how many values it hid.
5. **First commit of the repository?** Different instructions and a different prompt: the project name, description, file list, README and the start of each file, asking for `feat: initial commit of <what it is>` plus a body of 3 to 7 `- part: what it does` lines. Normal commits get the usual instructions with three example subjects, your last five commit subjects (for style) and the staged diff.
6. Chooses the model: `--model`, else `llm.commands.commit`, else the default ([[dev model]]). The fit gate ([[model-gate]]) warns about poor matches.
7. Sends the request and **streams** the answer: the message appears line by line in the dim indented block ([[Streaming and Retries]]). Non-interactive runs print the finished message once.
8. Cleans the answer (fences, quotes, a "Commit message:" label). If it looks like JSON, a diff or a sentence rather than a commit message, it asks once more with a reminder. A first line that is still not in `type(scope): description` form gets a warning.
9. Popup: **Commit / Edit subject / Regenerate / Abort**.

`--print` shows the message and stops. Non-interactive runs commit the first message without asking, so only use that in scripts you trust.

## Messages you may see

- `first commit in this repository: asking for an initial-commit message that describes the project`
- `left out generated files: Cargo.lock (+812)`
- `the changes need more than the N tokens this model gets; every file is included, M of them only in part`: raise `llm.num_ctx` or pick a model with a bigger window.
- `that was not a commit message ... asking again`
- `could not reach ollama` plus a hint: run [[dev doctor]].
- `returned an empty message`: pick another model with [[dev model]].

## Privacy

Local providers keep the diff on your machine. For cloud providers the fit gate says "your diff goes to <provider>" ([[Safety Rules]]).

Files: `src/commands/commit.rs`, `src/diffprep.rs`, `gate.rs`, [[llm]], [[redact]]. Tests: unit tests in `commit.rs` and `diffprep.rs`; `tests/commit.rs` runs the real binary against a mock model server (first commit never sees the lockfile, later commits use the normal prompt, a JSON answer is retried, an Ollama-sized prompt always fits 8192 tokens).
