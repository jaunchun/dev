# ctx

`src/ctx.rs`. `Ctx { config, theme, interactive, cwd }`, built once in `main`. `interactive` is true when both stdin and stdout are terminals; every popup checks it ([[Popup Rules]]). The theme falls back to the monochrome theme when `NO_COLOR` is set or `--no-color` is passed, and to the built-in default (with one warning) if the configured theme fails to load ([[ui-theme]]). `ctx.paint(style, text)` styles text for ordinary output and emits plain text when colour is off.
