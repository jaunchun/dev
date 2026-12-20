# Provider resolution

A model is written `provider/model` and split on the **first** slash, so OpenRouter ids work: `openrouter/anthropic/claude-haiku-5-5`.

For provider `id`, [[providers]] builds a `Resolved` record:

1. Start from the built-in row with that id (if any): kind, base URL, key environment variable, local or cloud.
2. Overlay `[providers.<id>]` from the config: `kind`, `base_url`, `api_key_env`, `local`. A provider that exists only in the config is allowed; its kind defaults to OpenAI-compatible.
3. API key: the environment variable first, then the OS keychain ([[keys]]).
4. **Ready** means a base URL is set and, for non-local providers, a key exists. `llmhost` ships with no URL: it is not ready until you run `dev provider add llmhost`.

| Kind | Used for | Chat endpoint |
|---|---|---|
| openai | OpenAI, OpenRouter, Groq, Mistral, DeepSeek, xAI, Together, LM Studio, llama.cpp, vLLM, your LLM host | `POST {base}/chat/completions`, models: `GET {base}/models` |
| ollama | Ollama | `POST {base}/api/chat`, models: `GET {base}/api/tags` |
| anthropic | Anthropic | `POST {base}/v1/messages` with `x-api-key`, models: `GET /v1/models` |
| gemini | Google Gemini | `POST /v1beta/models/{m}:generateContent` with `x-goog-api-key` |

Built-in ids: `ollama lmstudio llamacpp vllm llmhost openai anthropic gemini openrouter groq mistral deepseek xai together`.
