# LLM host contract

What dev assumes about the local LLM host you built. **I did not have its source, only your requirements** (a terminal-run host with llama.cpp or Ollama behind it, CLI plus web dashboard, an API other machines and apps can use). So dev treats it as a generic OpenAI-compatible server.

| Assumption | Where it matters |
|---|---|
| `POST {base_url}/chat/completions` accepts `{model, messages, max_tokens, temperature, stream:false}` and returns `choices[0].message.content` | every LLM command ([[dev commit]], [[dev todo]]) |
| `GET {base_url}/models` returns `{"data":[{"id":...}]}` (optional `context_length`) | the model picker and `dev provider test` |
| Optional `Authorization: Bearer <key>` | key read from the variable you name in `api_key_env` |
| The `base_url` includes the version prefix, for example `http://192.168.1.15:8080/v1` | you type it in `dev provider add llmhost` |

There is deliberately **no default URL or port**: dev will not invent one. Run `dev provider add llmhost`, give the URL, and it immediately lists the models it finds. If the host exposes its own non-OpenAI API only, add a client in `src/llm/` (copy `ollama.rs`, implement `LlmProvider`, add a `Kind` in `providers.rs`) ([[providers]]).

If your host runs Ollama inside it, you can also set `kind = "ollama"` for the same `[providers.llmhost]` entry.

Because the host is `local = true`, the fit gate treats it as private. If you expose it to the internet, set `local = false` in its entry so dev warns that code leaves your machines ([[Model Fit Warnings]]).
