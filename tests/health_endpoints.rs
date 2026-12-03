mod common;

use std::time::Duration;

use axum::http::{Method, StatusCode};
use axum::Router;
use common::auth::call_app;
use common::test_db::TestDb;
use serde_json::{json, Value};
use tokio::time::{sleep, Instant};

#[tokio::test]
async fn health_endpoints_are_public_and_not_rate_limited() {
    let test = TestDb::new_with_customization(|config| {
        config.rate_limit.login_email_ip_per_minute = 1;
        config.rate_limit.login_ip_per_minute = 1;
        config.rate_limit.logout_ip_per_minute = 1;
        config.rate_limit.registration_ip_per_minute = 1;
        config.rate_limit.qr_player_ip_per_minute = 1;
        config.rate_limit.qr_ip_per_minute = 1;
    })
    .await;

    for path in ["/health", "/health/live", "/health/ready"] {
        for _ in 0..3 {
            let (status, body) = call_app(&test.app, Method::GET, path, None, None).await;
            assert_eq!(StatusCode::OK, status, "{path} failed: {body}");
            assert_exact_health_body(&body, "ok");
        }
    }

    test.cleanup().await;
}

#[tokio::test]
async fn readiness_reports_available_database_with_small_machine_readable_body() {
    let test = TestDb::new().await;

    let (status, body) = call_app(&test.app, Method::GET, "/health/ready", None, None).await;

    assert_eq!(StatusCode::OK, status, "readiness failed: {body}");
    assert_exact_health_body(&body, "ok");

    test.cleanup().await;
}

#[tokio::test]
async fn readiness_fails_generically_and_recovers_when_postgres_connectivity_returns() {
    let (test, proxy) = TestDb::new_with_postgres_proxy().await;
    let initial = wait_for_status(&test.app, "/health/ready", StatusCode::OK).await;
    assert_exact_health_body(&initial, "ok");

    proxy.disable();
    let failure =
        wait_for_status(&test.app, "/health/ready", StatusCode::SERVICE_UNAVAILABLE).await;
    assert_exact_health_body(&failure, "unavailable");

    for path in ["/health", "/health/live"] {
        let (status, body) = call_app(&test.app, Method::GET, path, None, None).await;
        assert_eq!(
            StatusCode::OK,
            status,
            "liveness endpoint {path} depended on database availability: {body}"
        );
        assert_exact_health_body(&body, "ok");
    }

    proxy.enable();
    let recovered = wait_for_status(&test.app, "/health/ready", StatusCode::OK).await;
    assert_exact_health_body(&recovered, "ok");

    test.cleanup().await;
}

async fn wait_for_status(app: &Router, path: &str, expected: StatusCode) -> Value {
    let deadline = Instant::now() + Duration::from_secs(5);

    loop {
        let (status, body) = call_app(app, Method::GET, path, None, None).await;
        if status == expected {
            return body;
        }

        if Instant::now() >= deadline {
            panic!(
                "timed out waiting for {path} to return {expected}; last response was {status}: {body}"
            );
        }
        sleep(Duration::from_millis(25)).await;
    }
}

fn assert_exact_health_body(body: &Value, expected_status: &str) {
    assert_eq!(&json!({ "status": expected_status }), body);
    let object = body.as_object().expect("health body must be an object");
    assert_eq!(1, object.len(), "health body exposed extra details: {body}");
    assert!(!object.contains_key("error"));
    assert!(!object.contains_key("message"));
    assert!(!object.contains_key("details"));
}
