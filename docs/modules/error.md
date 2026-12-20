# error

`src/error.rs`. `DevError` has three kinds: `Cancelled` (exit 130), `Usage` and `NotInteractive` (exit 2). Anything else is a plain `anyhow` error (exit 1). `usage("...")` builds a usage error. `exit_code(&err)` inspects the error chain. See [[Exit Codes]].
