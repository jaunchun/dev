# tokens

`src/llm/tokens.rs`. Token counting without a tokenizer, plus learning from real numbers.

- `estimate(text)`: splits text into runs (letters, digits, whitespace, punctuation, other characters) and charges each run what BPE tokenizers typically charge: about one token per 4 letters, per 3 digits, one per newline run, merged punctuation, one per CJK character. Roughly within 20% on English and code; far better than "characters divided by 3", which was off by 40% on prose and 2x on long words. It is a heuristic on purpose: every model family tokenizes differently.
- `trim_to_tokens(text, max)`: cuts at a line boundary so the result costs at most `max` (binary search over lines; a single huge line is cut by characters). `split_by_tokens` cuts a text into consecutive pieces.
- `Calibration`: a factor per `provider/model` in `~/.dev/token-calibration.json`. After a streamed call the provider reports the real prompt size; `record` blends `actual / estimate` into the factor (30% new, 70% old, clamped 0.5 to 2.0; prompts under 200 tokens are ignored because template overhead dominates them). `estimate_for(spec, text)` applies it.

Used by [[diffprep]], [[docsgen]], `llm::complete_streaming`, and `Task::commit(prompt_tokens)` / `Task::docs` in [[fit]]. Background: [[Context Windows]].
