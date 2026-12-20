# Config reference

File: `~/.devrc.toml` (`dev config path` prints it; `DEV_HOME` moves the home folder, used by tests). Everything is optional. `dev config show` prints the live values, `dev config init` writes a commented starter. Code: [[config]].

| Key | Default | Meaning |
|---|---|---|
| `projects_dir` | `~/code` | Where `open`, `status`, `log`, `todo --all` look for projects (one level deep) |
| `vault` | `~/Vault` | Obsidian vault folder for [[dev log]] |
| `daily_note_format` | `%Y-%m-%d` | strftime pattern of the daily note file name |
| `editor` | `auto` | An editor command, or `auto` to detect |
| `ui.theme` | `default` | Theme name ([[Writing a Theme]]) |
| `ui.diffstat` | `top` | `top`, `bottom` or `off` |
| `ui.mouse` | `true` | Mouse clicks and wheel in popups |
| `ui.hotkeys` | `true` | Number and letter hotkeys in popups |
| `ui.max_width` | `100` | Popup width cap in columns |
| `ui.list_rows` | `8` | Visible rows in fuzzy lists |
| `llm.provider`, `llm.model` | `ollama`, `qwen2.5-coder:7b` | Default model |
| `llm.max_diff_chars` | `24000` | Diff size sent to a model |
| `llm.timeout_secs` | `120` | Request timeout |
| `llm.commands.<cmd>` | none | `provider/model` for `commit` or `todo` |
| `ship.out_dir` | `dist` | Where zips go (relative to the project) |
| `ship.steps.*` | version_files, changelog, commit_tag, zip on; release, docker, pil_push, include_uncommitted off | What `dev ship <bump>` does without popups |
| `hardware.vram_gb` | auto | Override GPU memory for fit warnings |
| `integrations.pil/github/gitlab/docker` | all `true` | Turn an integration off |
| `providers.<id>` | none | `kind`, `base_url`, `api_key_env`, `local` ([[Provider Resolution]]) |

Unknown keys are ignored; a syntax error names the file.
