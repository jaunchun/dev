# ui-fuzzy

`src/ui/fuzzy.rs`. `score(query, text) -> Option<i32>`: every whitespace-separated term must match as a subsequence, case-insensitively. Points for each matched character, a bonus for consecutive characters and for matches at word starts, a penalty for gaps, and a large bonus when the term appears as an exact substring (so typing a full model name puts it first). `None` means no match. The `Fuzzy` popup sorts by score, ties by original order ([[ui-popup]]).
