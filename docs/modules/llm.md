# llm (overview)

`src/llm/`. Shared types in `mod.rs`: `ChatRequest`, `Message`, `RemoteModel`, the `LlmProvider` trait (`chat`, `chat_stream`, `list_models`), `Usage` and `Completion` (text plus the token counts a provider reports), `ModelRef` (`provider/model`, split on the first slash), `model_for(config, command)` (per-command override or default) `complete(...)` for simple one-shot calls and `complete_streaming(ctx, model, system, user, max_tokens, num_ctx, on_text)`, which streams, tells the callback about each piece and teaches [[tokens]] from the reported counts. Files:

| File | Role |
|---|---|
| `providers.rs` | provider table, resolution, client factory ([[providers]]) |
| `openai_compat.rs`, `ollama.rs`, `anthropic.rs`, `gemini.rs` | one client each; request building and response parsing are separate functions with unit tests |
| `http.rs` | shared `ureq` agents (5 s connect; a total timeout for plain calls, a per-read timeout for streams), retry with backoff, server-sent-event and line-JSON readers, and a mock server for tests ([[Streaming and Retries]]) |
| `tokens.rs` | token estimates and calibration ([[tokens]]) |
| `catalog.rs` | model table, live merge, cache ([[catalog]]) |
| `fit.rs` | the warnings ([[fit]]) |
| `hardware.rs` | VRAM detection ([[hardware]]) |
| `keys.rs` | API key storage ([[keys]]) |

Streaming, retries and token counting arrived in v0.2.0. All four clients stream and are covered by in-process mock-server tests; background on window sizes is in [[Context Windows]].
