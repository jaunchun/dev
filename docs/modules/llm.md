# llm (overview)

`src/llm/`. Shared types in `mod.rs`: `ChatRequest`, `Message`, `RemoteModel`, the `LlmProvider` trait (`chat`, `list_models`), `ModelRef` (`provider/model`, split on the first slash), `model_for(config, command)` (per-command override or default) and `complete(ctx, model, system, user, max_tokens)`, the one call commands use. Files:

| File | Role |
|---|---|
| `providers.rs` | provider table, resolution, client factory ([[providers]]) |
| `openai_compat.rs`, `ollama.rs`, `anthropic.rs`, `gemini.rs` | one client each; request building and response parsing are separate functions with unit tests |
| `http.rs` | shared `ureq` agent (5 s connect, configurable total timeout) and error text |
| `catalog.rs` | model table, live merge, cache ([[catalog]]) |
| `fit.rs` | the warnings ([[fit]]) |
| `hardware.rs` | VRAM detection ([[hardware]]) |
| `keys.rs` | keychain ([[keys]]) |

Calls are blocking and non-streaming in v0.1.0 ([[NEXT-PHASE]]). The OpenAI-compatible path is covered by an in-process mock HTTP server test.
