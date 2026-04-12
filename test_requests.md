# Test Requests for Claude Streaming Proxy

## Health Check
```bash
curl http://localhost:3000/health
```

## Streaming Chat Request
```bash
curl -N -X POST http://localhost:3000/chat/stream \
  -H 'Content-Type: application/json' \
  -d '{
    "messages": [{"role": "user", "content": "Explain Rust ownership in 3 sentences"}],
    "system": "You are a concise Rust teacher.",
    "max_tokens": 256
  }'
```

## Blocking Chat Request
```bash
curl -X POST http://localhost:3000/chat \
  -H 'Content-Type: application/json' \
  -d '{
    "messages": [{"role": "user", "content": "Hello! How are you?"}]
  }'
```

## With Client ID (for rate limiting)
```bash
curl -N -X POST "http://localhost:3000/chat/stream?client_id=test_user" \
  -H 'Content-Type: application/json' \
  -d '{
    "messages": [{"role": "user", "content": "What is the capital of France?"}]
  }'
```
