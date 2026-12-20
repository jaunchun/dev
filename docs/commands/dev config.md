# dev config

```
dev config path | show | init | edit
```

`show` (the default) prints the settings dev is really using, defaults included. `init` writes a commented starter from `data/devrc.example.toml` and refuses to overwrite. `edit` opens the file in your editor. Every key is explained in [[Config Reference]]. Files: `src/commands/config_cmd.rs`, [[config]].
