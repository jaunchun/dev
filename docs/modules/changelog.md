# changelog

`src/changelog.rs`. `render_section(version, date, commits, small)` builds `## [X.Y.Z] - date` with groups Breaking changes, Features, Fixes (fix and perf) and Other, each line `**scope:** description (short hash)`. An empty release says "Small change." for `small`, otherwise "No commits since the last release." `prepend(path, section)` keeps exactly one `# Changelog` header and puts the newest section first. Used by [[dev ship]].
