# Exit codes

| Code | Meaning | Source |
|---|---|---|
| 0 | Success (including a dry run) | |
| 1 | A runtime failure: git failed, a provider answered an error, a file could not be written | any `anyhow` error |
| 2 | Usage: bad flags, missing choice in a non-interactive run, not inside a project, unknown provider, planned command | `DevError::Usage` and `NotInteractive` ([[error]]) |
| 130 | Cancelled with Esc or Ctrl+C | `DevError::Cancelled` |

clap's own argument errors also exit with 2. Scripts can rely on these.
