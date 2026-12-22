# dev template

Manage the presets that [[dev new]] builds projects from.

```
dev template list
dev template show ID
dev template init ID [--from PRESET] [--description TEXT]
dev template save ID [--from DIR] [--description TEXT] [--no-replace] [--force]
dev template path
dev template remove ID [--yes]
```

- **list**: the 14 built-in languages and your own presets, with where each comes from. A broken preset is listed with the reason, never hidden.
- **show**: the files a preset creates, which are executable, and its variables.
- **init**: makes `~/.dev/templates/ID/` with a commented `template.toml` and one example file. `--from python` starts it from a built-in (or one of your own) so you only add what is different (`extends`).
- **save**: turns an existing project into a preset. It copies the files (respecting `.gitignore`) and replaces the project's name, as **whole words only**, with `{{name}}`, `{{name_snake}}` and `{{name_pascal}}`, in file contents and in file and folder names. It prints how many replacements it made; look through the result before relying on it. `--no-replace` copies files exactly.
- **path**: prints the folder; useful for `cd (dev template path)`.
- **remove**: deletes one of your presets (asks first; `--yes` in scripts). Built-in presets cannot be removed.

Writing presets by hand, the variables, `extends`, and a worked example are in [[Writing a Preset]]. The engine is [[templates]].

Files: `src/commands/template.rs`. Tests: `tests/templates_cmd.rs` (create, list, show, use with `--var`, save and reuse, remove).
