# diffprep

`src/diffprep.rs`. Turns "whatever is staged" into the text a model should read, for [[dev commit]].

- `is_noise(path)`: lockfiles, `*.min.js`, `*.min.css`, `*.map`, `*.svg`. The same list, as git pathspecs, is `git::NOISE_EXCLUDES`, which keeps them out of `git diff` in the first place.
- `split_diff`: one `(path, text)` per file, `index` lines dropped.
- `fair_share(files, budget, line_cap)`: sorts files by size and gives each an equal share of what is left, so small files are whole and big ones are trimmed to the same size; a file that gets less than 40 tokens becomes a one-line stub (`[path: +12 -3, no room to show it]`). Every file stays represented. For a first commit each file is first limited to 120 lines.
- `prepare(...)`: builds the user message. First commit: `This is the FIRST commit of a new repository.`, project, description, ecosystems, totals, file list, README start, generated files (not shown), and the start of each file. Later commits: recent subjects, changed files with counts, generated files, the staged diff. Only generated files changed? It says so and still gives the model the list.
- `looks_malformed(msg)`: JSON, a diff, a `+` line or a first line over 120 characters is not a commit message ([[Context Windows]]).
- `manifest_description`, `readme_head`: read `description` from `Cargo.toml`, `package.json` or `pyproject.toml` without ever panicking on a missing key (a v0.2.0 regression test covers a manifest with no description).

Tests: 10 unit tests, and `tests/commit.rs` runs the real binary against a mock model server.
