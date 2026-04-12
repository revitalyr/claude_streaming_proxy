@echo off

REM Set your Anthropic API key here
set ANTHROPIC_API_KEY=your-actual-api-key-here

REM Optional: Set port (defaults to 3000)
set PORT=3000

REM Optional: Set log level
set RUST_LOG=info

echo Starting Claude Streaming Proxy...
echo Make sure to replace the API key in this script with your actual key
echo Server will be available at: http://localhost:%PORT%
echo.

cargo run --bin claude_streaming_proxy
