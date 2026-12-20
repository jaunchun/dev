# dev todo

List `TODO`, `FIXME`, `HACK` and `XXX` notes, grouped by file with line numbers.

```
dev todo [--all] [--plan]
```

- Scans the current project; `--all` scans every project in `projects_dir`.
- Honors `.gitignore` and skips `node_modules`, `target`, `.git`, `.venv`, `dist` and similar, files over 512 KB and non-text files. Caps at 500 notes.
- `--plan` sends up to 150 notes to the configured model (`llm.commands.todo` or the default) and prints the five most worth doing first, with why and a rough size. It goes through the fit gate first ([[model-gate]]). Reasoning models are fine here because the task is not interactive-quick ([[Model Fit Warnings]]).

File: `src/commands/todo.rs`.
