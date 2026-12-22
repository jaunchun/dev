# Streaming and retries

## Streaming

`dev commit` shows the message while the model writes it. All four client families stream:

| Client | Wire format | Where the text and counts are |
|---|---|---|
| OpenAI-compatible (LM Studio, llama.cpp, vLLM, OpenAI, Groq, OpenRouter, your LLM host...) | server-sent events, `stream: true` plus `stream_options.include_usage` | `choices[0].delta.content`, final `usage` |
| Ollama | line-delimited JSON | `message.content`; last line has `prompt_eval_count`, `eval_count` |
| Anthropic | server-sent events | `content_block_delta`, `message_start` / `message_delta` usage |
| Gemini | `:streamGenerateContent?alt=sse` | `candidates[0].content.parts[].text`, `usageMetadata` |

A server that rejects streaming (HTTP 400, 404, 422 or 501 on the first request) is asked again without it, automatically. An error in the middle of a stream is reported with the server's own message. An empty stream is an error, never an empty commit.

Streamed requests use a **per-read** timeout: `llm.timeout_secs` is how long the server may stay silent, not how long the whole answer may take. That is what lets a slow local model write a long README.

Turn it off with `dev config set llm.stream false`. Non-interactive runs (pipes, CI) do not print the stream; they print the finished message once.

## Retries

HTTP 408, 429, 500, 502, 503, 504 and 529 are retried with doubling waits (0.5 s, 1 s, 2 s), at most `llm.retries` times (default 3). A `Retry-After` header is obeyed (capped at 30 s). Other errors (400, 401, 403, 404...) are never retried: they would fail again. A retry prints one line to stderr: `dev: openai answered HTTP 429; retrying in 1.0s (1/3)`. `dev config set llm.retries 0` turns it off. A server that is not running at all is not retried; that is a different problem and `dev doctor` explains it.

Code: `src/llm/http.rs` (`send_with_retry`, `backoff_delay`, `read_sse`, `read_ndjson`), the four client files, and `llm::complete_streaming`. Tests use an in-process mock server that returns 503/429 and then 200.
