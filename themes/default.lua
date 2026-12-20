-- dev theme: default
-- Every key is optional. A colour is "#rrggbb", "#rgb", a name ("red", "gray", ...),
-- an index 0-255, or "reset". A style is a colour string or a table:
--   { fg = "#ffffff", bg = "#202020", bold = true, italic = false, underline = false, dim = false, reverse = false }
-- Full reference: docs/themes/Theme Reference.md
return {
  name = "default",
  border_type = "rounded",            -- plain | rounded | double | thick
  border      = "#8a8a8a",
  question    = { fg = "#ffffff", bold = true },
  option      = "#c8c8c8",
  selected    = { fg = "#101010", bg = "#e6e6e6", bold = true },
  number      = "#7a7a7a",
  dim         = "#8a8a8a",
  accent      = "#5fafff",
  ok          = "#5fd75f",
  warn        = "#ffaf00",
  err         = "#ff5f5f",
  added       = "#5fd75f",
  deleted     = "#ff5f5f",
  hint        = "#9a9a9a",
  badge       = { fg = "#ffd75f", bold = true },
  symbols = {
    check = "✔", cross = "✖", pointer = "❯", star = "★",
    checked = "[x]", unchecked = "[ ]", sep = "│", warn = "▲", info = "•",
    bar_added = "■", bar_deleted = "■", bar_empty = "■",
  },
}
