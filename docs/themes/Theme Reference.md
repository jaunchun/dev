# Theme reference

Every key a theme may set. Defaults are in `themes/default.lua`. Style means colour or style table ([[Writing a Theme]]).

| Key | Type | Used for |
|---|---|---|
| `name` | string | Shown in `dev theme preview` |
| `border_type` | `plain` `rounded` `double` `thick` | Popup box corners |
| `border` | style | Popup box lines |
| `question` | style | The question line |
| `option` | style | Unselected options and list rows |
| `selected` | style | The highlighted option or row (give it a `bg`) |
| `number` | style | The `1 2 3` hotkey numbers on unselected options |
| `dim` | style | Separators, descriptions, details, "N/M" counts |
| `accent` | style | The pointer, the answered value in the summary line, text-input prompt |
| `ok` | style | Check marks, checked boxes, "ready" lines |
| `warn` | style | Warnings |
| `err` | style | Errors and Bad findings |
| `added` | style | `+N` and the green squares in the diffstat strip |
| `deleted` | style | `-N` and the red squares |
| `hint` | style | The key hint at the bottom of the box |
| `badge` | style | The star on a recommended option |
| `symbols.check` | string | Success mark (default `✔`) |
| `symbols.cross` | string | Failure mark (`✖`) |
| `symbols.pointer` | string | Selection pointer (`❯`) |
| `symbols.star` | string | Recommendation mark (`★`) |
| `symbols.checked` / `unchecked` | string | Checkboxes (`[x]` / `[ ]`) |
| `symbols.sep` | string | Between options (`│`) |
| `symbols.warn` / `info` | string | Warning mark (`▲`) and info bullet (`•`) |
| `symbols.bar_added` / `bar_deleted` / `bar_empty` | string | The five squares in the diffstat strip (`■`) |

Built-in themes: `default` (grey rounded, like the original sketch), `midnight`, `light` (for white terminals), `mono` (no colours; also used automatically when `NO_COLOR` is set or `--no-color` is passed). Code: [[ui-theme]].
