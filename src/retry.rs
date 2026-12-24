//! Retry logic with exponential backoff for API requests.

use crate::error::{Error, Result};
use std::time::Duration;
use tokio::time::{sleep, Instant};

/// Configuration for retry behavior.
#[derive(Debug, Clone)]
pub struct RetryConfig {
    /// Maximum number of retry attempts.
    pub max_retries: u32,

    /// Initial backoff duration.
    pub initial_interval: Duration,

    /// Maximum backoff duration.
    pub max_interval: Duration,

    /// Multiplier for exponential backoff.
    pub multiplier: f64,

    /// Maximum elapsed time before giving up.
    pub max_elapsed_time: Option<Duration>,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            initial_interval: Duration::from_millis(500),
            max_interval: Duration::from_secs(30),
            multiplier: 2.0,
            max_elapsed_time: Some(Duration::from_secs(120)),
        }
    }
}

impl RetryConfig {
    /// Create a new retry configuration.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set maximum number of retries.
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    /// Set initial backoff interval.
    pub fn initial_interval(mut self, interval: Duration) -> Self {
        self.initial_interval = interval;
        self
    }

    /// Set maximum backoff interval.
    pub fn max_interval(mut self, interval: Duration) -> Self {
        self.max_interval = interval;
        self
    }
}

/// Retry a request operation with exponential backoff.
///
/// This function will retry the operation if it fails with a retryable error
/// (network errors, rate limits, server errors).
///
/// `max_retries` counts every attempt here, the first one included.
pub async fn retry_request<T, F, Fut>(config: &RetryConfig, operation: F) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T>>,
{
    retry_while(config, config.max_retries, is_retryable_error, operation).await
}

/// Repeat an operation while `may_retry` allows it, with a wait before every repeat.
///
/// Gives up after `max_attempts`, or when the next wait would go past `max_elapsed_time`.
pub(crate) async fn retry_while<T, F, Fut>(
    config: &RetryConfig,
    max_attempts: u32,
    may_retry: impl Fn(&Error) -> bool,
    mut operation: F,
) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T>>,
{
    let start = Instant::now();
    let mut current_interval = config.initial_interval;
    let mut attempts = 0;

    loop {
        match operation().await {
            Ok(value) => return Ok(value),
            Err(err) => {
                attempts += 1;

                let out_of_time = config
                    .max_elapsed_time
                    .is_some_and(|limit| start.elapsed() + current_interval > limit);

                // If not retryable, out of retries or out of time, return error
                if !may_retry(&err) || attempts >= max_attempts || out_of_time {
                    return Err(err);
                }

                #[cfg(feature = "tracing")]
                tracing::warn!(error = %err, "Request failed, will retry");

                // Wait before retrying
                sleep(current_interval).await;

                // Calculate next backoff interval
                current_interval =
                    Duration::from_secs_f64(current_interval.as_secs_f64() * config.multiplier)
                        .min(config.max_interval);
            }
        }
    }
}

/// Determine if an error is retryable.
pub fn is_retryable_error(error: &Error) -> bool {
    match error {
        Error::Http(e) => !e.is_builder(), // Network errors are retryable
        Error::RateLimitExceeded(_) => true, // Rate limits are retryable
        Error::ApiError { status_code, .. } => {
            // Retry on server errors (5xx) but not client errors (4xx)
            *status_code >= 500
        }
        Error::TokenExpired => false, // Need to refresh, not retry
        _ => false,
    }
}

/// Determine if a request may be sent again after an error.
///
/// A POST is only repeated when the server can't have carried it out: a repeat after a server
/// error, a timeout or a lost response could create the same invoice or payment twice.
pub(crate) fn may_repeat_request(method: &str, error: &Error) -> bool {
    let not_carried_out = match error {
        Error::RateLimitExceeded(_) => true,
        Error::Http(e) => e.is_connect(),
        _ => false,
    };
    is_retryable_error(error) && (method != "POST" || not_carried_out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_retry_config_defaults() {
        let config = RetryConfig::default();
        assert_eq!(config.max_retries, 3);
        assert_eq!(config.initial_interval, Duration::from_millis(500));
    }

    #[test]
    fn test_retry_config_builder() {
        let config = RetryConfig::new()
            .max_retries(5)
            .initial_interval(Duration::from_secs(1));

        assert_eq!(config.max_retries, 5);
        assert_eq!(config.initial_interval, Duration::from_secs(1));
    }

    #[test]
    fn test_is_retryable_error() {
        use crate::error::ApiErrorResponse;

        assert!(is_retryable_error(&Error::RateLimitExceeded(
            "test".to_string()
        )));
        assert!(is_retryable_error(&Error::ApiError {
            status_code: 500,
            response: ApiErrorResponse::from_raw("Server error".to_string()),
            raw_body: "Server error".to_string(),
        }));
        assert!(!is_retryable_error(&Error::ApiError {
            status_code: 400,
            response: ApiErrorResponse::from_raw("Bad request".to_string()),
            raw_body: "Bad request".to_string(),
        }));
        assert!(!is_retryable_error(&Error::TokenExpired));
    }
}
