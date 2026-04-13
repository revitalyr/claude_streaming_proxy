# claude-streaming-proxy

A production-grade async streaming proxy built in Rust that forwards requests to the Anthropic Claude API with real-time Server-Sent Events (SSE) delivery.

This proxy supports multiple providers:

- **Claude (Anthropic)**
- **OpenAI**
- **Ollama (local / self-hosted)**

## Architecture Overview

```
Client
  │
  │  POST /chat/stream  (SSE)
  │  POST /chat         (blocking)
  │  GET  /health
  ▼
┌─────────────────────────────────────┐
│           Axum HTTP Server          │
│         (Tokio async runtime)       │
│                                     │
│  ┌──────────────┐  ┌─────────────┐  │
│  │  RateLimiter │  │  Handlers   │  │
│  │  (DashMap)   │  │             │  │
│  │  per-client  │  │ stream_chat │  │
│  │  semaphore   │  │ chat        │  │
│  └──────┬───────┘  └──────┬──────┘  │
│         │                 │         │
│         └────────┬────────┘         │
│                  │                  │
│         ┌────────▼────────┐         │
│         │  ClaudeClient   │         │
│         │  (reqwest pool) │         │
│         └────────┬────────┘         │
└──────────────────┼──────────────────┘
                   │ HTTPS + SSE
                   ▼
         Anthropic Claude API
```

## Key Design Decisions

### Async Runtime: Tokio
All I/O is non-blocking. The Tokio multi-thread runtime schedules tasks across CPU cores, so a slow Claude response never blocks other requests.

### Streaming: SSE over Byte Stream
Claude's API returns raw SSE bytes. We parse frames line-by-line from the `reqwest` byte stream using `async_stream::try_stream!`, yield text deltas immediately, and forward them to the HTTP client as Axum `Sse<impl Stream>`. Zero intermediate buffering of the full response.

### Concurrency Safety
- **`DashMap`** replaces `Mutex<HashMap>` for per-client rate-limit state — internally sharded RwLock, ~8× less contention at high parallelism.
- **`Semaphore`** caps global in-flight requests to bound memory usage under burst load.
- **`Arc`** wraps shared state; `AppState` implements `Clone` so Axum can hand each handler a cheap clone without a central lock.

### Error Handling
- `thiserror` derives `Display` / `Error` on `AppError` variants — no manual `impl`.
- `AppError` implements `IntoResponse` so handlers return `Result<T, AppError>` naturally.
- `anyhow` used at the binary boundary (`main`) where we want ergonomic `?` chaining.

### Memory Safety
Standard Rust ownership guarantees: no `unsafe`, no manual `free`, no dangling references. The borrow checker enforces that the `ClaudeClient` reference in `stream_chat` outlives the stream it creates.

## Endpoints

| Method | Path            | Description                          |
|--------|-----------------|--------------------------------------|
| GET    | `/health`       | Liveness probe                        |
| POST   | `/chat`         | Blocking chat (collects full response)|
| POST   | `/chat/stream`  | Streaming chat via SSE               |

### Rate Limiting

Query param `?client_id=<id>` enables per-client limiting (defaults to `"anonymous"`).
Current limits: **20 req/min** per client, **50 concurrent** globally.

## Usage

```bash
# Build
cargo build --bin claude_streaming_proxy

# Run (Claude)
export ANTHROPIC_API_KEY=sk-ant-...
cargo run --bin claude_streaming_proxy -- --provider claude --port 3000
```

### CLI options

- **`--provider`**: `claude` | `openai` | `ollama` (default: `claude`)
- **`--api-key`**: optional for `ollama`, required for `claude` / `openai` (unless present in env/config)
- **`--port`**: port to bind (default: `3000`)
- **`--config`**: path to TOML config (default: `config.toml`)

### Configuration loading precedence

Values are resolved in this order (highest to lowest):

- **Command line arguments**
- **Environment variables**
- **`config.toml`**
- **Built-in defaults**

### `config.toml` example (multi-provider)

```toml
[server]
port = 3000

[providers.claude]
api_key = "${ANTHROPIC_API_KEY}"
model = "claude-sonnet-4-20250514"
base_url = "https://api.anthropic.com"
timeout_seconds = 120
max_tokens = 4096

[providers.openai]
api_key = "${OPENAI_API_KEY}"
model = "gpt-4"
base_url = "https://api.openai.com/v1"
timeout_seconds = 120
max_tokens = 4096

[providers.ollama]
model = "qwen2.5-coder:7b"
base_url = "http://localhost:11434"
timeout_seconds = 120
max_tokens = 4096
stream = true
```

## Ollama (local / self-hosted)

Ollama does **not** require an API key by default.

```bash
# Run proxy using Ollama (no API key required)
cargo run --bin claude_streaming_proxy -- --provider ollama --port 8000
```

If your Ollama instance is not on `localhost`, set it in `config.toml` via:

`[providers.ollama] base_url = "http://<host>:11434"`

### Stream a response

```bash
curl -N -X POST http://localhost:3000/chat/stream \
  -H 'Content-Type: application/json' \
  -d '{
    "messages": [{"role": "user", "content": "Explain Rust ownership in 3 sentences"}],
    "system": "You are a concise Rust teacher.",
    "max_tokens": 256
  }'
```

Each SSE event:
```
data: Rust's ownership system ensures
data: each value has exactly one owner.
data: When the owner goes out of scope, the value is dropped automatically.
event: done
data: [DONE]
```

### Blocking request

```bash
curl -X POST http://localhost:3000/chat \
  -H 'Content-Type: application/json' \
  -d '{"messages": [{"role": "user", "content": "Hello"}]}'
```

### Health check

```bash
curl http://localhost:3000/health
```

## Running Tests

```bash
cargo test
```

Test coverage includes:
- Rate limiter: window logic, per-client isolation, window reset
- SSE parser: delta extraction, unknown events, message stop
- Handler validation: empty messages, token limits
- Router: health probe, 404 behaviour, request rejection

## Project Structure

```
src/
├── main.rs           — Tokio entrypoint, router, AppState, background cleanup
├── handlers.rs       — Axum route handlers (stream_chat, chat, health)
├── claude_client.rs  — Async Claude API client with SSE stream parsing
├── rate_limiter.rs   — Per-client + global concurrency control
└── errors.rs         — Typed errors with HTTP response mapping
```
