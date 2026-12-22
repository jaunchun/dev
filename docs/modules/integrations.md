# integrations (overview)

`src/integrations/` talks to other programs by running them, never by linking to them. Shared helpers in `mod.rs`: `which` (PATH lookup; understands `PATHEXT` on Windows and requires the executable bit on Unix), `capture` (run and return stdout), `run_visible` (run with the terminal attached), `spawn_detached` (start and forget). On Windows `.cmd` and `.bat` shims such as VS Code's `code` are wrapped with `cmd /C`. A missing tool turns its feature off; it never errors the command.

| Tool | Module | Used by |
|---|---|---|
| pil | [[integration-pil]] | ship, status, new |
| gh, glab, git push of tags | [[integration-forge]] | ship |
| docker | [[integration-docker]] | ship |
| cargo, npm, python/twine | [[integration-publish]] | ship |
| editors | [[integration-editors]] | open, config edit |
| Obsidian vault | [[integration-vault]] | log |

Contracts for tools I could not inspect: [[pil contract]], [[llmhost contract]].
