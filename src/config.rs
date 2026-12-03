use std::collections::HashMap;
use std::net::Ipv6Addr;

use thiserror::Error;
use url::Url;

const DEFAULT_POSTGRES_HOST: &str = "localhost";
const DEFAULT_POSTGRES_PORT: u16 = 5432;
const DEFAULT_SERVER_HOST: &str = "0.0.0.0";
const DEFAULT_SERVER_PORT: u16 = 3000;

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

/// Runtime configuration loaded from the process environment.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub jwt_secret: String,
    pub host: String,
    pub port: u16,
    pub app_env: AppEnv,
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

        Ok(Self {
            database_url,
            jwt_secret,
            host,
            port,
            app_env,
        })
    }

    /// Return the configured database URL with any password replaced for diagnostics.
    pub fn redacted_database_url(&self) -> String {
        match Url::parse(&self.database_url) {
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
            Err(_) => "<invalid database url>".to_string(),
        }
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
