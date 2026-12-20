# commands

`src/commands/`. `mod.rs` holds `dispatch(cmd, ctx)`. `util.rs` has the shared printers: `say(ctx, level, text)` prints a themed `✔ ▲ ✖ •` line, `print_findings` prints fit findings, `heading`, `dim`, `kilo`. `gate.rs` is [[model-gate]]. One file per command, each documented in `docs/commands/` ([[_Index]]). Convention: parse, ask for what is missing ([[Popup Rules]]), call helpers, print. Logic that deserves a unit test goes into a helper module, not into the command.
