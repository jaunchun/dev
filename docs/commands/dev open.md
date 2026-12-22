# dev open

Open a project in your editor.

```
dev open [QUERY] [--editor CMD] [--path]
```

- **Projects** are folders with `.git`, `.pil`, `VERSION`, `Cargo.toml`, `package.json` or `pyproject.toml` inside `projects_dir`, **one or two levels deep**: `~/code/dev` and `~/code/rust/kaka` are both found, because `rust` is only a group folder ([[project]]). Hidden folders, `node_modules`, `target`, `venv` and `__pycache__` are skipped.
- With a query that matches one project it opens it straight away. With several matches it shows the fuzzy popup filtered to them; without a query it shows all ([[ui-fuzzy]]). Rows show tags such as `git · pil · cargo`.
- **Editor**: `--editor`, else the `editor` config key, else the first installed editor: graphical ones, then `$VISUAL` / `$EDITOR`, then terminal editors ([[integration-editors]]). Terminal editors run in the foreground; GUI editors start detached.
- `--path` prints the folder instead. It needs a query that matches exactly one project, because command substitution is not a terminal, so no popup can appear.

## When `projects_dir` is wrong

The default is `~/code`. If it has no projects, dev looks around: the two folders above the project you are standing in, and the current folder, and picks the one with the most projects. In a terminal it asks "No projects in X. Use Y instead (N found) and remember it?" and saves the answer with [[dev config]] (`projects_dir`). In a script it exits 2 and prints the exact command: ``dev config set projects_dir "Y"``. (v0.1.0 only said "set projects_dir in ~/.devrc.toml".)

Errors: no projects found, no match, several matches in a non-interactive run (exit 2). File: `src/commands/open.rs`. Tests: `tests/templates_cmd.rs` (`open_finds_projects_two_levels_deep_and_suggests_the_right_folder`).
