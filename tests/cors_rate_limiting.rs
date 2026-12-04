mod common;

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, HeaderMap, HeaderValue, Method, Request, StatusCode};
use axum::response::Response;
use axum::Router;
use badminton_tournament_api::config::CorsOriginPolicy;
use common::test_db::TestDb;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

#[tokio::test]
async fn cors_exact_origins_apply_to_health_and_preflight() {
    let test = TestDb::new().await;

    for health_path in ["/health", "/health/live", "/health/ready"] {
        let response = cors_request(
            &test.app,
            Method::GET,
            health_path,
            Some("http://localhost:5173"),
            None,
        )
        .await;
        assert_eq!(StatusCode::OK, response.status());
        assert_eq!(
            Some(&HeaderValue::from_static("http://localhost:5173")),
            response.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        );

        let response = cors_request(
            &test.app,
            Method::GET,
            health_path,
            Some("https://evil.example.com"),
            None,
        )
        .await;
        assert_eq!(StatusCode::OK, response.status());
        assert!(response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none());
    }

    let response = cors_request(
        &test.app,
        Method::OPTIONS,
        "/auth/login",
        Some("http://localhost:5173"),
        Some(("POST", "content-type,authorization")),
    )
    .await;
    assert!(response.status().is_success());
    assert_eq!(
        Some(&HeaderValue::from_static("http://localhost:5173")),
        response.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );
    let allowed_methods = response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_METHODS)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    assert!(allowed_methods.contains("POST"));
    assert_ne!(
        Some(&HeaderValue::from_static("true")),
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
    );

    let response = cors_request(
        &test.app,
        Method::OPTIONS,
        "/auth/login",
        Some("https://evil.example.com"),
        Some(("POST", "content-type")),
    )
    .await;
    assert!(response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .is_none());

    test.cleanup().await;
}

#[tokio::test]
async fn cors_deny_all_and_nonproduction_wildcard_behave_as_configured() {
    let deny_test = TestDb::new_with_customization(|config| {
        config.cors.origins = CorsOriginPolicy::DenyAll;
    })
    .await;
    let response = cors_request(
        &deny_test.app,
        Method::GET,
        "/health",
        Some("http://localhost:5173"),
        None,
    )
    .await;
    assert!(response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .is_none());
    deny_test.cleanup().await;

    let wildcard_test = TestDb::new_with_customization(|config| {
        config.cors.origins = CorsOriginPolicy::AllowAny;
    })
    .await;
    let response = cors_request(
        &wildcard_test.app,
        Method::GET,
        "/health",
        Some("https://any-origin.example.com"),
        None,
    )
    .await;
    assert_eq!(
        Some(&HeaderValue::from_static("*")),
        response.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );
    wildcard_test.cleanup().await;
}

#[tokio::test]
async fn login_rate_limit_uses_email_and_ip_dimension() {
    let test = TestDb::new_with_customization(|config| {
        config.rate_limit.login_email_ip_per_minute = 2;
        config.rate_limit.login_ip_per_minute = 30;
    })
    .await;
    let ip = test_ip(10);
    let body = json!({"email": "target@example.com", "password": "wrong-password"});

    for _ in 0..2 {
        let (status, _, _) =
            raw_json_request(&test.app, Method::POST, "/auth/login", ip, &[], &body).await;
        assert_eq!(StatusCode::UNAUTHORIZED, status);
    }

    let cors_headers = [("origin", "http://localhost:5173")];
    let (status, headers, rate_limit_body) = raw_json_request(
        &test.app,
        Method::POST,
        "/auth/login",
        ip,
        &cors_headers,
        &body,
    )
    .await;
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, status);
    assert_generic_rate_limit_body(&rate_limit_body, "target@example.com", "10.0.0.10");
    let retry_after = headers
        .get(header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .expect("429 response must include numeric Retry-After");
    assert!((1..=60).contains(&retry_after));
    assert_eq!(
        Some(&HeaderValue::from_static("http://localhost:5173")),
        headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );

    let (status, _, _) = raw_json_request(
        &test.app,
        Method::POST,
        "/auth/login",
        test_ip(11),
        &[],
        &body,
    )
    .await;
    assert_eq!(StatusCode::UNAUTHORIZED, status);

    test.cleanup().await;
}

#[tokio::test]
async fn login_rate_limit_uses_aggregate_ip_dimension() {
    let test = TestDb::new_with_customization(|config| {
        config.rate_limit.login_email_ip_per_minute = 10;
        config.rate_limit.login_ip_per_minute = 2;
    })
    .await;
    let ip = test_ip(20);

    for index in 0..2 {
        let body =
            json!({"email": format!("user{index}@example.com"), "password": "wrong-password"});
        let (status, _, _) =
            raw_json_request(&test.app, Method::POST, "/auth/login", ip, &[], &body).await;
        assert_eq!(StatusCode::UNAUTHORIZED, status);
    }

    let body = json!({"email": "user2@example.com", "password": "wrong-password"});
    let (status, _, body) =
        raw_json_request(&test.app, Method::POST, "/auth/login", ip, &[], &body).await;
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, status);
    assert_generic_rate_limit_body(&body, "user2@example.com", "10.0.0.20");

    test.cleanup().await;
}

#[tokio::test]
async fn malformed_login_body_is_still_ip_rate_limited() {
    let test = TestDb::new_with_customization(|config| {
        config.rate_limit.login_email_ip_per_minute = 10;
        config.rate_limit.login_ip_per_minute = 2;
    })
    .await;
    let ip = test_ip(30);

    for _ in 0..2 {
        let (status, _, _) = raw_request(
            &test.app,
            Method::POST,
            "/auth/login",
            ip,
            &[("content-type", "application/json")],
            b"{not-json".to_vec(),
        )
        .await;
        assert_eq!(StatusCode::BAD_REQUEST, status);
    }

    let (status, _, _) = raw_request(
        &test.app,
        Method::POST,
        "/auth/login",
        ip,
        &[("content-type", "application/json")],
        b"{not-json".to_vec(),
    )
    .await;
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, status);

    test.cleanup().await;
}

#[tokio::test]
async fn rate_limits_are_shared_across_application_instances() {
    let shared_prefix = format!("shared{}", Uuid::new_v4().simple());
    let first_prefix = shared_prefix.clone();
    let first = TestDb::new_with_customization(move |config| {
        config.rate_limit.key_prefix = first_prefix;
        config.rate_limit.login_email_ip_per_minute = 10;
        config.rate_limit.login_ip_per_minute = 1;
    })
    .await;
    let second = TestDb::new_with_customization(move |config| {
        config.rate_limit.key_prefix = shared_prefix;
        config.rate_limit.login_email_ip_per_minute = 10;
        config.rate_limit.login_ip_per_minute = 1;
    })
    .await;
    let ip = test_ip(80);
    let body = json!({"email": "shared@example.com", "password": "wrong-password"});

    let (status, _, _) =
        raw_json_request(&first.app, Method::POST, "/auth/login", ip, &[], &body).await;
    assert_eq!(StatusCode::UNAUTHORIZED, status);

    let (status, _, _) =
        raw_json_request(&second.app, Method::POST, "/auth/login", ip, &[], &body).await;
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, status);

    first.cleanup().await;
    second.cleanup().await;
}

#[tokio::test]
async fn trusted_proxy_header_supplies_client_ip_only_when_enabled() {
    let test = TestDb::new_with_customization(|config| {
        config.rate_limit.login_email_ip_per_minute = 10;
        config.rate_limit.login_ip_per_minute = 1;
        config.rate_limit.trust_proxy_headers = true;
    })
    .await;
    let body = json!({"email": "proxy-target@example.com", "password": "wrong-password"});
    let headers = [("x-forwarded-for", "203.0.113.9")];

    let (status, _, _) = raw_json_request(
        &test.app,
        Method::POST,
        "/auth/login",
        test_ip(70),
        &headers,
        &body,
    )
    .await;
    assert_eq!(StatusCode::UNAUTHORIZED, status);

    let (status, _, _) = raw_json_request(
        &test.app,
        Method::POST,
        "/auth/login",
        test_ip(71),
        &headers,
        &body,
    )
    .await;
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, status);

    test.cleanup().await;
}

#[tokio::test]
async fn forwarded_for_header_is_ignored_when_proxy_trust_is_disabled() {
    let test = TestDb::new_with_customization(|config| {
        config.rate_limit.login_email_ip_per_minute = 10;
        config.rate_limit.login_ip_per_minute = 1;
        config.rate_limit.trust_proxy_headers = false;
    })
    .await;
    let ip = test_ip(75);
    let body = json!({"email": "spoof-target@example.com", "password": "wrong-password"});

    let first_headers = [("x-forwarded-for", "203.0.113.10")];
    let (status, _, _) = raw_json_request(
        &test.app,
        Method::POST,
        "/auth/login",
        ip,
        &first_headers,
        &body,
    )
    .await;
    assert_eq!(StatusCode::UNAUTHORIZED, status);

    let second_headers = [("x-forwarded-for", "203.0.113.11")];
    let (status, _, _) = raw_json_request(
        &test.app,
        Method::POST,
        "/auth/login",
        ip,
        &second_headers,
        &body,
    )
    .await;
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, status);

    test.cleanup().await;
}

#[tokio::test]
async fn qr_registration_rate_limit_uses_player_and_ip_dimension() {
    let test = TestDb::new_with_customization(|config| {
        config.rate_limit.qr_player_ip_per_minute = 2;
        config.rate_limit.qr_ip_per_minute = 30;
    })
    .await;
    let ip = test_ip(40);
    let tournament_id = Uuid::new_v4();
    let player_id = Uuid::new_v4();
    let uri = qr_uri(tournament_id, player_id);

    for _ in 0..2 {
        let (status, _, _) =
            raw_json_request(&test.app, Method::POST, &uri, ip, &[], &json!({})).await;
        assert_ne!(StatusCode::TOO_MANY_REQUESTS, status);
    }

    let encoded_player_key = percent_encode_first_character(player_id);
    let encoded_uri = qr_uri_with_player_key(tournament_id, &encoded_player_key);
    let (status, _, body) =
        raw_json_request(&test.app, Method::POST, &encoded_uri, ip, &[], &json!({})).await;
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, status);
    assert_generic_rate_limit_body(&body, &player_id.to_string(), "10.0.0.40");

    let other_player_uri = qr_uri(tournament_id, Uuid::new_v4());
    let (status, _, _) = raw_json_request(
        &test.app,
        Method::POST,
        &other_player_uri,
        ip,
        &[],
        &json!({}),
    )
    .await;
    assert_ne!(StatusCode::TOO_MANY_REQUESTS, status);

    test.cleanup().await;
}

#[tokio::test]
async fn qr_registration_rate_limit_uses_aggregate_ip_dimension() {
    let test = TestDb::new_with_customization(|config| {
        config.rate_limit.qr_player_ip_per_minute = 10;
        config.rate_limit.qr_ip_per_minute = 2;
    })
    .await;
    let ip = test_ip(50);
    let tournament_id = Uuid::new_v4();

    for _ in 0..2 {
        let uri = qr_uri(tournament_id, Uuid::new_v4());
        let (status, _, _) =
            raw_json_request(&test.app, Method::POST, &uri, ip, &[], &json!({})).await;
        assert_ne!(StatusCode::TOO_MANY_REQUESTS, status);
    }

    let uri = qr_uri(tournament_id, Uuid::new_v4());
    let (status, _, _) = raw_json_request(&test.app, Method::POST, &uri, ip, &[], &json!({})).await;
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, status);

    test.cleanup().await;
}

#[tokio::test]
async fn logout_and_registration_rate_limits_are_enforced_independently() {
    let test = TestDb::new_with_customization(|config| {
        config.rate_limit.logout_ip_per_minute = 2;
        config.rate_limit.registration_ip_per_minute = 2;
    })
    .await;
    let ip = test_ip(60);

    for _ in 0..2 {
        let (status, _, _) =
            raw_json_request(&test.app, Method::POST, "/auth/logout", ip, &[], &json!({})).await;
        assert_eq!(StatusCode::OK, status);
        let (status, _, _) = raw_json_request(
            &test.app,
            Method::POST,
            "/auth/register",
            ip,
            &[],
            &json!({}),
        )
        .await;
        assert_eq!(StatusCode::FORBIDDEN, status);
    }

    let (status, _, _) =
        raw_json_request(&test.app, Method::POST, "/auth/logout", ip, &[], &json!({})).await;
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, status);
    let (status, _, _) = raw_json_request(
        &test.app,
        Method::POST,
        "/auth/register",
        ip,
        &[],
        &json!({}),
    )
    .await;
    assert_eq!(StatusCode::TOO_MANY_REQUESTS, status);

    test.cleanup().await;
}

fn qr_uri(tournament_id: Uuid, player_id: Uuid) -> String {
    qr_uri_with_player_key(tournament_id, &player_id.to_string())
}

fn qr_uri_with_player_key(tournament_id: Uuid, player_key: &str) -> String {
    format!("/public/tournaments/{tournament_id}/player-registrations/{player_key}/register")
}

fn percent_encode_first_character(player_id: Uuid) -> String {
    let player_id = player_id.to_string();
    let first = player_id.as_bytes()[0];
    format!("%{:02X}{}", first, &player_id[1..])
}

fn test_ip(last_octet: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(10, 0, 0, last_octet))
}

fn assert_generic_rate_limit_body(body: &Value, email_or_player: &str, ip: &str) {
    assert_eq!(
        "Too many requests",
        body.get("message")
            .and_then(Value::as_str)
            .unwrap_or_default()
    );
    let serialized = body.to_string();
    assert!(!serialized.contains(email_or_player));
    assert!(!serialized.contains(ip));
}

async fn cors_request(
    app: &Router,
    method: Method,
    uri: &str,
    origin: Option<&str>,
    preflight: Option<(&str, &str)>,
) -> Response {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(origin) = origin {
        request = request.header(header::ORIGIN, origin);
    }
    if let Some((request_method, request_headers)) = preflight {
        request = request
            .header(header::ACCESS_CONTROL_REQUEST_METHOD, request_method)
            .header(header::ACCESS_CONTROL_REQUEST_HEADERS, request_headers);
    }

    app.clone()
        .oneshot(
            request
                .body(Body::empty())
                .expect("failed to build CORS request"),
        )
        .await
        .expect("CORS request failed")
}

async fn raw_json_request(
    app: &Router,
    method: Method,
    uri: &str,
    ip: IpAddr,
    extra_headers: &[(&str, &str)],
    body: &Value,
) -> (StatusCode, HeaderMap, Value) {
    raw_request(
        app,
        method,
        uri,
        ip,
        extra_headers,
        serde_json::to_vec(body).expect("failed to serialize request body"),
    )
    .await
}

async fn raw_request(
    app: &Router,
    method: Method,
    uri: &str,
    ip: IpAddr,
    extra_headers: &[(&str, &str)],
    body: Vec<u8>,
) -> (StatusCode, HeaderMap, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .extension(ConnectInfo(SocketAddr::new(ip, 40_000)));
    if !body.is_empty() {
        request = request.header(header::CONTENT_TYPE, "application/json");
    }
    for (name, value) in extra_headers {
        request = request.header(*name, *value);
    }

    let response = app
        .clone()
        .oneshot(
            request
                .body(Body::from(body))
                .expect("failed to build request"),
        )
        .await
        .expect("application request failed");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("failed to read response body");
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };

    (status, headers, body)
}
