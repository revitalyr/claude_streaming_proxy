mod claude_client;
mod errors;
mod handlers;
mod rate_limiter;

use crate::{
    claude_client::ClaudeClient,
    handlers::{chat, health, stream_chat},
    rate_limiter::RateLimiter,
};
use axum::{routing::get, routing::post, Router};
use std::{env, net::SocketAddr, sync::Arc, time::Duration};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

// ── Shared application state ──────────────────────────────────────────────────

/// Everything the handlers need, bundled into a single cheaply-cloneable struct.
///
/// Axum clones this per-request (both fields are `Arc`-backed internally),
/// so there is no allocation overhead and no `Arc<AppState>` wrapper needed.
#[derive(Clone, Debug)]
pub struct AppState {
    pub claude_client: ClaudeClient,
    pub rate_limiter: RateLimiter,
}

// ── Router ────────────────────────────────────────────────────────────────────

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/chat", post(chat))
        .route("/chat/stream", post(stream_chat))
        .with_state(state)
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
}

// ── Background maintenance task ───────────────────────────────────────────────

/// Periodically evict stale rate-limiter entries so the DashMap doesn't grow
/// without bound over long uptime periods.
fn spawn_cleanup_task(limiter: RateLimiter) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(300)); // every 5 min
        loop {
            interval.tick().await;
            limiter.evict_stale();
            tracing::debug!("Rate limiter stale entries evicted");
        }
    });
}

// ── Entry point ───────────────────────────────────────────────────────────────

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialise structured logging. RUST_LOG env var controls verbosity.
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let api_key = env::var("ANTHROPIC_API_KEY")
        .expect("ANTHROPIC_API_KEY environment variable must be set");

    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    // Rate limiter: 20 req/min per client, max 50 concurrent requests globally.
    let rate_limiter = RateLimiter::new(20, 60, 50);
    spawn_cleanup_task(rate_limiter.clone());

    let state = AppState {
        claude_client: ClaudeClient::new(api_key),
        rate_limiter,
    };

    let router = build_router(state);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));

    tracing::info!("Listening on {addr}");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router).await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt; // for `oneshot`

    fn test_state() -> AppState {
        AppState {
            claude_client: ClaudeClient::new("test-key"),
            rate_limiter: RateLimiter::new(100, 60, 10),
        }
    }

    #[tokio::test]
    async fn health_endpoint_returns_200() {
        let app = build_router(test_state());
        let req = Request::builder()
            .uri("/health")
            .body(Body::empty())
            .unwrap();

        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn unknown_route_returns_404() {
        let app = build_router(test_state());
        let req = Request::builder()
            .uri("/does-not-exist")
            .body(Body::empty())
            .unwrap();

        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn chat_rejects_empty_body() {
        let app = build_router(test_state());
        let req = Request::builder()
            .method("POST")
            .uri("/chat")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"messages":[]}"#))
            .unwrap();

        let resp = app.oneshot(req).await.unwrap();
        // 422 Unprocessable Entity from our InvalidRequest error
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
