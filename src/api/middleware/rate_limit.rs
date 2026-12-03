use std::net::{IpAddr, SocketAddr};

use axum::{
    body::Body,
    extract::{ConnectInfo, Request, State},
    http::Method,
    middleware::Next,
    response::Response,
};
use percent_encoding::percent_decode_str;
use serde_json::Value;

use crate::error::AppError;
use crate::infrastructure::redis_rate_limiter::{
    RateLimitDecision, RateLimitRule, RedisRateLimiter,
};

const LOGIN_BODY_LIMIT_BYTES: usize = 2 * 1024 * 1024;

/// Enforce distributed rate limits for authentication and public mutation endpoints.
pub async fn distributed_rate_limit_middleware(
    State(limiter): State<RedisRateLimiter>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let Some(endpoint) = LimitedEndpoint::from_request(&request) else {
        return Ok(next.run(request).await);
    };

    let client_ip = client_ip_key(&request, limiter.config().trust_proxy_headers);

    match endpoint {
        LimitedEndpoint::Login => {
            let login_ip_rule = RateLimitRule::new(
                "login-ip",
                client_ip.clone(),
                "login",
                limiter.config().login_ip_per_minute,
            );

            match extract_login_email(request).await {
                Ok((restored_request, email)) => {
                    let rules = vec![
                        RateLimitRule::new(
                            "login-email-ip",
                            email,
                            client_ip,
                            limiter.config().login_email_ip_per_minute,
                        ),
                        login_ip_rule,
                    ];
                    enforce_rules(&limiter, &rules).await?;
                    request = restored_request;
                }
                Err(error) => {
                    enforce_rules(&limiter, &[login_ip_rule]).await?;
                    return Err(error);
                }
            }
        }
        LimitedEndpoint::Logout => {
            let rules = [RateLimitRule::new(
                "logout-ip",
                client_ip,
                "logout",
                limiter.config().logout_ip_per_minute,
            )];
            enforce_rules(&limiter, &rules).await?;
        }
        LimitedEndpoint::Registration => {
            let rules = [RateLimitRule::new(
                "registration-ip",
                client_ip,
                "registration",
                limiter.config().registration_ip_per_minute,
            )];
            enforce_rules(&limiter, &rules).await?;
        }
        LimitedEndpoint::QrRegistration { player_key } => {
            let rules = [
                RateLimitRule::new(
                    "qr-player-ip",
                    player_key,
                    client_ip.clone(),
                    limiter.config().qr_player_ip_per_minute,
                ),
                RateLimitRule::new(
                    "qr-ip",
                    client_ip,
                    "qr-registration",
                    limiter.config().qr_ip_per_minute,
                ),
            ];
            enforce_rules(&limiter, &rules).await?;
        }
    }

    Ok(next.run(request).await)
}

async fn enforce_rules(
    limiter: &RedisRateLimiter,
    rules: &[RateLimitRule],
) -> Result<(), AppError> {
    match limiter.check_all(rules).await {
        Ok(RateLimitDecision::Allowed) => Ok(()),
        Ok(RateLimitDecision::Limited { retry_after }) => Err(AppError::RateLimited {
            retry_after_seconds: retry_after.as_millis().div_ceil(1000) as u64,
        }),
        Err(error) => {
            tracing::error!(error = %error, "rate-limited endpoint failed closed");
            Err(AppError::RateLimitUnavailable)
        }
    }
}

async fn extract_login_email(request: Request) -> Result<(Request, String), AppError> {
    let (parts, body) = request.into_parts();
    let bytes = axum::body::to_bytes(body, LOGIN_BODY_LIMIT_BYTES)
        .await
        .map_err(|_| AppError::BadRequest("Request body could not be read".to_string()))?;

    let email = serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|value| {
            value
                .get("email")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|email| !email.is_empty())
                .map(str::to_lowercase)
        })
        .unwrap_or_else(|| "unknown".to_string());

    Ok((Request::from_parts(parts, Body::from(bytes)), email))
}

fn client_ip_key(request: &Request, trust_proxy_headers: bool) -> String {
    if trust_proxy_headers {
        let forwarded_ip = request
            .headers()
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(',').next())
            .map(str::trim)
            .and_then(|value| value.parse::<IpAddr>().ok());
        if let Some(ip) = forwarded_ip {
            return ip.to_string();
        }
    }

    request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|connect_info| connect_info.0.ip().to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

fn canonical_player_key(raw_player_key: &str) -> String {
    let decoded = percent_decode_str(raw_player_key)
        .decode_utf8()
        .map(|decoded| decoded.into_owned())
        .unwrap_or_else(|_| raw_player_key.to_string());

    uuid::Uuid::parse_str(&decoded)
        .map(|player_id| player_id.to_string())
        .unwrap_or(decoded)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LimitedEndpoint {
    Login,
    Logout,
    Registration,
    QrRegistration { player_key: String },
}

impl LimitedEndpoint {
    fn from_request(request: &Request) -> Option<Self> {
        if request.method() != Method::POST {
            return None;
        }

        let path = request.uri().path();
        match path {
            "/auth/login" => return Some(Self::Login),
            "/auth/logout" => return Some(Self::Logout),
            "/auth/register" => return Some(Self::Registration),
            _ => {}
        }

        let segments: Vec<&str> = path.split('/').collect();
        if segments.len() == 7
            && segments[0].is_empty()
            && segments[1] == "public"
            && segments[2] == "tournaments"
            && segments[4] == "player-registrations"
            && segments[6] == "register"
        {
            return Some(Self::QrRegistration {
                player_key: canonical_player_key(segments[5]),
            });
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RateLimitConfig;
    use crate::infrastructure::redis_rate_limiter::RateLimitStoreError;
    use axum::http::StatusCode;
    use axum::routing::post;
    use axum::Router;
    use tower::ServiceExt;

    fn request(method: Method, path: &str) -> Request {
        Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .expect("request should build")
    }

    fn test_rate_config(prefix: &str) -> RateLimitConfig {
        RateLimitConfig {
            redis_url: "redis://127.0.0.1:1/0".to_string(),
            key_prefix: prefix.to_string(),
            login_email_ip_per_minute: 5,
            login_ip_per_minute: 30,
            logout_ip_per_minute: 60,
            registration_ip_per_minute: 10,
            qr_player_ip_per_minute: 10,
            qr_ip_per_minute: 60,
            trust_proxy_headers: false,
        }
    }

    fn unavailable_limiter(prefix: &str) -> RedisRateLimiter {
        let client = redis::Client::open("redis://127.0.0.1:1/0").expect("valid client URL");
        let connection = client
            .get_connection_manager_lazy(
                redis::aio::ConnectionManagerConfig::new().set_number_of_retries(0),
            )
            .expect("lazy connection manager should build");
        RedisRateLimiter::from_parts_for_test(connection, test_rate_config(prefix))
    }

    #[test]
    fn limited_endpoint_matching_is_exact() {
        assert_eq!(
            LimitedEndpoint::Login,
            LimitedEndpoint::from_request(&request(Method::POST, "/auth/login")).unwrap()
        );
        assert_eq!(
            LimitedEndpoint::Logout,
            LimitedEndpoint::from_request(&request(Method::POST, "/auth/logout")).unwrap()
        );
        assert_eq!(
            LimitedEndpoint::Registration,
            LimitedEndpoint::from_request(&request(Method::POST, "/auth/register")).unwrap()
        );
        assert!(LimitedEndpoint::from_request(&request(Method::GET, "/auth/login")).is_none());
        assert!(
            LimitedEndpoint::from_request(&request(Method::POST, "/auth/login/extra")).is_none()
        );
        assert!(LimitedEndpoint::from_request(&request(
            Method::POST,
            "/public/tournaments/tournament/player-registrations/player/register/",
        ))
        .is_none());
    }

    #[test]
    fn qr_registration_player_key_is_extracted() {
        let endpoint = LimitedEndpoint::from_request(&request(
            Method::POST,
            "/public/tournaments/00000000-0000-0000-0000-000000000001/player-registrations/00000000-0000-0000-0000-000000000002/register",
        ))
        .unwrap();

        assert_eq!(
            endpoint,
            LimitedEndpoint::QrRegistration {
                player_key: "00000000-0000-0000-0000-000000000002".to_string()
            }
        );

        let encoded_player_key = "00000000-0000-0000-0000-000000000002".replacen('0', "%30", 1);
        let encoded_path = format!(
            "/public/tournaments/00000000-0000-0000-0000-000000000001/player-registrations/{encoded_player_key}/register"
        );
        let encoded_endpoint =
            LimitedEndpoint::from_request(&request(Method::POST, &encoded_path)).unwrap();
        assert_eq!(endpoint, encoded_endpoint);
    }

    #[tokio::test]
    async fn rate_limit_store_failures_fail_closed() {
        let limiter = unavailable_limiter("fail_closed_test");
        let rules = [RateLimitRule::new("test", "group", "subject", 1)];

        let error = enforce_rules(&limiter, &rules)
            .await
            .expect_err("unavailable store must fail closed");

        assert!(matches!(error, AppError::RateLimitUnavailable));
    }

    #[tokio::test]
    async fn invalid_rate_limit_rules_fail_closed() {
        let limiter = unavailable_limiter("invalid_rule_test");
        let rules = [RateLimitRule::new("test", "group", "subject", 0)];

        let error = enforce_rules(&limiter, &rules)
            .await
            .expect_err("invalid rule must fail closed");

        assert!(matches!(error, AppError::RateLimitUnavailable));
        assert!(matches!(
            limiter.check_all(&rules).await,
            Err(RateLimitStoreError::InvalidRule)
        ));
    }

    #[tokio::test]
    async fn middleware_returns_retryable_503_when_store_is_unavailable() {
        let limiter = unavailable_limiter("middleware_fail_closed_test");
        let app = Router::new()
            .route("/auth/logout", post(|| async { StatusCode::OK }))
            .layer(axum::middleware::from_fn_with_state(
                limiter,
                distributed_rate_limit_middleware,
            ));
        let request = Request::builder()
            .method(Method::POST)
            .uri("/auth/logout")
            .extension(ConnectInfo(SocketAddr::new(
                IpAddr::V4(std::net::Ipv4Addr::new(10, 0, 0, 90)),
                40_000,
            )))
            .body(Body::empty())
            .expect("request should build");

        let response = app.oneshot(request).await.expect("request should complete");

        assert_eq!(StatusCode::SERVICE_UNAVAILABLE, response.status());
        assert_eq!(
            Some(&axum::http::HeaderValue::from_static("5")),
            response.headers().get(axum::http::header::RETRY_AFTER)
        );
    }
}
