# dev ship

Bump the version, write the changelog, commit and tag, build a zip, and optionally make a GitHub/GitLab release, a Docker image and a pil push.

```
dev ship [--small | --patch | --minor | --major] [--dry-run] [--out DIR] [--test] [--publish-dry-run]
```

## The popup rule applied here

| You typed | What happens |
|---|---|
| `dev ship` | Popup 1: what kind of version bump is this? Popup 2: what should ship do? (checkbox list, includes **Dry run**) |
| `dev ship --minor` | No popups. Steps come from `[ship.steps]` in the config. |
| `dev ship --dry-run` | Popup 1 (bump), then popup 2 with Dry run pre-ticked. |
| `dev ship` in a pipe or CI | Exit code 2: `choose a bump type with --small, --patch, --minor or --major` |
| two bump flags | clap refuses (they are one argument group) |

Dry run is not a bump type, so it is a checkbox and a flag, never an option in the bump list. See [[Popup Rules]].

## Popup 1: the bump

Shown as `small | patch | minor | major` with the next version under the highlighted one, for example `0.1.0 → 0.2.0 · new features`. A star marks the **recommendation** computed from commits since the last `v*` tag ([[Conventional Commits]], [[Bump Types]]). The strip above the box is the diff since that tag (files, +added, -deleted, five squares), like GitHub. Keys: arrows, Enter, numbers `1-4`, letters, mouse click, Esc to cancel ([[ui-popup]]).

## New in v0.2.0: test, docs and publish steps

| Step | Config key | What it does |
|---|---|---|
| Run the tests first | `ship.steps.test` (or `--test`) | `cargo test`, `npm test` (only a real test script), `python -m pytest` (only with tests). **Before anything is changed**: a failure stops the release with "nothing was changed" ([[integration-publish]]) |
| Regenerate docs first | `ship.steps.docs` | [[dev docs]], you review every file; changed docs go in the release commit. Interactive only: without a terminal the step is skipped with a note |
| Publish to crates.io / npm / PyPI | `publish_cargo`, `publish_npm`, `publish_pypi` | `cargo publish`, `npm publish`, `python -m build` + `twine upload`. Only offered when it can work (a manifest, the tool installed, not `publish = false` / `"private": true`); a configured step that cannot work is skipped with the reason |
| Publish as a rehearsal | `--publish-dry-run` | `cargo publish --dry-run`, `npm publish --dry-run`, `twine check`; uploads nothing. The flag also turns on the publish steps for every ecosystem that can be published |

Publishing cannot be undone, so in a terminal each real publish asks once more ("Publish name X to crates.io? This cannot be undone."). Run from a script with the step configured, it publishes without asking: that is what you configured.

## What a run does, in order

0. If chosen: run the tests, then regenerate the docs.
1. Find the project root: nearest folder up from here with `.git`, `VERSION`, `Cargo.toml`, `package.json`, `pyproject.toml` or `.pil` ([[project]]).
2. Read the current version: `VERSION`, else `Cargo.toml`, `package.json`, `pyproject.toml`. None found means 0.0.0.
3. Compute the next version ([[bump]]) and print the plan.
4. Update every version file that exists ([[project]]). If none exists, create `VERSION`. For Cargo projects it also runs `cargo update --workspace --offline` so `Cargo.lock` matches, and includes the lock in the release commit when it is tracked.
5. Prepend a section to `CHANGELOG.md` grouped as Breaking changes, Features, Fixes, Other ([[changelog]]).
6. `git add` only the files it touched, `git commit "chore(release): vX.Y.Z" --only -- those files`, then an annotated tag `vX.Y.Z` ([[git]]). Other uncommitted changes stay out of the commit unless you tick **Include uncommitted changes** (`git add -A`). The plan tells you how many are left out.
7. Optional: publish ([[integration-publish]]). It comes **before** the zip, because the zip lands in an untracked `dist/` folder and `cargo publish` refuses to run when git sees untracked files. Python packages are built into `dist/pypi/`, which is emptied first so an old wheel is never uploaded.
7b. Zip the project to `dist/<name>-vX.Y.Z.zip` with a top folder `<name>-vX.Y.Z/`. It respects `.gitignore` and always skips `.git`, `.pil`, `node_modules`, `target`, `.venv`, `venv`, `__pycache__`, `dist`, `.env`, `.env.*` ([[zipper]]).
8. Optional: `docker build -t name:X.Y.Z -t name:latest .` ([[integration-docker]]).
9. Optional: push the tag and create a GitHub release with `gh`, or GitLab with `glab`, attaching the zip ([[integration-forge]]). **It pushes only the tag, never your branch.**
10. Optional: `pil push` ([[integration-pil]]).

Steps that do not apply are not offered (no Docker step without a `Dockerfile` and `docker` on PATH, and so on). Order matters: the zip is built after the commit so it contains the new version and changelog.

## `small` versus `patch`

Both add 1 to the patch number. `small` exists for tiny edits and is the right pick when there are **no new commits**: it still ships. `patch` is meant for "I fixed bugs". The recommendation never picks `small`.

## Safety

- It refuses when the tag already exists.
- A dry run writes nothing, not even the `dist` folder.
- If the project folder is inside a bigger git repository, the git steps are skipped with a message, because tagging a sub-project in a monorepo needs a policy this version does not have.
- Nothing is pushed except the tag, and only when you chose the release step.

## Files

`src/commands/ship.rs` plus [[integration-publish]], [[bump]], [[changelog]], [[conventional]], [[git]], [[project]], [[zipper]]. Tests: `tests/cli.rs` (`ship_*`), `tests/ship_publish.rs` (tests-first, failing tests stop everything, publish dry runs, publish before zip, things that cannot be published are skipped with a reason; fake `cargo`/`npm`/`python3` programs on PATH record every call, so nothing is really published) and unit tests in `ship.rs`.
