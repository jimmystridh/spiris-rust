//! Integration tests for retry logic with exponential backoff.
//!
//! These tests verify that the retry mechanism correctly:
//! - Retries on 5xx server errors
//! - Retries on network errors
//! - Does NOT retry on 4xx client errors
//! - Respects retry configuration (max retries, backoff)
//! - Handles rate limiting (429) responses

mod mock_server;

use mock_server::{MockApi, MockResponse};
use spiris::{AccessToken, ApiErrorResponse, Client, ClientConfig, Error, RetryConfig};
use std::io::{Read, Write};
use std::time::{Duration, Instant};

fn api_error(status_code: u16, message: &str) -> Error {
    Error::ApiError {
        status_code,
        response: ApiErrorResponse::from_raw(message.to_string()),
        raw_body: message.to_string(),
    }
}

// =============================================================================
// Retry Configuration Tests
// =============================================================================

#[test]
fn test_retry_config_defaults() {
    let config = RetryConfig::default();

    assert_eq!(config.max_retries, 3);
    assert_eq!(config.initial_interval, Duration::from_millis(500));
    assert_eq!(config.max_interval, Duration::from_secs(30));
    assert_eq!(config.multiplier, 2.0);
}

#[test]
fn test_retry_config_builder() {
    let config = RetryConfig::new()
        .max_retries(5)
        .initial_interval(Duration::from_secs(1))
        .max_interval(Duration::from_secs(60));

    assert_eq!(config.max_retries, 5);
    assert_eq!(config.initial_interval, Duration::from_secs(1));
    assert_eq!(config.max_interval, Duration::from_secs(60));
}

// =============================================================================
// is_retryable_error Tests
// =============================================================================

#[test]
fn test_rate_limit_is_retryable() {
    use spiris::retry::is_retryable_error;

    let error = Error::RateLimitExceeded("Rate limit exceeded".to_string());
    assert!(is_retryable_error(&error), "Rate limit should be retryable");
}

#[test]
fn test_server_error_500_is_retryable() {
    use spiris::retry::is_retryable_error;

    let error = api_error(500, "Internal Server Error");
    assert!(is_retryable_error(&error), "500 error should be retryable");
}

#[test]
fn test_server_error_502_is_retryable() {
    use spiris::retry::is_retryable_error;

    let error = api_error(502, "Bad Gateway");
    assert!(is_retryable_error(&error), "502 error should be retryable");
}

#[test]
fn test_server_error_503_is_retryable() {
    use spiris::retry::is_retryable_error;

    let error = api_error(503, "Service Unavailable");
    assert!(is_retryable_error(&error), "503 error should be retryable");
}

#[test]
fn test_client_error_400_not_retryable() {
    use spiris::retry::is_retryable_error;

    let error = api_error(400, "Bad Request");
    assert!(
        !is_retryable_error(&error),
        "400 error should NOT be retryable"
    );
}

#[test]
fn test_client_error_401_not_retryable() {
    use spiris::retry::is_retryable_error;

    let error = api_error(401, "Unauthorized");
    assert!(
        !is_retryable_error(&error),
        "401 error should NOT be retryable"
    );
}

#[test]
fn test_client_error_404_not_retryable() {
    use spiris::retry::is_retryable_error;

    let error = api_error(404, "Not Found");
    assert!(
        !is_retryable_error(&error),
        "404 error should NOT be retryable"
    );
}

#[test]
fn test_token_expired_not_retryable() {
    use spiris::retry::is_retryable_error;

    let error = Error::TokenExpired;
    assert!(
        !is_retryable_error(&error),
        "TokenExpired should NOT be retryable"
    );
}

// =============================================================================
// Retry Behavior Integration Tests
// =============================================================================

#[tokio::test]
async fn test_retry_function_succeeds_first_try() {
    use spiris::retry::retry_request;

    let config = RetryConfig::new().max_retries(3);
    let mut call_count = 0;

    let result = retry_request(&config, || {
        call_count += 1;
        async { Ok::<_, Error>(42) }
    })
    .await;

    assert_eq!(result.unwrap(), 42);
    assert_eq!(call_count, 1, "Should succeed on first try");
}

#[tokio::test]
async fn test_retry_function_succeeds_after_retries() {
    use spiris::retry::retry_request;

    let config = RetryConfig::new()
        .max_retries(3)
        .initial_interval(Duration::from_millis(10));

    let call_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let counter = call_count.clone();

    let result = retry_request(&config, || {
        let count = counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        async move {
            if count < 2 {
                Err(api_error(500, "Temporary failure"))
            } else {
                Ok(42)
            }
        }
    })
    .await;

    assert_eq!(result.unwrap(), 42);
    assert_eq!(
        call_count.load(std::sync::atomic::Ordering::SeqCst),
        3,
        "Should succeed after 2 retries (3 total calls)"
    );
}

#[tokio::test]
async fn test_retry_function_fails_after_max_retries() {
    use spiris::retry::retry_request;

    let config = RetryConfig::new()
        .max_retries(3)
        .initial_interval(Duration::from_millis(10));

    let call_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let counter = call_count.clone();

    let result: Result<i32, Error> = retry_request(&config, || {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        async { Err(api_error(500, "Always fails")) }
    })
    .await;

    assert!(result.is_err(), "Should fail after max retries");
    // Note: The implementation counts attempts and stops when attempts >= max_retries
    // So with max_retries=3, it makes 3 total attempts (not 1 + 3)
    assert_eq!(
        call_count.load(std::sync::atomic::Ordering::SeqCst),
        3,
        "Should make max_retries (3) total attempts"
    );
}

#[tokio::test]
async fn test_retry_function_no_retry_on_4xx() {
    use spiris::retry::retry_request;

    let config = RetryConfig::new()
        .max_retries(3)
        .initial_interval(Duration::from_millis(10));

    let call_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let counter = call_count.clone();

    let result: Result<i32, Error> = retry_request(&config, || {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        async { Err(api_error(400, "Bad Request")) }
    })
    .await;

    assert!(result.is_err(), "Should fail on 400");
    assert_eq!(
        call_count.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "Should NOT retry on 4xx errors"
    );
}

#[tokio::test]
async fn test_retry_function_no_retry_on_token_expired() {
    use spiris::retry::retry_request;

    let config = RetryConfig::new()
        .max_retries(3)
        .initial_interval(Duration::from_millis(10));

    let call_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let counter = call_count.clone();

    let result: Result<i32, Error> = retry_request(&config, || {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        async { Err(Error::TokenExpired) }
    })
    .await;

    assert!(result.is_err(), "Should fail on TokenExpired");
    assert_eq!(
        call_count.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "Should NOT retry on TokenExpired"
    );
}

// =============================================================================
// Mock Server Retry Tests
// =============================================================================

/// Test that sequences of server errors are handled
#[tokio::test]
async fn test_mock_server_sequence_setup() {
    let mut api = MockApi::new().await;

    // Set up a sequence: 500, 500, then success
    let customer_json = r#"{
        "Id": "cust-001",
        "Name": "Test Customer",
        "IsActive": true
    }"#;

    let _mocks = api.mock_get_sequence(
        "/customers/cust-001",
        vec![
            MockResponse::error(500, "Internal Server Error"),
            MockResponse::error(502, "Bad Gateway"),
            MockResponse::ok(customer_json),
        ],
    );

    // First call - 500 error
    let result1 = api.client.customers().get("cust-001").await;
    assert!(result1.is_err(), "First call should fail with 500");

    // Second call - 502 error
    let result2 = api.client.customers().get("cust-001").await;
    assert!(result2.is_err(), "Second call should fail with 502");

    // Third call - success
    let result3 = api.client.customers().get("cust-001").await;
    assert!(result3.is_ok(), "Third call should succeed");
}

#[tokio::test]
async fn test_mock_server_rate_limit_response() {
    let mut api = MockApi::new().await;

    // Mock rate limit response
    let _mock = api.mock_rate_limit("/customers", 60);

    let result = api.client.customers().list(None).await;

    // Should get rate limit error
    match result {
        Err(Error::RateLimitExceeded(_)) => {}
        Err(Error::ApiError {
            status_code: 429, ..
        }) => {}
        other => panic!("Expected rate limit error, got {:?}", other),
    }
}

#[tokio::test]
async fn test_mock_server_connection_reset() {
    let mut api = MockApi::new().await;

    // Mock connection reset (simulated as 502)
    let _mock = api.mock_connection_reset("/customers");

    let result = api.client.customers().list(None).await;
    assert!(result.is_err(), "Should fail on connection reset");
}

// =============================================================================
// Exponential Backoff Calculation Tests
// =============================================================================

#[test]
fn test_backoff_calculation() {
    // Verify the backoff multiplier logic
    let initial = Duration::from_millis(500);
    let multiplier = 2.0;
    let max = Duration::from_secs(30);

    let mut interval = initial;
    let expected_intervals = [
        Duration::from_millis(500),  // Initial
        Duration::from_millis(1000), // 500 * 2
        Duration::from_millis(2000), // 1000 * 2
        Duration::from_millis(4000), // 2000 * 2
        Duration::from_millis(8000), // 4000 * 2
    ];

    for (i, expected) in expected_intervals.iter().enumerate() {
        assert_eq!(
            interval, *expected,
            "Backoff at step {} should be {:?}",
            i, expected
        );
        interval = Duration::from_secs_f64(interval.as_secs_f64() * multiplier).min(max);
    }
}

#[test]
fn test_backoff_capped_at_max() {
    let initial = Duration::from_secs(10);
    let multiplier = 2.0;
    let max = Duration::from_secs(30);

    let mut interval = initial;

    // After a few iterations, should be capped at max
    for _ in 0..5 {
        interval = Duration::from_secs_f64(interval.as_secs_f64() * multiplier).min(max);
    }

    assert_eq!(interval, max, "Backoff should be capped at max interval");
}

// =============================================================================
// Client Retry Tests
// =============================================================================

fn fast_retries() -> RetryConfig {
    RetryConfig::new().initial_interval(Duration::from_millis(1))
}

/// Serves one connection per entry: a response body, or `None` to hang up without an answer.
/// The receiver gets the arrival time of every request.
fn serve(answers: Vec<Option<&'static str>>) -> (String, std::sync::mpsc::Receiver<Instant>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let (arrivals, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for answer in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 8192]);
            let _ = arrivals.send(Instant::now());
            if let Some(body) = answer {
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n", body.len());
                let _ = write!(stream, "{head}Connection: close\r\n\r\n{body}");
            }
        }
    });
    (url, received)
}

fn client_for(url: &str, retry_config: RetryConfig) -> Client {
    let config = ClientConfig::new()
        .base_url(url)
        .timeout_seconds(5)
        .retry_config(retry_config);
    Client::with_config(
        AccessToken::new("test_token".to_string(), 3600, None),
        config,
    )
}

#[tokio::test]
async fn test_client_retries_after_first_network_failure() {
    let (url, requests) = serve(vec![None, None, Some(r#"{"Id": "c1"}"#)]);

    let customer = client_for(&url, fast_retries()).customers().get("c1").await;

    assert_eq!(customer.unwrap().id, Some("c1".to_string()));
    assert_eq!(requests.iter().count(), 3);
}

#[tokio::test]
async fn test_client_waits_before_every_retry() {
    let (url, requests) = serve(vec![None, None, Some(r#"{"Id": "c1"}"#)]);
    let wait = Duration::from_millis(100);

    let retry_config = RetryConfig::new().initial_interval(wait);
    client_for(&url, retry_config)
        .customers()
        .get("c1")
        .await
        .unwrap();

    let arrivals: Vec<Instant> = requests.iter().collect();
    assert!(arrivals[1] - arrivals[0] >= wait);
    assert!(arrivals[2] - arrivals[1] >= wait * 2);
}

#[tokio::test]
async fn test_client_waits_before_first_retry_after_server_error() {
    let mut api = MockApi::with_retry_config(
        RetryConfig::new()
            .max_retries(1)
            .initial_interval(Duration::from_millis(200)),
    )
    .await;
    let _mocks = api.mock_get_sequence(
        "/customers/c1",
        vec![
            MockResponse::error(503, "Service Unavailable"),
            MockResponse::ok(r#"{"Id": "c1"}"#),
        ],
    );

    let start = Instant::now();
    api.client.customers().get("c1").await.unwrap();
    assert!(start.elapsed() >= Duration::from_millis(200));
}

#[tokio::test]
async fn test_client_sends_max_retries_plus_one_requests() {
    let mut api = MockApi::with_retry_config(fast_retries().max_retries(2)).await;
    let mock = api
        .server
        .mock("GET", "/customers/c1")
        .with_status(500)
        .expect(3)
        .create();

    let result = api.client.customers().get("c1").await;
    assert_eq!(result.unwrap_err().status_code(), Some(500));
    mock.assert();
}

#[tokio::test]
async fn test_post_is_not_repeated_after_server_error() {
    let mut api = MockApi::with_retry_config(fast_retries()).await;
    let mock = api
        .server
        .mock("POST", "/customers")
        .with_status(502)
        .expect(1)
        .create();

    let result = api.client.customers().create(&Default::default()).await;
    assert_eq!(result.unwrap_err().status_code(), Some(502));
    mock.assert();
}

#[tokio::test]
async fn test_post_is_not_repeated_after_lost_answer() {
    let (url, requests) = serve(vec![None, Some(r#"{"Id": "c1"}"#)]);

    let client = client_for(&url, fast_retries());
    let result = client.customers().create(&Default::default()).await;

    assert!(matches!(result, Err(Error::Http(_))));
    assert_eq!(requests.try_iter().count(), 1);
}

#[tokio::test]
async fn test_post_is_repeated_after_rate_limit() {
    let mut api = MockApi::with_retry_config(fast_retries()).await;
    let _mocks = api.mock_post_sequence(
        "/customers",
        vec![
            MockResponse::rate_limit(1),
            MockResponse::created(r#"{"Id": "c1"}"#),
        ],
    );

    let customer = api.client.customers().create(&Default::default()).await;
    assert_eq!(customer.unwrap().id, Some("c1".to_string()));
}

#[tokio::test(start_paused = true)]
async fn test_max_elapsed_time_stops_retries() {
    use spiris::retry::retry_request;

    let mut config = RetryConfig::new()
        .max_retries(100)
        .initial_interval(Duration::from_secs(10))
        .max_interval(Duration::from_secs(10));
    config.max_elapsed_time = Some(Duration::from_secs(25));

    let start = tokio::time::Instant::now();
    let mut calls = 0;
    let result: Result<(), Error> = retry_request(&config, || {
        calls += 1;
        async { Err(api_error(500, "Server error")) }
    })
    .await;

    assert!(result.is_err());
    assert_eq!(calls, 3);
    assert_eq!(start.elapsed(), Duration::from_secs(20));
}

#[tokio::test]
async fn test_post_is_repeated_when_it_never_connected() {
    let unused = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", unused.local_addr().unwrap());
    drop(unused);
    let wait = Duration::from_millis(100);

    let retry_config = RetryConfig::new().max_retries(1).initial_interval(wait);
    let client = client_for(&url, retry_config);
    let start = Instant::now();
    let result = client.customers().create(&Default::default()).await;

    assert!(matches!(result, Err(Error::Http(_))));
    assert!(start.elapsed() >= wait);
}

#[tokio::test]
async fn test_request_that_cannot_be_built_is_not_repeated() {
    let wait = Duration::from_secs(2);
    let retry_config = RetryConfig::new().max_retries(1).initial_interval(wait);
    let client = client_for("ftp://127.0.0.1/", retry_config);

    let start = Instant::now();
    let result = client.customers().get("c1").await;

    assert!(matches!(result, Err(Error::Http(error)) if error.is_builder()));
    assert!(start.elapsed() < wait);
}
