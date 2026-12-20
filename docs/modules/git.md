# git

`src/git.rs`. Thin wrappers that run the `git` program (no libgit2): `run` (error on failure, with stderr), `try_run` (None on failure or empty), `root_of`, `last_tag` (latest `v[0-9]*` tag), `commits_since(tag)` (hash, subject, body, parsed from a record-separated format), `shortstat`, `dirty_count`, `branch`, `ahead_behind`, `stale_branches`, `remote_url`, `staged_diff` (excludes `.env*`, `*.pem`, `*.key`). Used by nearly every command. Needs git 2.x on PATH.
