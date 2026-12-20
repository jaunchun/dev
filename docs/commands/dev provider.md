# dev provider

```
dev provider            # same as list
dev provider list
dev provider add [ID]
dev provider test [ID]
```

- `list`: every provider, local or cloud, its URL and whether it is ready (a URL is set, and a key is present when one is needed).
- `add`: popups for what API it speaks (OpenAI-compatible, Ollama, Anthropic, Gemini), base URL, whether it is on your own machines, and the environment variable holding its key. With no ID it offers "Your LLM host" (id `llmhost`) or a custom endpoint. It writes `[providers.<id>]` and immediately lists the provider's models as a test.
- `test`: the same model-list probe for an existing provider.

Details of how keys and URLs are resolved: [[Provider Resolution]]. What dev assumes about your own host: [[llmhost contract]]. Files: `src/commands/provider.rs`, [[providers]].
