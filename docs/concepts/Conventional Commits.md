# Conventional Commits

Commit subjects shaped `type(scope)!: description`, with types `feat`, `fix`, `perf`, `refactor`, `docs`, `style`, `test`, `build`, `ci`, `chore`, `revert`. A `!` after the type or a `BREAKING CHANGE:` line in the body marks a breaking change. Anything else is kind "Other".

dev reads them in [[conventional]] to recommend a bump and to group the changelog ([[changelog]]). [[dev commit]] writes them. The parser is forgiving: a subject it cannot parse is "Other" and still appears in the changelog under Other.
