# dev new

Scaffold a project from a preset: one of 14 built-in languages or one of your own.

```
dev new [NAME] [--tpl ID] [--var KEY=VALUE]... [--dir PARENT]
```

`--template` is an alias of `--tpl`.

- Missing name: a text popup (letters, digits, `-`, `_`).
- Missing preset: a select popup listing every preset with its description; yours are marked "(yours)". Built-in languages: rust, rust-lib, node, typescript, python, go, c, cpp, java, csharp, lua, bash, html, blank ([[Presets]]).
- Without `--tpl`, a checkbox popup asks about `git init`, `docs/` starter notes, `CHANGELOG.md` (and `VERSION` for languages without a version in their manifest) and, if `pil` is installed, `pil init`. If the preset declares variables you are asked for each (default pre-filled). With `--tpl` it uses defaults and asks nothing; `--var port=9000` sets a variable.
- Unknown preset: the error lists every available id. Unknown `--var`: the error lists the preset's variables.
- Names that start with a digit are refused for `rust`, `rust-lib` and `csharp` with a suggestion (`app-2048`).

It refuses to touch an existing folder. Files are written from the preset ([[templates]]); presets can mark files executable (the `bash` preset's `main.sh`). After `git init -b main` it makes the first commit `chore: initial commit` (if git has no identity it leaves that to you and says so). A scaffolded project is immediately shippable with [[dev ship]] and the first thing [[dev commit]] will say is that the tree is clean.

Make your own presets with [[dev template]]; the format is in [[Writing a Preset]].

File: `src/commands/new.rs`. Tests: unit tests for names and `--var`; `tests/templates_cmd.rs` creates every language and builds the ones whose toolchain is installed.
