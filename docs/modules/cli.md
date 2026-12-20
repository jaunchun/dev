# cli

`src/cli.rs`. The clap definition: `Cli` (global `--no-color`, optional subcommand) and the `Cmd` enum, one variant per command. Each variant holds that command's `Args` struct, which lives in the command's own file. Add a command by adding a variant here and an arm in `commands::dispatch` ([[commands]]). `dev completions <shell>` prints completions generated from this definition (PowerShell, bash, zsh, fish).
