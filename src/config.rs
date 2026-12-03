use std::collections::HashMap;
use std::net::Ipv6Addr;

use thiserror::Error;
use url::Url;

const DEFAULT_POSTGRES_HOST: &str = "localhost";
const DEFAULT_POSTGRES_PORT: u16 = 5432;
const DEFAULT_SERVER_HOST: &str = "0.0.0.0";
const DEFAULT_SERVER_PORT: u16 = 3000;
const DEFAULT_RATE_LIMIT_KEY_PREFIX: &str = "badminton-tournament-api";
const DEFAULT_LOGIN_EMAIL_IP_PER_MINUTE: u32 = 5;
const DEFAULT_LOGIN_IP_PER_MINUTE: u32 = 30;
const DEFAULT_LOGOUT_IP_PER_MINUTE: u32 = 60;
const DEFAULT_REGISTRATION_IP_PER_MINUTE: u32 = 10;
const DEFAULT_QR_PLAYER_IP_PER_MINUTE: u32 = 10;
const DEFAULT_QR_IP_PER_MINUTE: u32 = 60;

/// Deployment environment controlling production safeguards and diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Test,
    Production,
}

impl AppEnv {
    /// Whether production-only security safeguards apply.
    pub fn is_production(self) -> bool {
        matches!(self, Self::Production)
    }
}

/// CORS origin policy applied to browser requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorsOriginPolicy {
    /// Do not emit CORS approval headers for any origin.
    DenyAll,
    /// Allow every browser origin. This is valid only outside production.
    AllowAny,
    /// Allow only the exact normalized origins in this list.
    AllowList(Vec<String>),
}

/// Cross-origin browser access configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorsConfig {
    pub origins: CorsOriginPolicy,
}

/// Redis-backed distributed rate-limit configuration.
#[derive(Clone, PartialEq, Eq)]
pub struct RateLimitConfig {
    pub redis_url: String,
    pub key_prefix: String,
    pub login_email_ip_per_minute: u32,
    pub login_ip_per_minute: u32,
    pub logout_ip_per_minute: u32,
    pub registration_ip_per_minute: u32,
    pub qr_player_ip_per_minute: u32,
    pub qr_ip_per_minute: u32,
    pub trust_proxy_headers: bool,
}

/// Runtime configuration loaded from the process environment.
#[derive(Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub jwt_secret: String,
    pub host: String,
    pub port: u16,
    pub app_env: AppEnv,
    pub cors: CorsConfig,
    pub rate_limit: RateLimitConfig,
}

impl std::fmt::Debug for RateLimitConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RateLimitConfig")
            .field(
                "redis_url",
                &redacted_url(&self.redis_url, "<invalid redis url>"),
            )
            .field("key_prefix", &self.key_prefix)
            .field("login_email_ip_per_minute", &self.login_email_ip_per_minute)
            .field("login_ip_per_minute", &self.login_ip_per_minute)
            .field("logout_ip_per_minute", &self.logout_ip_per_minute)
            .field(
                "registration_ip_per_minute",
                &self.registration_ip_per_minute,
            )
            .field("qr_player_ip_per_minute", &self.qr_player_ip_per_minute)
            .field("qr_ip_per_minute", &self.qr_ip_per_minute)
            .field("trust_proxy_headers", &self.trust_proxy_headers)
            .finish()
    }
}

impl std::fmt::Debug for AppConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AppConfig")
            .field("database_url", &self.redacted_database_url())
            .field("jwt_secret", &"<redacted>")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("app_env", &self.app_env)
            .field("cors", &self.cors)
            .field("rate_limit", &self.rate_limit)
            .finish()
    }
}

/// Configuration validation failure that never echoes secret values.
#[derive(Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("missing required environment variable {variable}")]
    MissingRequired { variable: &'static str },

    #[error("environment variable {variable} must not be empty")]
    Empty { variable: &'static str },

    #[error("environment variable {variable} must be a port between 1 and 65535")]
    InvalidPort { variable: &'static str },

    #[error("environment variable {variable} must be a valid PostgreSQL URL: {reason}")]
    InvalidDatabaseUrl {
        variable: &'static str,
        reason: &'static str,
    },

    #[error("environment variable {variable} must be a valid Redis URL: {reason}")]
    InvalidRedisUrl {
        variable: &'static str,
        reason: &'static str,
    },

    #[error("environment variable CORS_ALLOWED_ORIGINS is invalid: {reason}")]
    InvalidCorsOrigins { reason: &'static str },

    #[error("environment variable {variable} must be a positive integer")]
    InvalidPositiveInteger { variable: &'static str },

    #[error("environment variable {variable} must be true or false")]
    InvalidBoolean { variable: &'static str },

    #[error("environment variable RATE_LIMIT_KEY_PREFIX is invalid: {reason}")]
    InvalidRateLimitKeyPrefix { reason: &'static str },

    #[error("environment variable APP_ENV must be one of development, test, or production")]
    InvalidAppEnv,

    #[error("JWT_SECRET is not strong enough: {reason}")]
    WeakJwtSecret { reason: &'static str },
}

impl std::fmt::Debug for ConfigError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, formatter)
    }
}

impl AppConfig {
    /// Load configuration from `.env` and process environment variables.
    pub fn from_env() -> Result<Self, ConfigError> {
        dotenvy::dotenv().ok();
        Self::from_entries(unicode_env_entries())
    }

    fn from_entries<I>(entries: I) -> Result<Self, ConfigError>
    where
        I: IntoIterator<Item = (String, String)>,
    {
        let vars: HashMap<String, String> = entries.into_iter().collect();

        let database_url = resolve_database_url(&vars)?;
        let app_env = parse_app_env(&vars)?;
        let jwt_secret = validate_jwt_secret(required_value(&vars, "JWT_SECRET")?, app_env)?;
        let host =
            optional_value(&vars, "HOST")?.unwrap_or_else(|| DEFAULT_SERVER_HOST.to_string());
        let port = parse_port(&vars, "PORT", DEFAULT_SERVER_PORT)?;
        let cors = parse_cors_config(&vars, app_env)?;
        let rate_limit = parse_rate_limit_config(&vars)?;

        Ok(Self {
            database_url,
            jwt_secret,
            host,
            port,
            app_env,
            cors,
            rate_limit,
        })
    }

    /// Return the configured database URL with credentials replaced for diagnostics.
    pub fn redacted_database_url(&self) -> String {
        redacted_url(&self.database_url, "<invalid database url>")
    }

    /// Return the configured Redis URL with credentials replaced for diagnostics.
    pub fn redacted_redis_url(&self) -> String {
        redacted_url(&self.rate_limit.redis_url, "<invalid redis url>")
    }
}

pub(crate) fn redacted_url(value: &str, invalid_label: &str) -> String {
    match Url::parse(value) {
        Ok(mut url) => {
            if url.password().is_some() {
                let _ = url.set_password(Some("***"));
            }

            let query_pairs: Vec<(String, String)> = url
                .query_pairs()
                .map(|(key, value)| {
                    if is_sensitive_query_key(&key) {
                        (key.into_owned(), "***".to_string())
                    } else {
                        (key.into_owned(), value.into_owned())
                    }
                })
                .collect();
            if !query_pairs.is_empty() {
                let mut pairs = url.query_pairs_mut();
                pairs.clear();
                pairs.extend_pairs(
                    query_pairs
                        .iter()
                        .map(|(key, value)| (key.as_str(), value.as_str())),
                );
            }

            url.into()
        }
        Err(_) => invalid_label.to_string(),
    }
}

fn is_sensitive_query_key(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "api_key"
            | "apikey"
            | "key"
            | "pass"
            | "password"
            | "pwd"
            | "secret"
            | "sslcert"
            | "sslcrl"
            | "sslcrldir"
            | "sslkey"
            | "sslrootcert"
            | "sslpassword"
            | "token"
    )
}

fn parse_cors_config(
    vars: &HashMap<String, String>,
    app_env: AppEnv,
) -> Result<CorsConfig, ConfigError> {
    let Some(raw_origins) = optional_value(vars, "CORS_ALLOWED_ORIGINS")? else {
        return Ok(CorsConfig {
            origins: CorsOriginPolicy::DenyAll,
        });
    };

    let origins: Vec<&str> = raw_origins.split(',').map(str::trim).collect();
    if origins.iter().any(|origin| origin.is_empty()) {
        return Err(ConfigError::InvalidCorsOrigins {
            reason: "entries must not be empty",
        });
    }

    if origins.contains(&"*") {
        if origins.len() != 1 {
            return Err(ConfigError::InvalidCorsOrigins {
                reason: "wildcard cannot be combined with exact origins",
            });
        }
        if app_env.is_production() {
            return Err(ConfigError::InvalidCorsOrigins {
                reason: "wildcard origins are forbidden in production",
            });
        }
        return Ok(CorsConfig {
            origins: CorsOriginPolicy::AllowAny,
        });
    }

    let mut normalized_origins = Vec::with_capacity(origins.len());
    for origin in &origins {
        let Some(normalized) = normalize_cors_origin(origin) else {
            return Err(ConfigError::InvalidCorsOrigins {
                reason: "entries must be exact http or https origins without paths, credentials, query strings, or fragments",
            });
        };
        normalized_origins.push(normalized);
    }

    Ok(CorsConfig {
        origins: CorsOriginPolicy::AllowList(normalized_origins),
    })
}

fn normalize_cors_origin(origin: &str) -> Option<String> {
    if origin.len() > 2048 || origin.ends_with('/') {
        return None;
    }

    let url = Url::parse(origin).ok()?;
    if !(matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|host| !host.is_empty())
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none())
    {
        return None;
    }

    Some(url.origin().ascii_serialization())
}

fn parse_rate_limit_config(vars: &HashMap<String, String>) -> Result<RateLimitConfig, ConfigError> {
    let redis_url = validate_redis_url(required_value(vars, "REDIS_URL")?)?;
    let key_prefix = parse_rate_limit_key_prefix(vars)?;

    Ok(RateLimitConfig {
        redis_url,
        key_prefix,
        login_email_ip_per_minute: parse_positive_u32(
            vars,
            "RATE_LIMIT_LOGIN_EMAIL_IP_PER_MINUTE",
            DEFAULT_LOGIN_EMAIL_IP_PER_MINUTE,
        )?,
        login_ip_per_minute: parse_positive_u32(
            vars,
            "RATE_LIMIT_LOGIN_IP_PER_MINUTE",
            DEFAULT_LOGIN_IP_PER_MINUTE,
        )?,
        logout_ip_per_minute: parse_positive_u32(
            vars,
            "RATE_LIMIT_LOGOUT_IP_PER_MINUTE",
            DEFAULT_LOGOUT_IP_PER_MINUTE,
        )?,
        registration_ip_per_minute: parse_positive_u32(
            vars,
            "RATE_LIMIT_REGISTRATION_IP_PER_MINUTE",
            DEFAULT_REGISTRATION_IP_PER_MINUTE,
        )?,
        qr_player_ip_per_minute: parse_positive_u32(
            vars,
            "RATE_LIMIT_QR_PLAYER_IP_PER_MINUTE",
            DEFAULT_QR_PLAYER_IP_PER_MINUTE,
        )?,
        qr_ip_per_minute: parse_positive_u32(
            vars,
            "RATE_LIMIT_QR_IP_PER_MINUTE",
            DEFAULT_QR_IP_PER_MINUTE,
        )?,
        trust_proxy_headers: parse_bool(vars, "RATE_LIMIT_TRUST_PROXY_HEADERS", false)?,
    })
}

fn validate_redis_url(value: String) -> Result<String, ConfigError> {
    let url = Url::parse(&value).map_err(|_| ConfigError::InvalidRedisUrl {
        variable: "REDIS_URL",
        reason: "invalid URL syntax",
    })?;

    if !matches!(url.scheme(), "redis" | "rediss") {
        return Err(ConfigError::InvalidRedisUrl {
            variable: "REDIS_URL",
            reason: "scheme must be redis or rediss",
        });
    }

    if url.host_str().is_none_or(str::is_empty) {
        return Err(ConfigError::InvalidRedisUrl {
            variable: "REDIS_URL",
            reason: "host is required",
        });
    }

    let path = url.path();
    if path.len() > 1 && !path[1..].chars().all(|c| c.is_ascii_digit()) {
        return Err(ConfigError::InvalidRedisUrl {
            variable: "REDIS_URL",
            reason: "database index must be numeric",
        });
    }

    if url.fragment().is_some() {
        return Err(ConfigError::InvalidRedisUrl {
            variable: "REDIS_URL",
            reason: "fragments are not supported",
        });
    }

    Ok(value)
}

fn parse_rate_limit_key_prefix(vars: &HashMap<String, String>) -> Result<String, ConfigError> {
    let prefix = optional_value(vars, "RATE_LIMIT_KEY_PREFIX")?
        .unwrap_or_else(|| DEFAULT_RATE_LIMIT_KEY_PREFIX.to_string());

    if prefix.len() > 64
        || !prefix
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
    {
        return Err(ConfigError::InvalidRateLimitKeyPrefix {
            reason: "use at most 64 ASCII alphanumeric, hyphen, or underscore characters",
        });
    }

    Ok(prefix)
}

fn parse_positive_u32(
    vars: &HashMap<String, String>,
    name: &'static str,
    default: u32,
) -> Result<u32, ConfigError> {
    match optional_value(vars, name)? {
        None => Ok(default),
        Some(value) => match value.parse::<u32>() {
            Ok(parsed) if parsed > 0 => Ok(parsed),
            _ => Err(ConfigError::InvalidPositiveInteger { variable: name }),
        },
    }
}

fn parse_bool(
    vars: &HashMap<String, String>,
    name: &'static str,
    default: bool,
) -> Result<bool, ConfigError> {
    match optional_value(vars, name)? {
        None => Ok(default),
        Some(value) if value == "true" => Ok(true),
        Some(value) if value == "false" => Ok(false),
        Some(_) => Err(ConfigError::InvalidBoolean { variable: name }),
    }
}

fn parse_app_env(vars: &HashMap<String, String>) -> Result<AppEnv, ConfigError> {
    match required_value(vars, "APP_ENV")?
        .to_ascii_lowercase()
        .as_str()
    {
        "development" => Ok(AppEnv::Development),
        "test" => Ok(AppEnv::Test),
        "production" => Ok(AppEnv::Production),
        _ => Err(ConfigError::InvalidAppEnv),
    }
}

fn validate_jwt_secret(secret: String, app_env: AppEnv) -> Result<String, ConfigError> {
    if secret.trim() != secret {
        return Err(ConfigError::WeakJwtSecret {
            reason: "must not have leading or trailing whitespace",
        });
    }
    if secret.len() < 32 {
        return Err(ConfigError::WeakJwtSecret {
            reason: "must be at least 32 bytes",
        });
    }

    if app_env.is_production() {
        let normalized = secret.to_ascii_lowercase();
        if normalized == "replace_with_a_long_random_secret"
            || ["password", "secret", "changeme"]
                .iter()
                .any(|weak| normalized.contains(weak))
        {
            return Err(ConfigError::WeakJwtSecret {
                reason: "must not use an example or commonly guessed value",
            });
        }
        if is_trivially_repeated(secret.as_bytes()) || is_simple_ordered_sequence(&secret) {
            return Err(ConfigError::WeakJwtSecret {
                reason: "must not be a trivial repeated or ordered sequence",
            });
        }
        if shannon_entropy_bits(secret.as_bytes()) < 128.0 {
            return Err(ConfigError::WeakJwtSecret {
                reason: "must contain high-entropy random material",
            });
        }
    }

    Ok(secret)
}

fn is_trivially_repeated(bytes: &[u8]) -> bool {
    if bytes.len() < 2 {
        return true;
    }

    (1..=bytes.len() / 2).any(|period| {
        bytes.len().is_multiple_of(period)
            && bytes.chunks(period).all(|chunk| chunk == &bytes[..period])
    })
}

fn is_simple_ordered_sequence(secret: &str) -> bool {
    const SEQUENCE_ALPHABETS: &[&str] = &[
        "abcdefghijklmnopqrstuvwxyz",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        "0123456789",
        "qwertyuiop",
        "asdfghjkl",
        "zxcvbnm",
    ];
    const ORDERED_RUN_THRESHOLD: usize = 8;

    let chars: Vec<char> = secret.chars().collect();
    let alphabet_sequence = SEQUENCE_ALPHABETS.iter().any(|alphabet| {
        let alphabet_chars: Vec<char> = alphabet.chars().collect();
        let positions: Option<Vec<usize>> = chars
            .iter()
            .map(|character| {
                alphabet_chars
                    .iter()
                    .position(|candidate| candidate == character)
            })
            .collect();

        positions.is_some_and(|positions| {
            let alphabet_len = alphabet_chars.len();
            positions.windows(2).all(|window| {
                (window[0] + 1) % alphabet_len == window[1]
                    || (window[1] + 1) % alphabet_len == window[0]
            })
        })
    });
    if alphabet_sequence {
        return true;
    }

    let mut longest_ordered_run = 1usize;
    let mut current_ordered_run = 1usize;
    for window in chars.windows(2) {
        if u32::abs_diff(window[0] as u32, window[1] as u32) == 1 {
            current_ordered_run += 1;
            longest_ordered_run = longest_ordered_run.max(current_ordered_run);
        } else {
            current_ordered_run = 1;
        }
    }

    longest_ordered_run >= ORDERED_RUN_THRESHOLD
}

fn shannon_entropy_bits(bytes: &[u8]) -> f64 {
    let mut counts = [0usize; 256];
    for byte in bytes {
        counts[*byte as usize] += 1;
    }

    let len = bytes.len() as f64;
    let entropy_per_byte = counts
        .into_iter()
        .filter(|count| *count > 0)
        .map(|count| {
            let probability = count as f64 / len;
            -probability * probability.log2()
        })
        .sum::<f64>();

    entropy_per_byte * len
}

fn unicode_env_entries() -> impl Iterator<Item = (String, String)> {
    std::env::vars_os().filter_map(
        |(key, value)| match (key.into_string(), value.into_string()) {
            (Ok(key), Ok(value)) => Some((key, value)),
            _ => None,
        },
    )
}

fn resolve_database_url(vars: &HashMap<String, String>) -> Result<String, ConfigError> {
    if let Some(database_url) = optional_value(vars, "DATABASE_URL")? {
        validate_database_url(&database_url)?;
        return Ok(database_url);
    }

    let user = required_value(vars, "POSTGRES_USER")?;
    let password = required_value(vars, "POSTGRES_PASSWORD")?;
    let database = required_value(vars, "POSTGRES_DB")?;
    let host =
        optional_value(vars, "POSTGRES_HOST")?.unwrap_or_else(|| DEFAULT_POSTGRES_HOST.to_string());
    let port = parse_port(vars, "POSTGRES_PORT", DEFAULT_POSTGRES_PORT)?;

    build_database_url(&user, &password, &database, &host, port)
}

fn build_database_url(
    user: &str,
    password: &str,
    database: &str,
    host: &str,
    port: u16,
) -> Result<String, ConfigError> {
    let host = format_host_for_url(host);
    let base = format!("postgres://{host}:{port}");
    let mut url = Url::parse(&base).map_err(|_| ConfigError::InvalidDatabaseUrl {
        variable: "POSTGRES_HOST",
        reason: "invalid host or port",
    })?;

    url.set_username(user)
        .map_err(|_| ConfigError::InvalidDatabaseUrl {
            variable: "POSTGRES_USER",
            reason: "invalid username",
        })?;
    url.set_password(Some(password))
        .map_err(|_| ConfigError::InvalidDatabaseUrl {
            variable: "POSTGRES_PASSWORD",
            reason: "invalid password",
        })?;
    url.set_path(database);

    validate_database_url(url.as_str())?;
    Ok(url.into())
}

fn validate_database_url(value: &str) -> Result<(), ConfigError> {
    let url = Url::parse(value).map_err(|_| ConfigError::InvalidDatabaseUrl {
        variable: "DATABASE_URL",
        reason: "invalid URL syntax",
    })?;

    if !matches!(url.scheme(), "postgres" | "postgresql") {
        return Err(ConfigError::InvalidDatabaseUrl {
            variable: "DATABASE_URL",
            reason: "scheme must be postgres or postgresql",
        });
    }

    let has_socket_host = url
        .query_pairs()
        .any(|(key, value)| key == "host" && !value.trim().is_empty());
    if url.host_str().is_none_or(str::is_empty) && !has_socket_host {
        return Err(ConfigError::InvalidDatabaseUrl {
            variable: "DATABASE_URL",
            reason: "host is required",
        });
    }

    if url.path().trim_matches('/').is_empty() {
        return Err(ConfigError::InvalidDatabaseUrl {
            variable: "DATABASE_URL",
            reason: "database name is required",
        });
    }

    Ok(())
}

fn format_host_for_url(host: &str) -> String {
    if host.parse::<Ipv6Addr>().is_ok() && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_string()
    }
}

fn required_value(
    vars: &HashMap<String, String>,
    name: &'static str,
) -> Result<String, ConfigError> {
    match vars.get(name) {
        None => Err(ConfigError::MissingRequired { variable: name }),
        Some(value) if value.trim().is_empty() => Err(ConfigError::Empty { variable: name }),
        Some(value) => Ok(value.clone()),
    }
}

fn optional_value(
    vars: &HashMap<String, String>,
    name: &'static str,
) -> Result<Option<String>, ConfigError> {
    match vars.get(name) {
        None => Ok(None),
        Some(value) if value.trim().is_empty() => Err(ConfigError::Empty { variable: name }),
        Some(value) => Ok(Some(value.clone())),
    }
}

fn parse_port(
    vars: &HashMap<String, String>,
    name: &'static str,
    default: u16,
) -> Result<u16, ConfigError> {
    match optional_value(vars, name)? {
        None => Ok(default),
        Some(value) => match value.parse::<u16>() {
            Ok(port) if port > 0 => Ok(port),
            _ => Err(ConfigError::InvalidPort { variable: name }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(items: &[(&str, &str)]) -> Vec<(String, String)> {
        items
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect()
    }

    fn component_entries() -> Vec<(String, String)> {
        entries(&[
            ("POSTGRES_USER", "tournament_user"),
            ("POSTGRES_PASSWORD", "tournament_pass"),
            ("POSTGRES_DB", "tournament_db"),
            ("JWT_SECRET", "test-jwt-secret-with-at-least-32-bytes"),
            ("APP_ENV", "development"),
            ("REDIS_URL", "redis://localhost:6379/0"),
        ])
    }

    #[test]
    fn database_url_takes_precedence_over_component_variables() {
        let mut vars = component_entries();
        vars.extend(entries(&[
            (
                "DATABASE_URL",
                "postgresql://other_user:other_pass@db.example.com:5544/other_db",
            ),
            ("POSTGRES_HOST", "ignored.example.com"),
        ]));

        let config = AppConfig::from_entries(vars).expect("config should parse");

        assert_eq!(
            config.database_url,
            "postgresql://other_user:other_pass@db.example.com:5544/other_db"
        );
    }

    #[test]
    fn component_variables_support_non_localhost_host_and_port() {
        let mut vars = component_entries();
        vars.extend(entries(&[
            ("POSTGRES_HOST", "db.example.com"),
            ("POSTGRES_PORT", "5544"),
        ]));

        let config = AppConfig::from_entries(vars).expect("config should parse");

        assert_eq!(
            config.database_url,
            "postgres://tournament_user:tournament_pass@db.example.com:5544/tournament_db"
        );
    }

    #[test]
    fn component_variables_percent_encode_credentials() {
        let vars = entries(&[
            ("POSTGRES_USER", "user@example.com"),
            ("POSTGRES_PASSWORD", "p@ss/word"),
            ("POSTGRES_DB", "tournament_db"),
            ("JWT_SECRET", "test-jwt-secret-with-at-least-32-bytes"),
            ("APP_ENV", "development"),
            ("REDIS_URL", "redis://localhost:6379/0"),
        ]);

        let config = AppConfig::from_entries(vars).expect("config should parse");

        assert!(config.database_url.contains("user%40example.com"));
        assert!(config.database_url.contains("p%40ss%2Fword"));
    }

    #[test]
    fn server_host_and_port_have_defaults_and_can_be_overridden() {
        let config = AppConfig::from_entries(component_entries()).expect("config should parse");
        assert_eq!(config.host, DEFAULT_SERVER_HOST);
        assert_eq!(config.port, DEFAULT_SERVER_PORT);

        let mut vars = component_entries();
        vars.extend(entries(&[("HOST", "127.0.0.1"), ("PORT", "3100")]));
        let config = AppConfig::from_entries(vars).expect("config should parse");
        assert_eq!(config.host, "127.0.0.1");
        assert_eq!(config.port, 3100);
    }

    #[test]
    fn missing_component_variable_fails_fast_without_echoing_values() {
        let vars = entries(&[
            ("POSTGRES_PASSWORD", "tournament_pass"),
            ("POSTGRES_DB", "tournament_db"),
            ("JWT_SECRET", "test-jwt-secret-with-at-least-32-bytes"),
            ("APP_ENV", "development"),
            ("REDIS_URL", "redis://localhost:6379/0"),
        ]);

        let error = AppConfig::from_entries(vars).expect_err("config should fail");

        assert_eq!(
            error,
            ConfigError::MissingRequired {
                variable: "POSTGRES_USER"
            }
        );
        assert!(!error.to_string().contains("tournament_pass"));
    }

    #[test]
    fn socket_postgres_urls_with_explicit_host_query_are_accepted() {
        for database_url in [
            "postgres:///tournament_db?host=/var/run/postgresql",
            "postgresql:///tournament_db?host=%2Fvar%2Frun%2Fpostgresql",
        ] {
            let mut vars = component_entries();
            vars.extend(entries(&[("DATABASE_URL", database_url)]));

            let config = AppConfig::from_entries(vars).expect("socket config should parse");
            assert_eq!(config.database_url, database_url);
        }
    }

    #[test]
    fn malformed_database_urls_are_rejected() {
        for database_url in [
            "mysql://localhost/tournament_db",
            "postgres:///tournament_db",
            "postgres://localhost",
            "not a url",
        ] {
            let mut vars = component_entries();
            vars.extend(entries(&[("DATABASE_URL", database_url)]));

            let error = AppConfig::from_entries(vars).expect_err("config should fail");
            assert!(matches!(error, ConfigError::InvalidDatabaseUrl { .. }));
        }
    }

    #[test]
    fn invalid_ports_are_rejected() {
        for (name, value) in [("PORT", "0"), ("POSTGRES_PORT", "not-a-port")] {
            let mut vars = component_entries();
            vars.extend(entries(&[(name, value)]));

            let error = AppConfig::from_entries(vars).expect_err("config should fail");
            assert_eq!(error, ConfigError::InvalidPort { variable: name });
        }
    }

    #[test]
    fn app_env_is_required_and_validated() {
        let mut vars = component_entries();
        vars.retain(|(key, _)| key != "APP_ENV");
        let error = AppConfig::from_entries(vars).expect_err("missing APP_ENV should fail");
        assert_eq!(
            error,
            ConfigError::MissingRequired {
                variable: "APP_ENV"
            }
        );
        assert_eq!(
            format!("{error:?}"),
            "missing required environment variable APP_ENV"
        );

        let mut vars = component_entries();
        vars.extend(entries(&[("APP_ENV", "staging")]));
        let error = AppConfig::from_entries(vars).expect_err("invalid APP_ENV should fail");
        assert_eq!(error, ConfigError::InvalidAppEnv);
    }

    #[test]
    fn jwt_secret_requires_32_bytes_in_every_environment() {
        for app_env in ["development", "test", "production"] {
            let mut vars = component_entries();
            vars.extend(entries(&[
                ("APP_ENV", app_env),
                ("JWT_SECRET", "short-secret"),
            ]));

            let error = AppConfig::from_entries(vars).expect_err("short secret should fail");
            assert_eq!(
                error,
                ConfigError::WeakJwtSecret {
                    reason: "must be at least 32 bytes"
                }
            );
            assert!(!error.to_string().contains("short-secret"));
        }
    }

    #[test]
    fn production_rejects_weak_example_repeated_and_low_entropy_secrets() {
        for secret in [
            "replace_with_a_long_random_secret",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "abcdabcdabcdabcdabcdabcdabcdabcd",
            "aaaaaaaaaaaaaaaabbbbbbbbbbbbbbbc",
            "abcdefghijklmnopqrstuvwxyzabcdef",
            "abcdefghijklmnopqrstuvwxyz012345",
            "production-secret-production-secret",
        ] {
            let mut vars = component_entries();
            vars.extend(entries(&[
                ("APP_ENV", "production"),
                ("JWT_SECRET", secret),
            ]));

            let error =
                AppConfig::from_entries(vars).expect_err("weak production secret should fail");
            assert!(matches!(error, ConfigError::WeakJwtSecret { .. }));
            assert!(!error.to_string().contains(secret));
        }
    }

    #[test]
    fn production_accepts_high_entropy_secret() {
        let secret = "K9v$2mQ!xZ7#pL4&sD8@fG6*hJ3%rT5^yU1";
        let mut vars = component_entries();
        vars.extend(entries(&[
            ("APP_ENV", "production"),
            ("JWT_SECRET", secret),
        ]));

        let config = AppConfig::from_entries(vars).expect("production config should parse");
        assert_eq!(config.app_env, AppEnv::Production);
        assert_eq!(config.jwt_secret, secret);
    }

    #[test]
    fn jwt_secret_rejects_surrounding_whitespace_without_echoing_it() {
        let secret = " test-jwt-secret-with-at-least-32-bytes ";
        let mut vars = component_entries();
        vars.extend(entries(&[("JWT_SECRET", secret)]));

        let error = AppConfig::from_entries(vars).expect_err("whitespace secret should fail");
        assert!(matches!(error, ConfigError::WeakJwtSecret { .. }));
        assert!(!error.to_string().contains(secret));
    }

    #[test]
    fn cors_defaults_to_deny_all_and_accepts_exact_origin_lists() {
        let config = AppConfig::from_entries(component_entries()).expect("config should parse");
        assert_eq!(config.cors.origins, CorsOriginPolicy::DenyAll);

        let mut vars = component_entries();
        vars.extend(entries(&[(
            "CORS_ALLOWED_ORIGINS",
            "https://viewer.example.com, http://localhost:5173",
        )]));
        let config = AppConfig::from_entries(vars).expect("config should parse");
        assert_eq!(
            config.cors.origins,
            CorsOriginPolicy::AllowList(vec![
                "https://viewer.example.com".to_string(),
                "http://localhost:5173".to_string(),
            ])
        );

        let mut vars = component_entries();
        vars.extend(entries(&[(
            "CORS_ALLOWED_ORIGINS",
            "HTTPS://VIEWER.EXAMPLE.COM:443",
        )]));
        let config = AppConfig::from_entries(vars).expect("config should parse");
        assert_eq!(
            config.cors.origins,
            CorsOriginPolicy::AllowList(vec!["https://viewer.example.com".to_string()])
        );
    }

    #[test]
    fn cors_wildcard_is_allowed_only_outside_production() {
        let mut vars = component_entries();
        vars.extend(entries(&[("CORS_ALLOWED_ORIGINS", "*")]));
        let config = AppConfig::from_entries(vars).expect("development wildcard should parse");
        assert_eq!(config.cors.origins, CorsOriginPolicy::AllowAny);

        let mut vars = component_entries();
        vars.extend(entries(&[
            ("APP_ENV", "production"),
            ("JWT_SECRET", "K9v$2mQ!xZ7#pL4&sD8@fG6*hJ3%rT5^yU1"),
            ("CORS_ALLOWED_ORIGINS", "*"),
        ]));
        let error = AppConfig::from_entries(vars).expect_err("production wildcard should fail");
        assert!(matches!(error, ConfigError::InvalidCorsOrigins { .. }));
    }

    #[test]
    fn invalid_cors_origins_are_rejected_without_echoing_values() {
        for origins in [
            "https://viewer.example.com/path",
            "https://user:pass@viewer.example.com",
            "https://viewer.example.com?query=1",
            "javascript://viewer.example.com",
            "https://viewer.example.com,",
            "*,https://viewer.example.com",
        ] {
            let mut vars = component_entries();
            vars.extend(entries(&[("CORS_ALLOWED_ORIGINS", origins)]));
            let error = AppConfig::from_entries(vars).expect_err("invalid CORS should fail");
            assert!(matches!(error, ConfigError::InvalidCorsOrigins { .. }));
            assert!(!error.to_string().contains("pass"));
        }
    }

    #[test]
    fn redis_url_is_required_validated_and_redacted() {
        let mut vars = component_entries();
        vars.retain(|(key, _)| key != "REDIS_URL");
        let error = AppConfig::from_entries(vars).expect_err("missing REDIS_URL should fail");
        assert_eq!(
            error,
            ConfigError::MissingRequired {
                variable: "REDIS_URL"
            }
        );

        for redis_url in [
            "postgres://localhost/0",
            "redis:///0",
            "redis://localhost/not-a-number",
            "redis://localhost/0#insecure",
            "not a url",
        ] {
            let mut vars = component_entries();
            vars.extend(entries(&[("REDIS_URL", redis_url)]));
            let error = AppConfig::from_entries(vars).expect_err("invalid Redis URL should fail");
            assert!(matches!(error, ConfigError::InvalidRedisUrl { .. }));
        }

        for redis_url in [
            "redis://localhost:6379",
            "redis://localhost:6379/",
            "redis://localhost:6379/0",
        ] {
            let mut vars = component_entries();
            vars.extend(entries(&[("REDIS_URL", redis_url)]));
            AppConfig::from_entries(vars).expect("valid Redis URL should parse");
        }

        let mut vars = component_entries();
        vars.extend(entries(&[(
            "REDIS_URL",
            "redis://limiter:redis-secret@redis.example.com:6380/2?token=query-secret",
        )]));
        let config = AppConfig::from_entries(vars).expect("valid Redis URL should parse");
        let redacted = config.redacted_redis_url();
        assert!(!redacted.contains("redis-secret"));
        assert!(!redacted.contains("query-secret"));
        assert!(redacted.contains("redis.example.com"));
    }

    #[test]
    fn rate_limits_have_balanced_defaults_and_validate_overrides() {
        let config = AppConfig::from_entries(component_entries()).expect("config should parse");
        assert_eq!(config.rate_limit.login_email_ip_per_minute, 5);
        assert_eq!(config.rate_limit.login_ip_per_minute, 30);
        assert_eq!(config.rate_limit.logout_ip_per_minute, 60);
        assert_eq!(config.rate_limit.registration_ip_per_minute, 10);
        assert_eq!(config.rate_limit.qr_player_ip_per_minute, 10);
        assert_eq!(config.rate_limit.qr_ip_per_minute, 60);
        assert!(!config.rate_limit.trust_proxy_headers);

        let mut vars = component_entries();
        vars.extend(entries(&[
            ("RATE_LIMIT_LOGIN_EMAIL_IP_PER_MINUTE", "2"),
            ("RATE_LIMIT_LOGIN_IP_PER_MINUTE", "3"),
            ("RATE_LIMIT_LOGOUT_IP_PER_MINUTE", "4"),
            ("RATE_LIMIT_REGISTRATION_IP_PER_MINUTE", "5"),
            ("RATE_LIMIT_QR_PLAYER_IP_PER_MINUTE", "6"),
            ("RATE_LIMIT_QR_IP_PER_MINUTE", "7"),
            ("RATE_LIMIT_TRUST_PROXY_HEADERS", "true"),
            ("RATE_LIMIT_KEY_PREFIX", "custom_prefix-1"),
        ]));
        let config = AppConfig::from_entries(vars).expect("rate overrides should parse");
        assert_eq!(config.rate_limit.login_email_ip_per_minute, 2);
        assert_eq!(config.rate_limit.login_ip_per_minute, 3);
        assert_eq!(config.rate_limit.logout_ip_per_minute, 4);
        assert_eq!(config.rate_limit.registration_ip_per_minute, 5);
        assert_eq!(config.rate_limit.qr_player_ip_per_minute, 6);
        assert_eq!(config.rate_limit.qr_ip_per_minute, 7);
        assert!(config.rate_limit.trust_proxy_headers);
        assert_eq!(config.rate_limit.key_prefix, "custom_prefix-1");

        for (name, value) in [
            ("RATE_LIMIT_LOGIN_EMAIL_IP_PER_MINUTE", "0"),
            ("RATE_LIMIT_LOGIN_IP_PER_MINUTE", "0"),
            ("RATE_LIMIT_LOGOUT_IP_PER_MINUTE", "0"),
            ("RATE_LIMIT_REGISTRATION_IP_PER_MINUTE", "0"),
            ("RATE_LIMIT_QR_PLAYER_IP_PER_MINUTE", "0"),
            ("RATE_LIMIT_QR_IP_PER_MINUTE", "0"),
        ] {
            let mut vars = component_entries();
            vars.extend(entries(&[(name, value)]));
            let error = AppConfig::from_entries(vars).expect_err("zero rate limit should fail");
            assert_eq!(
                error,
                ConfigError::InvalidPositiveInteger { variable: name }
            );
        }
    }

    #[test]
    fn rate_limit_key_prefix_and_proxy_boolean_are_validated() {
        for prefix in ["", "has spaces", "has:colon", &"x".repeat(65)] {
            let mut vars = component_entries();
            if prefix.is_empty() {
                vars.extend(entries(&[("RATE_LIMIT_KEY_PREFIX", " ")]));
            } else {
                vars.extend(entries(&[("RATE_LIMIT_KEY_PREFIX", prefix)]));
            }
            let error = AppConfig::from_entries(vars).expect_err("invalid prefix should fail");
            assert!(matches!(
                error,
                ConfigError::Empty { .. } | ConfigError::InvalidRateLimitKeyPrefix { .. }
            ));
        }

        let mut vars = component_entries();
        vars.extend(entries(&[("RATE_LIMIT_TRUST_PROXY_HEADERS", "yes")]));
        let error = AppConfig::from_entries(vars).expect_err("invalid boolean should fail");
        assert_eq!(
            error,
            ConfigError::InvalidBoolean {
                variable: "RATE_LIMIT_TRUST_PROXY_HEADERS"
            }
        );
    }

    #[test]
    fn config_debug_output_redacts_secrets() {
        let jwt_secret = "test-jwt-secret-with-at-least-32-bytes";
        let mut vars = component_entries();
        vars.extend(entries(&[
            (
                "DATABASE_URL",
                "postgres://tournament_user:db-debug-secret@db.example.com:5432/tournament_db",
            ),
            (
                "REDIS_URL",
                "redis://limiter:redis-debug-secret@redis.example.com:6380/2",
            ),
        ]));
        let config = AppConfig::from_entries(vars).expect("config should parse");

        let debug = format!("{config:?}");

        assert!(!debug.contains("db-debug-secret"));
        assert!(!debug.contains("redis-debug-secret"));
        assert!(!debug.contains(jwt_secret));
        assert!(debug.contains("db.example.com"));
        assert!(debug.contains("redis.example.com"));
    }

    #[test]
    fn redacted_database_url_hides_password() {
        let mut vars = component_entries();
        vars.extend(entries(&[(
            "DATABASE_URL",
            "postgres://tournament_user:super-secret@db.example.com:5432/tournament_db",
        )]));

        let config = AppConfig::from_entries(vars).expect("config should parse");
        let redacted = config.redacted_database_url();

        assert!(!redacted.contains("super-secret"));
        assert!(redacted.contains("db.example.com"));
    }

    #[test]
    fn redacted_database_url_hides_sensitive_query_parameters() {
        let mut vars = component_entries();
        vars.extend(entries(&[(
            "DATABASE_URL",
            "postgres://tournament_user:super-secret@db.example.com:5432/tournament_db?password=query-secret&token=query-token&sslmode=require",
        )]));

        let config = AppConfig::from_entries(vars).expect("config should parse");
        let redacted = config.redacted_database_url();

        assert!(!redacted.contains("super-secret"));
        assert!(!redacted.contains("query-secret"));
        assert!(!redacted.contains("query-token"));
        assert!(redacted.contains("sslmode=require"));
        assert!(redacted.contains("db.example.com"));
    }
}
