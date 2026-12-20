# dev open

Open a project in your editor.

```
dev open [QUERY] [--editor CMD] [--path]
```

- Projects are the folders directly inside `projects_dir` that contain `.git`, `.pil`, `VERSION`, `Cargo.toml`, `package.json` or `pyproject.toml` ([[project]]).
- With a query that matches one project it opens it straight away. With several matches it shows the fuzzy popup filtered to them; without a query it shows all ([[ui-fuzzy]]). Rows show tags such as `git · pil · cargo`.
- Editor: `--editor`, else the `editor` config key, else the first of `code, codium, rustrover, idea, clion, pycharm, webstorm, zed, nvim` found on PATH ([[integration-editors]]). Terminal editors run in the foreground; GUI editors start detached.
- `--path` prints the folder instead. It needs a query that matches exactly one project, because command substitution (`cd (dev open --path x)`) is not a terminal, so no popup can appear.

Errors: no projects found (set `projects_dir`), no match, or several matches in a non-interactive run (exit 2). File: `src/commands/open.rs`.
