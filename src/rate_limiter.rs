use crate::errors::{AppError, Result};
use dashmap::DashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

/// Per-client rate limit state stored in a lock-free DashMap.
#[derive(Debug)]
struct ClientState {
    request_count: u32,
    window_start: Instant,
}

/// Shared, thread-safe rate limiter.
///
/// Uses `DashMap` (sharded RwLock internally) for per-client state instead of
/// a single `Mutex<HashMap>` — reduces contention under high concurrency.
/// A `Semaphore` caps total in-flight requests across all clients.
#[derive(Clone, Debug)]
pub struct RateLimiter {
    /// Per-client request counts within the current window.
    clients: Arc<DashMap<String, ClientState>>,
    /// Maximum requests per client per window.
    max_per_window: u32,
    /// Length of the rolling window.
    window: Duration,
    /// Global cap on simultaneous in-flight requests.
    global_semaphore: Arc<Semaphore>,
}

impl RateLimiter {
    pub fn new(max_per_window: u32, window_secs: u64, max_concurrent: usize) -> Self {
        Self {
            clients: Arc::new(DashMap::new()),
            max_per_window,
            window: Duration::from_secs(window_secs),
            global_semaphore: Arc::new(Semaphore::new(max_concurrent)),
        }
    }

    /// Check (and consume) a request slot for `client_id`.
    ///
    /// Returns `Ok(())` if allowed, or `Err(AppError::RateLimitExceeded)` if the
    /// client has exhausted its window quota.
    pub fn check(&self, client_id: &str) -> Result<()> {
        let now = Instant::now();

        let mut entry = self
            .clients
            .entry(client_id.to_string())
            .or_insert_with(|| ClientState {
                request_count: 0,
                window_start: now,
            });

        // Roll the window forward if expired.
        if now.duration_since(entry.window_start) >= self.window {
            entry.request_count = 0;
            entry.window_start = now;
        }

        if entry.request_count >= self.max_per_window {
            let elapsed = now.duration_since(entry.window_start);
            let retry_after = self.window.saturating_sub(elapsed).as_secs().max(1);

            return Err(AppError::RateLimitExceeded {
                client_id: client_id.to_string(),
                retry_after_secs: retry_after,
            });
        }

        entry.request_count += 1;
        Ok(())
    }

    /// Acquire a global concurrency permit.
    /// Returns a permit that releases when dropped (RAII).
    pub async fn acquire_global_permit(
        &self,
    ) -> std::result::Result<tokio::sync::SemaphorePermit<'_>, tokio::sync::AcquireError> {
        self.global_semaphore.acquire().await
    }

    /// Evict stale client entries to avoid unbounded memory growth.
    /// Should be called periodically (e.g., every 5 minutes via a background task).
    pub fn evict_stale(&self) {
        let now = Instant::now();
        self.clients
            .retain(|_, state| now.duration_since(state.window_start) < self.window * 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_requests_within_limit() {
        let limiter = RateLimiter::new(3, 60, 10);
        assert!(limiter.check("client_a").is_ok());
        assert!(limiter.check("client_a").is_ok());
        assert!(limiter.check("client_a").is_ok());
    }

    #[test]
    fn rejects_requests_exceeding_limit() {
        let limiter = RateLimiter::new(2, 60, 10);
        assert!(limiter.check("client_b").is_ok());
        assert!(limiter.check("client_b").is_ok());
        let result = limiter.check("client_b");
        assert!(matches!(result, Err(AppError::RateLimitExceeded { .. })));
    }

    #[test]
    fn independent_limits_per_client() {
        let limiter = RateLimiter::new(1, 60, 10);
        assert!(limiter.check("client_c").is_ok());
        assert!(limiter.check("client_d").is_ok()); // different client — own quota
        assert!(limiter.check("client_c").is_err());
    }

    #[test]
    fn window_resets_after_expiry() {
        let limiter = RateLimiter::new(1, 0, 10); // 0-second window = always expired
        assert!(limiter.check("client_e").is_ok());
        // Window has "expired" (0s), so counter resets on next call.
        assert!(limiter.check("client_e").is_ok());
    }
}
