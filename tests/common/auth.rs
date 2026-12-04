use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use axum::Router;
use badminton_tournament_api::services::auth_service::Claims;
use chrono::{Duration, Utc};
use jsonwebtoken::{encode, EncodingKey, Header};
use serde_json::Value;
use std::fmt::Debug;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use tower::ServiceExt;
use uuid::Uuid;

use super::test_db::TEST_JWT_SECRET;

/// How one authorization-matrix case is expected to affect observable state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SideEffectExpectation {
    Any,
    Unchanged,
    Changed,
}

type BodyAssertion = Box<dyn Fn(&str, &Value) + Send + Sync>;

/// Response-body expectation for one authorization-matrix case.
enum BodyExpectation {
    Exact(Value),
    Assert(BodyAssertion),
}

/// One caller expectation in an authorization-matrix scenario.
pub struct AuthorizationMatrixCase {
    label: String,
    token: Option<String>,
    expected_status: StatusCode,
    body_expectation: Option<BodyExpectation>,
    side_effect_expectation: SideEffectExpectation,
}

impl AuthorizationMatrixCase {
    /// Create a matrix case for one caller token and expected HTTP status.
    pub fn new(
        label: impl Into<String>,
        token: Option<String>,
        expected_status: StatusCode,
    ) -> Self {
        Self {
            label: label.into(),
            token,
            expected_status,
            body_expectation: None,
            side_effect_expectation: SideEffectExpectation::Any,
        }
    }

    /// Require the response body to equal an exact JSON value.
    pub fn exact_body(mut self, expected: Value) -> Self {
        self.body_expectation = Some(BodyExpectation::Exact(expected));
        self
    }

    /// Require the response body to satisfy a caller-specific assertion. The assertion
    /// receives the case label and response body so failures can identify the caller.
    pub fn body_assertion(
        mut self,
        assertion: impl Fn(&str, &Value) + Send + Sync + 'static,
    ) -> Self {
        self.body_expectation = Some(BodyExpectation::Assert(Box::new(assertion)));
        self
    }

    /// Require the observable state snapshot to remain unchanged.
    pub fn expect_state_unchanged(mut self) -> Self {
        self.side_effect_expectation = SideEffectExpectation::Unchanged;
        self
    }

    /// Require the observable state snapshot to change.
    pub fn expect_state_changed(mut self) -> Self {
        self.side_effect_expectation = SideEffectExpectation::Changed;
        self
    }
}

/// Mint a short-lived JWT that matches the application's test signing secret.
pub fn bearer_token(user_id: Uuid, email: &str, roles: &[&str]) -> String {
    let claims = Claims {
        sub: user_id.to_string(),
        email: email.to_string(),
        roles: roles.iter().map(|role| (*role).to_string()).collect(),
        exp: (Utc::now() + Duration::hours(1)).timestamp() as usize,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(TEST_JWT_SECRET.as_bytes()),
    )
    .expect("failed to mint test JWT")
}

/// Call the application router in-process and return its status plus decoded JSON body.
pub async fn call_app(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    call_app_with_ip(app, method, uri, token, body, None).await
}

/// Call the application with an optional client socket address for rate-limit tests.
pub async fn call_app_with_ip(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
    client_ip: Option<IpAddr>,
) -> (StatusCode, Value) {
    let (status, _, body) = call_app_with_ip_full(app, method, uri, token, body, client_ip).await;
    (status, body)
}

/// Call the application with a client socket address and return response headers too.
pub async fn call_app_with_ip_full(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
    client_ip: Option<IpAddr>,
) -> (StatusCode, HeaderMap, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    let client_ip = client_ip.unwrap_or(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)));
    request = request.extension(ConnectInfo(SocketAddr::new(client_ip, 40_000)));
    if let Some(token) = token {
        request = request.header("Authorization", format!("Bearer {token}"));
    }

    let body_bytes = match body {
        Some(value) => {
            request = request.header("Content-Type", "application/json");
            serde_json::to_vec(&value).expect("failed to serialize request body")
        }
        None => Vec::new(),
    };

    let request = request
        .body(Body::from(body_bytes))
        .expect("failed to build test request");
    let response = app
        .clone()
        .oneshot(request)
        .await
        .expect("application request failed");
    let status = response.status();
    let response_headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("failed to read response body");
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };

    (status, response_headers, json)
}

/// Assert that one request produces the expected status for each supplied token case.
pub async fn assert_status_matrix(
    app: &Router,
    method: Method,
    uri: &str,
    cases: &[(&str, Option<String>, StatusCode)],
) {
    for (label, token, expected) in cases {
        let (status, body) = call_app(app, method.clone(), uri, token.as_deref(), None).await;
        assert_eq!(
            *expected, status,
            "{label} returned unexpected status with body {body}"
        );
    }
}

/// Execute the same endpoint scenario across caller types and assert response status,
/// response body, and observable database side effects for each case.
pub async fn assert_authorization_matrix<T, F, Fut>(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
    cases: Vec<AuthorizationMatrixCase>,
    mut snapshot: F,
) where
    T: Debug + PartialEq,
    F: FnMut() -> Fut,
    Fut: Future<Output = T>,
{
    for case in cases {
        let AuthorizationMatrixCase {
            label,
            token,
            expected_status,
            body_expectation,
            side_effect_expectation,
        } = case;

        let before = snapshot().await;
        let (status, response_body) =
            call_app(app, method.clone(), uri, token.as_deref(), body.clone()).await;
        assert_eq!(
            expected_status, status,
            "{label} returned unexpected status with body {response_body}"
        );

        if let Some(expectation) = body_expectation {
            match expectation {
                BodyExpectation::Exact(expected) => {
                    assert_eq!(expected, response_body, "{label} returned unexpected body")
                }
                BodyExpectation::Assert(assertion) => assertion(&label, &response_body),
            }
        }

        let after = snapshot().await;
        match side_effect_expectation {
            SideEffectExpectation::Any => {}
            SideEffectExpectation::Unchanged => {
                assert_eq!(before, after, "{label} changed observable state")
            }
            SideEffectExpectation::Changed => {
                assert_ne!(before, after, "{label} did not change observable state")
            }
        }
    }
}

/// Assert that a rejected mutation returns the expected status and leaves observable state unchanged.
pub async fn assert_rejected_mutation_preserves_state<T, F, Fut>(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Value,
    expected_status: StatusCode,
    mut snapshot: F,
) where
    T: Debug + PartialEq,
    F: FnMut() -> Fut,
    Fut: Future<Output = T>,
{
    let before = snapshot().await;
    let (status, response_body) = call_app(app, method, uri, token, Some(body)).await;
    assert_eq!(
        expected_status, status,
        "mutation returned unexpected status with body {response_body}"
    );
    let after = snapshot().await;
    assert_eq!(before, after, "rejected mutation changed observable state");
}
