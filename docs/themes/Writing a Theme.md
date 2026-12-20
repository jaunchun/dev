# Writing a theme

A theme is a Lua file that returns a table. You only write the keys you want to change; everything else keeps the default look.

## Five-minute tutorial

```
dev theme new sunset        # creates ~/.dev/themes/sunset.lua from the default
dev theme path              # shows the folder
# edit the file
dev theme preview sunset    # shows a sample popup with your colours
dev theme use sunset        # makes it the active theme
```

Smallest useful theme, three lines:

```lua
return {
  border   = "#ff8800",
  selected = { fg = "#000000", bg = "#ff8800", bold = true },
}
```

## Values

- **Colour**: `"#rrggbb"`, `"#rgb"`, a name (`red green yellow blue magenta cyan gray darkgray lightred lightgreen lightyellow lightblue lightmagenta lightcyan white black`), a number 0-255 for the terminal palette, or `"reset"` for the terminal's own colour.
- **Style**: a colour string, or a table `{ fg = colour, bg = colour, bold = bool, italic = bool, underline = bool, dim = bool, reverse = bool }`.
- `border_type`: `"plain"`, `"rounded"`, `"double"` or `"thick"`.
- `symbols`: a table of strings, see [[Theme Reference]].

## Helpers inside the file

- `rgb(r, g, b)` returns `"#rrggbb"`.
- `env` is a table: `env.width`, `env.height` (terminal size), `env.os`, `env.dev_version`.
- Return a **function** to compute things:

```lua
return function(env)
  local narrow = env.width < 80
  return { border_type = narrow and "plain" or "rounded", accent = rgb(95, 175, 255) }
end
```

## What a theme cannot do

It runs in a sandbox: only string, table and math libraries, no file or system access, no `require`, `load`, `dofile` or `print`, a limit of about 5 million steps and 64 MB of memory. This is on purpose ([[Safety Rules]]).

## When something is wrong

`dev theme check file.lua` names the file and key: `my.lua: 'ok' has an invalid colour 'banana'`. A bad theme in use never blocks dev; it prints one warning and falls back to the built-in look. Unknown keys are ignored with a warning, so typos are visible.

Files in `~/.dev/themes` with a built-in's name replace the built-in. How the loader works: [[ui-theme]].
