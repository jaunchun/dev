# dev config

```
dev config path | show | init | edit
dev config set KEY VALUE
dev config get KEY
dev config unset KEY
```

`show` (the default) prints the settings dev is really using, defaults included. `init` writes a commented starter from `data/devrc.example.toml` and refuses to overwrite. `edit` opens the file in your editor (terminal editors included). Every key is explained in [[Config Reference]].

## set, get, unset

```
dev config set llm.num_ctx 16384
dev config set ship.steps.test true
dev config set projects_dir ~/code
dev config set providers.llmhost.base_url http://192.168.1.15:8080/v1
dev config get llm.model
dev config unset llm.num_ctx          # the default applies again
```

- The value's type comes from the setting: yes/no values accept `true false yes no on off 1 0`; numbers must be numbers.
- Comments and layout in your file are kept (`toml_edit`).
- A name that does not exist is refused with a suggestion (`Did you mean 'llm.num_ctx'?`) and the list of valid settings in that section. A section name (`ship`) lists its settings.
- **It cannot break your config**: after writing, dev loads the file again; if that fails (a negative number for a size, say) the file is restored exactly and nothing changes. A file that did not exist is removed again.
- Free-form places are accepted: `llm.commands.<command>` and `providers.<id>.kind|base_url|api_key_env|local`, plus `hardware.vram_gb`.
- Values that start with `-` are fine (`dev config set llm.temperature -1` style); quote values with spaces.

Files: `src/commands/config_cmd.rs`, [[config]] (`kind_of`, `parse_value`, `set_checked`, `unset_value`, `get_value`). Tests: 4 unit tests and 3 end-to-end tests (roundtrip with comments, rejections leave the file untouched, custom providers).
