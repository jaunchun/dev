# conventional

`src/conventional.rs`. `parse(subject, body)` returns kind, scope, breaking flag and description ([[Conventional Commits]]). `recommend(parsed)` gives `Major` for any breaking change, `Minor` for any `feat`, `Patch` otherwise, `None` for no commits. `recommendation_reason` produces text like `2 feat, 1 fix` for the popup.
