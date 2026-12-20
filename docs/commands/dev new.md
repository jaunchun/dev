# dev new

Scaffold a project.

```
dev new [NAME] [--tpl rust|node|python|blank] [--dir PARENT]
```

Missing name opens a text popup (letters, digits, `-`, `_`). Missing template opens a select popup. Without `--tpl`, a checkbox popup asks about `git init`, starter `docs/` notes, `CHANGELOG.md` (and `VERSION` for the blank template) and, if `pil` is installed, `pil init`. With `--tpl` it uses the defaults and asks nothing.

It refuses to touch an existing folder. After `git init -b main` it tries a first commit; if git has no identity configured it leaves the commit to you and says so. A scaffolded project is immediately shippable with [[dev ship]]. File: `src/commands/new.rs` (templates are `files_for`, unit tested).
