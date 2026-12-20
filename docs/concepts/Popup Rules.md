# Popup rules

The contract every command follows. Break it and dev feels random.

1. **A flag you gave is an answer.** If the choice is on the command line, never ask.
2. **A missing choice becomes a popup** when stdin and stdout are terminals. That applies to every command, not only [[dev ship]].
3. **No terminal, no popup.** The command exits with code 2 and a message that names the flags to pass ([[Exit Codes]]). It never guesses and never picks "the first one".
4. **Esc or Ctrl+C cancels** with exit code 130 and prints `cancelled`. Nothing is changed by a cancelled popup.
5. **Answered popups leave one line behind**, `✔ question: answer`, where the box was. The rest of your screen and scrollback are untouched.
6. **Slow or destructive things show a plan first** (ship prints the plan; commit shows the message).

## The five popup kinds ([[ui-popup]])

| Kind | Function | Keys |
|---|---|---|
| Select (row of options, or a list when narrow) | `ui::select`, `ui::confirm` | arrows, Tab, Home/End, Enter, numbers 1-9, first letters, click, wheel |
| Multi-select | `ui::multi` | arrows, Space, numbers toggle, Enter, click |
| Text input (can be masked) | `ui::input` | typing, arrows, Home/End, Delete, Ctrl+U/A/E, optional validation |
| Fuzzy list with detail lines | `ui::fuzzy_pick` | type to filter, arrows, PageUp/Down, Enter, click, wheel |

Number hotkeys can be switched off with `ui.hotkeys = false`, the mouse with `ui.mouse = false`.

## The diffstat strip

Any popup can show `N files +added -deleted` with five coloured squares, above (default) or below the box, or hidden: `ui.diffstat = "top" | "bottom" | "off"`. `dev ship` shows the diff since the last tag, `dev commit` the staged diff ([[ui-diffstat]]).

## Making a new popup

Use the helpers in `src/ui/mod.rs`. Check `ctx.interactive` before you call them and return `error::usage("...pass --flag...")` otherwise. Test your choices with the unit-test style in `ui/popup.rs` (`on_key` is a plain function, no terminal needed).
