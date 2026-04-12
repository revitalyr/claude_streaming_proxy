#!/bin/bash

# Set your Anthropic API key here
export ANTHROPIC_API_KEY="your-actual-api-key-here"

# Optional: Set port (defaults to 3000)
export PORT=3000

# Optional: Set log level
export RUST_LOG=info

echo "Starting Claude Streaming Proxy..."
echo "Make sure to replace the API key in this script with your actual key"
echo "Server will be available at: http://localhost:${PORT:-3000}"
echo ""

cargo run --bin claude_streaming_proxy
