# launcher (bare `dev`)

With no arguments in an interactive terminal, dev shows an inline fuzzy popup of commands — every subcommand except `completions` (needs a shell) and `ask` (not written yet). Pick one and it runs as if you had typed it, so its own popups follow. In a pipe it prints the help instead. The full-screen dashboard planned in [[NEXT-PHASE]] will replace this on wide terminals. File: `src/commands/launcher.rs`.
