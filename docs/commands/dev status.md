# dev status

One table for every project in `projects_dir` plus the project you are standing in.

Columns: project, branch, state (`clean` or `N changed`), sync (`↑ahead ↓behind` against the upstream, `-` without one), version, tools (`git`, `pil`, `cargo`, `npm`, `pip`, `docker`, `github-actions`, `gitlab-ci`). Dirty projects sort first. Below the table: stale local branches (no commit for over 30 days) and, when you are inside a pil project and `pil` is installed, the output of `pil status` ([[integration-pil]]).

It never changes anything and works without a terminal. File: `src/commands/status.rs`; git helpers in [[git]].
