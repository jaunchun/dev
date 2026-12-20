# dev commit

Write a Conventional Commit message for the staged changes with an LLM, show it, and commit when you agree.

```
dev commit [-a|--all] [--model PROVIDER/MODEL] [--print]
```

## Flow

1. Needs a git repository ([[git]]).
2. Reads the staged diff, excluding `.env*`, `*.pem` and `*.key` files by pathspec. If nothing is staged: popup "Stage all changes (git add -A)?", or exit 2 when not interactive. `--all` stages everything first.
3. Runs the diff through [[redact]] (assignments like `API_KEY=...`, private key blocks, common token shapes). It tells you how many values it hid. Diffs longer than `llm.max_diff_chars` (default 24000) are cut with a warning.
4. Chooses the model: `--model`, else `llm.commands.commit`, else the default ([[dev model]]).
5. Runs the fit gate ([[model-gate]]): if the model is a poor match (too big for your GPU, context too small, tiny model, reasoning model, vision-only model) it lists the problems and offers Continue / Use the suggestion / Cancel.
6. Sends the diff plus your last five commit subjects (for style) with a strict system prompt: Conventional Commits, 72-character subject, output only the message.
7. Cleans the answer (removes code fences, quotes, a "Commit message:" label), prints it, and warns if the first line is not in `type(scope): description` form.
8. Popup: **Commit / Edit subject / Regenerate / Abort**. Edit opens a text input pre-filled with the subject.

`--print` shows the message and stops. Non-interactive runs commit the first message without asking, so only use that in scripts you trust.

## Privacy

Local providers keep the diff on your machine. For cloud providers the fit gate says "your diff goes to <provider>" ([[Safety Rules]]).

## Errors you may meet

- `could not reach ollama` plus a hint to check the server: run [[dev doctor]].
- `returned an empty message`: pick a different model with [[dev model]].

Files: `src/commands/commit.rs`, `gate.rs`, [[llm]], [[redact]]. Tests: `clean_message` and `split_message` units; the full flow was exercised against a mock OpenAI-compatible server (see [[Testing]]).
