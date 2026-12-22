# Windows and PowerShell notes

v0.1.0 was built and tested on Linux. The code is written for Windows and uses the cross-platform crates (`crossterm`, `ratatui`, `keyring` with the Windows Credential Manager backend), but nobody has run it there yet. Run this checklist once in Windows Terminal with PowerShell and fix what breaks.

1. `cargo build` finishes (Lua compiles with the MSVC tools Rust already needs).
2. `dev doctor` prints sensible lines; `dev theme preview` draws the rounded box without stray characters.
3. `dev ship --dry-run` in a git project: popups draw inline, arrows and Enter work, one `✔` line is left behind, the old screen is intact.
4. Mouse click on an option works; Esc prints `cancelled`.
5. `dev key set openai` then `dev key list`.
6. `dev open` with `code` installed (VS Code is a `.cmd` shim; dev wraps those with `cmd /C`, see [[integration-editors]]).
7. Paths with spaces and backslashes in `dev ship` (zip and commit paths).
8. PowerShell completions: `dev completions powershell | Out-String | Invoke-Expression`, or add to `$PROFILE`.

Likely trouble spots, with the file to look at: the inline viewport asks the terminal for the cursor position (`ui/popup.rs`; old conhost may not answer, Windows Terminal does); every spawned tool goes through `integrations/mod.rs`; Windows key events arrive as press and release, and only presses are used.

Linux and Arch: [[Linux Notes]]. A new Windows-only change in v0.2.0: none; the Linux work is additive (paths, key storage and terminal detection switch on the operating system).
