# ui-diffstat

`src/ui/diffstat.rs`. `DiffStat { files, added, deleted }`. `parse_shortstat` reads `git diff --shortstat` output in all its shapes (insertions only, deletions only, both). `squares()` splits five squares between added and deleted, guaranteeing at least one square for any non-zero side and a total of five. `line(theme)` renders `3 files  +120 -45  ■■■■■` with the theme's `added`, `deleted` and `dim` styles. Sources: [[git]] (`shortstat`). Shown by [[dev ship]] (since the last tag) and [[dev commit]] (staged).
