# Contributing

Contributions are welcome! Bug reports, thoughtful feature ideas, documentation improvements, and code changes are all appreciated. Please open an issue first for large changes so we can agree on the approach before you spend time implementing it.

## Before you start

- Check existing issues and pull requests to avoid duplicating work.
- Keep changes focused and explain the problem they solve.
- Do not include secrets, credentials, or personal data in issues, commits, or pull requests.

## Development

This project is written in Rust. Install a Rust toolchain, then run these checks from the repository root before opening a pull request:

```sh
cargo fmt --check
cargo test
```

If a check cannot be run, mention that and why in your pull request. Include relevant tests for behavior changes, and update documentation when user-facing behavior or commands change.

The repository includes VS Code and Zed project settings for Rust formatting and editor support.

## Pull requests

Open a pull request with a clear summary, the reason for the change, and any relevant issue links. Describe how you tested it and call out any known limitations. Keep the diff focused and be prepared to discuss and revise the change.

### AI-use disclosure

AI tools are welcome as part of contributing; their use does not disqualify a contribution. If you used AI to help create or change code, tests, or documentation, disclose that in the pull request: name the tool(s) and briefly describe how you used them. If you did not use AI, say so. Review and understand every submitted change yourself, verify generated suggestions, and take responsibility for the contribution.

## Reporting issues

Use the issue form when possible. Include enough detail to understand the problem or proposal, but avoid posting private information or unredacted logs that may contain secrets.
