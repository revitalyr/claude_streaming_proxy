# Project Documentation

This folder contains the interactive technical documentation for **claude-streaming-proxy**.

## Files

- `index.html`: The main interactive documentation page.
- `mermaid-height-util.js`: Utility script for diagram scaling and container management.

## How to View

Simply open `index.html` in any modern web browser.

> **Note:** An active internet connection is required to load the Mermaid.js library from the CDN.

## Documentation Sections

1.  **Overview**: High-level system architecture and feature summary.
2.  **Architecture**: Sequence diagram showing component interaction for chat requests.
3.  **API Flow**: Detailed request lifecycle flowchart from validation to SSE delivery.
4.  **Security**: Visualization of the multi-layered protection (API keys, Rate limiting, Concurrency control).
5.  **Deployment**: Build and deployment pipeline overview.

## Features of this Documentation

- **Interactive Tabs**: Seamless switching between different technical views.
- **Diagram Scaling**: Use the `+` / `-` buttons on any diagram to zoom in for detail or zoom out for context.
- **Responsive Design**: Mobile-friendly layout with vertical tab navigation.