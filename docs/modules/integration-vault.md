# integration-vault

`src/integrations/vault.rs`. `daily_note(vault, format, date)` builds the file path. `upsert_section(existing, body)` replaces the text between `<!-- dev:log:start -->` and `<!-- dev:log:end -->` or appends the block; text outside the markers is never touched. `write` creates parent folders and saves. Used by [[dev log]]. Unit tested for append, replace and preserving trailing text.
