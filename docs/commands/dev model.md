# dev model

Pick the model dev uses, with warnings when it is a bad match.

```
dev model [--for commit|todo] [--refresh] [--list]
```

## What it shows

A fuzzy list ([[ui-fuzzy]]) of every model: the bundled table merged with live lists from each configured provider ([[catalog]]). Each row has availability (`● ready`, `○ offline`, `○ needs setup`, `○ not installed`), context, size, price if known, and tags (`coding`, `vision`, `reasoning`, `fast`, `tools`, `local`, `cloud`). Under the list, three lines describe the highlighted model: the fit warnings from [[fit]], worst first, with a "try X" suggestion when one exists. Your GPU memory comes from `nvidia-smi` or `hardware.vram_gb` ([[hardware]]).

## What it writes

You choose whether the model is for everything or one command (`commit`, `todo`). It edits `~/.devrc.toml` in place with `toml_edit`, so your comments survive: `[llm] provider/model` or `[llm.commands] <cmd>`. If the model has a Bad finding it asks for confirmation, defaulting to No.

`--list` (and any non-interactive run) prints providers with their state and the model table instead. Provider lists are cached for an hour (20 seconds for local servers); `--refresh` bypasses the cache.

Why the warnings exist: [[Main Idea]]. Files: `src/commands/model.rs`.
