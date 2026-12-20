# Safety rules

What dev promises never to do. Tests cover the ones marked (tested).

- **Never pick an option for you** when a flag is missing; it asks or fails with exit 2 ([[Popup Rules]]) (tested).
- **Never commit files it did not touch** during a release unless you tick "include uncommitted changes" (tested).
- **Never push a branch.** The release step pushes one tag, and only when you chose it ([[dev ship]]).
- **Never overwrite a tag** (tested), **an existing project folder**, **an existing theme file** or **an existing config** on init (tested).
- **Never write model output to disk unseen.** `dev commit` shows the message and asks.
- **Strip secrets before sending code to a model** ([[redact]]): assignments with names like key, secret, token, password; private key blocks; token shapes such as `sk-...`, `ghp_...`, `AKIA...`. Diffs of `.env*`, `*.pem`, `*.key` are excluded outright (tested).
- **Never print API keys.** `dev key list` shows only the source.
- **Never include secrets in a release zip.** `.env` and `.env.*` are always excluded, plus `.gitignore` rules (tested).
- **Themes cannot touch your system.** The Lua sandbox has only the string, table and math libraries; `dofile`, `loadfile`, `load`, `require` and `print` are removed; a theme that runs more than about 5 million steps or 64 MB of memory is stopped with an error (all tested). Themes are for looks.
- **A broken theme or config key never bricks dev.** Theme errors fall back to the built-in look with one warning.

Redaction is pattern-based and cannot catch every secret. Treat cloud models as seeing your diff.
