# dev ci

Set up continuous integration for releases.

```
dev ci init [--provider github|gitlab] [--publish] [--force]
```

Writes one file, `.github/workflows/release.yml` (GitHub Actions) or `.gitlab-ci.yml` (GitLab CI), that runs when you push a tag like `v1.2.3`, which is exactly what [[dev ship]] creates.

## What the workflow does

For every ecosystem it finds (`Cargo.toml` with a `[package]`, `package.json`, `pyproject.toml`):

| Ecosystem | Test | Build | Attached to the release |
|---|---|---|---|
| Rust | `cargo test` on Linux, Windows and macOS | `cargo build --release` | `name-vX-linux.tar.gz`, `-macos.tar.gz`, `-windows.zip` (only for crates with a `main.rs` or a `bin` section) |
| Node | `npm ci` (or `npm install` without a lockfile), `npm test --if-present` | `npm pack` | the `.tgz` |
| Python | `pytest` (if there are tests) | `python -m build` | `dist/*` |

Then a `release` job creates the GitHub release with generated notes (`softprops/action-gh-release`), or the GitLab release (`release-cli`). The workflow also has `workflow_dispatch` so you can run it by hand; the release job only runs for tags.

`--publish` adds jobs that publish to crates.io, npm and PyPI after the release job. They read secrets you must create in the CI settings: `CARGO_REGISTRY_TOKEN`, `NPM_TOKEN`, `PYPI_API_TOKEN`. dev prints the list. Without `--publish` nothing is ever published by CI.

## Choosing the provider

`--provider`, else guessed from the `origin` remote (github.com or a gitlab host), else a popup, else (no terminal) exit 2 naming `--provider`.

## Existing files

The same content: "already up to date". Different content: with a terminal a popup offers Replace / Show diff / Cancel; without one it exits 2 unless you pass `--force`. A hand-written workflow is never replaced silently.

## Limits

Only Rust, Node and Python are recognised. Go, C, C++ and the other [[Presets]] have no CI recipe yet ([[NEXT-PHASE]]).

Files: `src/commands/ci.rs` (`detect`, `render_github`, `render_gitlab` are pure functions). Tests: the YAML is parsed back with `serde_yaml` in unit tests, and `tests/ship_publish.rs` covers provider choice and overwrite rules.
