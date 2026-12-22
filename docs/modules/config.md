# config

`src/config.rs`. Serde structs with defaults for `~/.devrc.toml` ([[Config Reference]]). `home_dir()` honours `DEV_HOME`, which the tests use. `set_value(path, value)` edits one key with `toml_edit`, creating tables as needed and keeping your comments and formatting; [[dev model]], [[dev provider]] and [[dev theme]] use it. `TEMPLATE` is `data/devrc.example.toml`, embedded in the binary for `dev config init`. A missing file means defaults; a syntax error names the file.

v0.2.0 additions: `resolve_paths` decides where the config file and data folder live (classic dotfiles first, XDG on Linux when asked for or already present; tested without touching the real home), and `kind_of` / `parse_value` / `set_checked` / `unset_value` / `get_value` power `dev config set|get|unset` ([[dev config]]). New settings: `llm.stream`, `llm.retries`, `llm.num_ctx`, `llm.docs_num_ctx`, `ship.steps.test|docs|publish_*`.
