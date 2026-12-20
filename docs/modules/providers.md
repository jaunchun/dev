# providers

`src/llm/providers.rs`. `BUILTIN` is the table of provider ids with kind, default base URL, key variable and local flag ([[Provider Resolution]] lists them). `resolve(config, id)` merges a row with `[providers.<id>]`. `Resolved` offers `api_key()` (env then keychain), `configured()`, `problem()` (a human sentence when not ready) and `client(timeout)`. To add a built-in: append a row. To add a protocol: implement `LlmProvider` in a new file and add a `Kind`.
