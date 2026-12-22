# templates

`src/templates.rs`. The preset engine behind [[dev new]] and [[dev template]]. User guide: [[Writing a Preset]]; list of built-ins: [[Presets]].

- `BUILTINS`: a static table of 14 `Builtin` rows (id, description, files with placeholders, `.gitignore` lines, `version_file`, executables, `letter_first`).
- `presets(dir)`: built-ins in order, then folders of `dir` that have a `template.toml`. A custom preset with a built-in id replaces it (`overrides_builtin`). Broken folders come back in a second list with the reason.
- `plan(dir, preset, vars, opts)`: builds the final file list. Layers: the built-in files or the `extends` base, then the preset's own files on top, then `.gitignore` merging, then the optional `CHANGELOG.md`, `VERSION` and `docs/` notes if the path is free. Returns `Planned { files, executable }`.
- `render(text, vars)`: replaces `{{key}}` only for known keys, keeps `${{ ... }}` and unknown words, supports `\{{`. `safe_rel_path` refuses paths that leave the project.
- `name_vars`, `all_vars`: the name spellings, author and email, `year`, `date`, and your own `[vars]`.
- `init`, `save_from_project`, `remove`: create, capture and delete preset folders. `save_from_project` replaces the project name as whole words (regex `\b`), longest spelling first, and escapes literal `{{name}}` text already in the project so a round trip reproduces it.

Safety: extends loops and chains deeper than 5 are errors; files over 5 MB are refused; non-UTF-8 files are copied untouched. Tests: 20 unit tests in the file (every built-in renders cleanly and parses as its file type, extends, overrides, broken presets, saving and reusing) and `tests/templates_cmd.rs`, which builds the generated projects with the real toolchains that exist on the machine.
