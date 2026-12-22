# Writing a preset

A preset is a folder in `~/.dev/templates/` (print it with `dev template path`; on Linux with `XDG_DATA_HOME` set it is `$XDG_DATA_HOME/dev/templates`). `dev new my-project --tpl <folder name>` copies it into a new project and fills in placeholders. Presets show up next to the built-in languages in the `dev new` popup, marked "(yours)".

## Five-minute tutorial

```
dev template init my-api --from python --description "FastAPI service with Docker"
# edit ~/.dev/templates/my-api/template.toml, add files
dev new orders --tpl my-api
```

Or the other direction: you already have a project you like.

```
cd ~/code/my-best-setup
dev template save my-setup          # its name becomes {{name}} everywhere
dev new next-thing --tpl my-setup
```

## The folder

```
my-api/
  template.toml        the settings (never copied into projects)
  Dockerfile           copied as is, placeholders filled in
  src/{{name_ident}}/routes.py     names can contain placeholders too
  notes.md.tmpl        stored as notes.md (the .tmpl ending is dropped)
```

Everything else is copied. `.git`, `target`, `node_modules` and `.DS_Store` inside the preset folder are skipped. Files that are not UTF-8 text (images, fonts) are copied byte for byte.

## template.toml

```toml
description = "FastAPI service with Docker"   # shown in lists
extends = "python"          # start from a built-in or one of your presets, then add or replace files
executable = ["run.sh"]     # made executable on Linux and macOS
version_file = true         # add a VERSION file when versioning is on (see below)
gitignore = ["*.sqlite"]    # extra .gitignore lines

[vars]                      # your own variables with defaults
port = "8080"
```

All keys are optional. A preset with only a `description` and some files is complete.

## Placeholders

| Write | Gives for `my-cool_app` |
|---|---|
| `{{name}}` | `my-cool_app` |
| `{{name_snake}}` | `my_cool_app` |
| `{{name_ident}}` | `my_cool_app` (and `_2048` for `2048`: safe as a Python or Java identifier) |
| `{{name_pascal}}` | `MyCoolApp` |
| `{{name_upper}}` | `MY_COOL_APP` |
| `{{name_title}}` | `My Cool App` |
| `{{author}}`, `{{email}}` | from `git config user.name` / `user.email`, else `Your Name` / `you@example.com` |
| `{{year}}`, `{{date}}` | today |
| `{{port}}` | your own variable from `[vars]` |

Rules that keep presets safe to write:

- Spaces inside are fine: `{{ name }}`.
- **Unknown words are left alone.** GitHub Actions' `${{ matrix.os }}` and Go templates pass through untouched.
- `\{{name}}` writes a literal `{{name}}`.
- Your variables cannot reuse a built-in name. Variable names are lower-case letters, digits and `_`.
- A path that would leave the project (`../x`, an absolute path) is refused.

## Variables on the command line and in popups

```
dev new orders --tpl my-api --var port=9000     # no questions asked
dev new orders                                  # pick my-api in the popup: you are asked for port, default 8080
```

`--var` only accepts variables the preset declares, so a typo is an error, not a silently ignored flag.

## `extends`

`extends = "python"` starts from the built-in Python files, then your files are laid on top: a file with the same path replaces the original, other files are added, `gitignore` lines are merged, `executable` lists are combined. You can extend another preset of yours (circles and chains deeper than 5 are errors).

A preset named like a built-in one **replaces** it. To tweak `rust` for good: `dev template init rust --from rust`, then add your files. (A preset that extends its own name starts from the built-in.)

## Versioning and `version_file`

[[dev ship]] reads the version from `VERSION` or from `Cargo.toml`, `package.json`, `pyproject.toml`. If your preset's manifest is none of those (Go, C, Makefile projects...), set `version_file = true` and dev adds a `VERSION` file when the person leaves "CHANGELOG.md (and VERSION)" ticked.

## When something is wrong

`dev template list` shows broken presets with the reason: invalid TOML, a folder name with capitals or spaces, a missing `template.toml`, a redefined built-in variable. `dev new` warns about them and carries on with the others.

See [[templates]] for how it works inside and [[dev template]] for the commands.
