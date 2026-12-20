# pil contract

What dev assumes about your `pil` tool. **I wrote this from your description of pil (commands init, host, join, status, push, pull, log, rollback; a `.pil/` folder), not from its source.** Check each line once and fix `src/integrations/pil.rs` if pil behaves differently.

| Assumption | Used by |
|---|---|
| A pil project has a `.pil` folder at its root | project detection ([[project]]), the `pil` tag in `dev open` and `dev status`, the ship step |
| `pil` is on PATH | everything below; every pil feature switches itself off if it is not |
| `pil status` prints a human-readable summary and exits 0 | `dev status` shows it for the project you are in |
| `pil push` (no arguments) sends the current project to its host, may print progress and may ask questions itself | optional ship step "pil push" ([[dev ship]]); runs with the terminal attached |
| `pil init` creates `.pil` in the current folder | optional step in [[dev new]] |

What dev does **not** assume or use: `pil host`, `join`, `pull`, `log`, `rollback`, PINs, accounts, or pilhub. A project with `.pil` and no `.git` can still be shipped, but without commit history there is no bump recommendation and no tag ([[NEXT-PHASE]], item 4).

Turn it off with `[integrations] pil = false`. Code: [[integration-pil]].
