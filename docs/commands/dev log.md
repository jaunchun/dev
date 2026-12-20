# dev log

Write the day's commits into your Obsidian daily note.

```
dev log [--print] [--here] [--date YYYY-MM-DD]
```

- Collects commits made that day by you (matched on each repo's `user.email`) in every git project under `projects_dir`, or only here with `--here`.
- Writes a `## dev log` section between the markers `<!-- dev:log:start -->` and `<!-- dev:log:end -->` in `<vault>/<date>.md`. Re-running replaces only that block, so text you wrote around it is safe. If the markers do not exist, the block is appended ([[integration-vault]]).
- The vault folder must already exist, otherwise you get a usage error (dev will not create a vault in a mistyped place). `--print` skips the vault.
- The note name uses `daily_note_format` (default `%Y-%m-%d`).

File: `src/commands/log.rs`.
