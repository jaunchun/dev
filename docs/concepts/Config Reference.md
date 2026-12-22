# Config reference

File: `~/.devrc.toml` (`dev config path` prints it; on Linux `$XDG_CONFIG_HOME/dev/config.toml` is used when that variable is set or the file exists; `DEV_HOME` moves the home folder, used by tests). Change one key with `dev config set key value` ([[dev config]]). Everything is optional. `dev config show` prints the live values, `dev config init` writes a commented starter. Code: [[config]].

| Key | Default | Meaning |
|---|---|---|
| `projects_dir` | `~/code` | Where `open`, `status`, `log`, `todo --all` look for projects (one or two levels deep) |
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
| `llm.timeout_secs` | `120` | Request timeout; for streamed answers, how long the server may stay silent |
| `llm.stream` | `true` | Show answers as they are written ([[Streaming and Retries]]) |
| `llm.retries` | `3` | Retries after HTTP 429/5xx, waiting 0.5 s, 1 s, 2 s; `0` turns it off |
| `llm.num_ctx` | `8192` | Context window requested from Ollama, in tokens; prompts are sized to fit ([[Context Windows]]) |
| `llm.docs_num_ctx` | `16384` | The same for [[dev docs]] |
| `llm.commands.<cmd>` | none | `provider/model` for `commit`, `todo` or `docs` |
| `ship.out_dir` | `dist` | Where zips go (relative to the project) |
| `ship.steps.*` | version_files, changelog, commit_tag, zip on; test, docs, publish_cargo, publish_npm, publish_pypi, release, docker, pil_push, include_uncommitted off | What `dev ship <bump>` does without popups ([[dev ship]]) |
| `hardware.vram_gb` | auto | Override GPU memory for fit warnings |
| `integrations.pil/github/gitlab/docker` | all `true` | Turn an integration off |
| `providers.<id>` | none | `kind`, `base_url`, `api_key_env`, `local` ([[Provider Resolution]]) |

Unknown keys are ignored; a syntax error names the file.

Environment variables: `NO_COLOR` (no colour), `DEV_HOME` (move everything), `DEV_ASCII=1` / `DEV_UNICODE=1` (force plain or Unicode symbols), `DEV_KEY_STORE=file|keychain` ([[keys]]), `XDG_CONFIG_HOME` / `XDG_DATA_HOME` on Linux ([[Linux Notes]]).
