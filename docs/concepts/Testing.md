# Testing

`cargo test` runs three layers:

1. **Unit tests** next to the code (85 at v0.1.0): popup key handling without a terminal, fuzzy scoring, theme parsing and sandboxing, diffstat parsing, bump math, Conventional Commit parsing, changelog rendering, version-file editing that keeps formatting, zip exclusions, redaction, provider resolution, model catalog merging, every fit rule, parsing of each provider's JSON, and a real HTTP round trip against an in-process mock server.
2. **End-to-end tests** in `tests/cli.rs` (14): the real binary against temporary git repos with `DEV_HOME` pointing at a temp folder. Covers `ship` (dry run, minor, small with a dirty tree, existing tag, outside a project, non-interactive error), themes, `new` then `ship`, `status` and `log`, `config`, `model --list` offline.
3. **Docs tests** in `tests/docs.rs` (3): every `//! Doc:` pointer exists, every wikilink resolves to exactly one note, every command has a note.

## What the tests cannot see

The popup is verified by driving the real binary in a pseudo-terminal and reading the rendered screen (rounded box, chips, colours, mouse click, Esc, narrow fallback, fuzzy filtering, provider add and commit flows against a mock OpenAI-compatible host). That harness was throwaway Python (`pyte`), not part of the repository. If you want it permanent, port it to a `tests/pty.rs` using the `portable-pty` and `vt100` crates ([[NEXT-PHASE]]).

Nothing was run on Windows. See [[Windows Notes]].
