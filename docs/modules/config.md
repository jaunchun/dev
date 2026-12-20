# config

`src/config.rs`. Serde structs with defaults for `~/.devrc.toml` ([[Config Reference]]). `home_dir()` honours `DEV_HOME`, which the tests use. `set_value(path, value)` edits one key with `toml_edit`, creating tables as needed and keeping your comments and formatting; [[dev model]], [[dev provider]] and [[dev theme]] use it. `TEMPLATE` is `data/devrc.example.toml`, embedded in the binary for `dev config init`. A missing file means defaults; a syntax error names the file.
