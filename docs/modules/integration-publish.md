# integration-publish

`src/integrations/publish.rs`. Plans the commands behind [[dev ship]]'s test and publish steps. Planning is pure (project files and "which programs exist" go in, commands come out), so it is tested without installing anything.

- `test_steps(root, has)`: `cargo test` when there is a `Cargo.toml`; `npm test` when `package.json` has a real `test` script (npm's "no test specified" placeholder does not count); `python -m pytest` when there is a `pyproject.toml` and a `tests/` folder or pytest configuration.
- `publish_blocker(root, eco, has, py_modules_ok)`: why an ecosystem cannot be published, in words: `publish = false`, a workspace root with no `[package]`, `"private": true`, tool not installed (with the install command for your distribution, see [[platform]]), or "needs the build and twine packages".
- `detect(root)`: which manifests exist and each one's blocker.
- `publish_plan(root, eco, dry, out_dir, has)`: `cargo publish`, `npm publish` or, for PyPI, `python -m build --outdir <out>/pypi` then `twine upload`. With `dry`: `cargo publish --dry-run`, `npm publish --dry-run`, `twine check`; nothing is uploaded.
- `clean_pypi_dir`: empties `<out>/pypi` before a build so an old wheel is never uploaded again.

Order inside ship: tests first (before anything changes), publishing after the tag and **before** the zip, because the zip lands in an untracked folder and `cargo publish` refuses to run with untracked files ([[dev ship]]). Tests use shim programs on `PATH` that record how they were called (`tests/ship_publish.rs`), so nothing is ever really published.
