# ui-popup

`src/ui/popup.rs` (engine) and `src/ui/mod.rs` (the friendly functions). Behaviour for users is in [[Popup Rules]].

## How it draws

ratatui with an **inline viewport**: the box is drawn at the cursor, below your command, with a fixed height, and the terminal's alternate screen is never used. That is why scrollback survives. On exit the box region is cleared and one `✔ question: answer` line is printed in its place. A `Guard` object enables raw mode and mouse capture on creation and restores both when dropped, even on errors.

Layout: optional diffstat strip, then a bordered box. Inside: the prompt body, then a key-hint line. The width is `min(terminal width, ui.max_width)`.

## The `Prompt` trait

```
height(width) -> rows        draw(frame, area, theme)
on_key(KeyEvent) -> Step     on_mouse(MouseEvent) -> Step
hint() answer_text()         Step = Continue | Done(value) | Cancel
```

Implementations: `Select` (options in a row separated by `│`, switching to a vertical list when the row would not fit; the highlighted option's hint appears below), `Multi`, `Input`, `Fuzzy`. `run()` owns the event loop, Esc and Ctrl+C, and the summary line. Click targets are rectangles recorded during `draw` and tested in `on_mouse`.

## Why it is testable

`on_key` and `on_mouse` are pure state changes, so unit tests press keys without a terminal (see the tests at the bottom of the file). Drawing was checked by driving the real binary in a pseudo-terminal ([[Testing]]).

## Gotchas

- Windows reports key press and release; only non-release events are handled.
- Mouse coordinates are absolute terminal coordinates and so are the inline viewport's rectangles, which is why hit testing works without translation.
- Auto hotkeys use the first unused letter of each label, so `minor` and `major` get `m` and `a`; numbers always work.
