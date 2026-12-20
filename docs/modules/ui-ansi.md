# ui-ansi

`src/ui/ansi.rs`. `paint(style, text, color_enabled)` turns a ratatui `Style` into ANSI escape codes for ordinary (non-popup) output, supporting named, indexed and 24-bit colours and bold, dim, italic, underline, reverse. `color_enabled()` is false when `NO_COLOR` is set or stdout is not a terminal.
