use std::collections::HashMap;
use std::net::Ipv6Addr;

use thiserror::Error;
use url::Url;

const DEFAULT_POSTGRES_HOST: &str = "localhost";
const DEFAULT_POSTGRES_PORT: u16 = 5432;
const DEFAULT_SERVER_HOST: &str = "0.0.0.0";
const DEFAULT_SERVER_PORT: u16 = 3000;

/// Runtime configuration loaded from the process environment.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub jwt_secret: String,
    pub host: String,
    pub port: u16,
}

/// Configuration validation failure that never echoes secret values.
#[derive(Debug, Error, PartialEq, Eq)]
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
        let jwt_secret = required_value(&vars, "JWT_SECRET")?;
        let host =
            optional_value(&vars, "HOST")?.unwrap_or_else(|| DEFAULT_SERVER_HOST.to_string());
        let port = parse_port(&vars, "PORT", DEFAULT_SERVER_PORT)?;

        Ok(Self {
            database_url,
            jwt_secret,
            host,
            port,
        })
    }

    /// Return the configured database URL with any password replaced for diagnostics.
    pub fn redacted_database_url(&self) -> String {
        match Url::parse(&self.database_url) {
            Ok(mut url) => {
                if url.password().is_some() {
                    let _ = url.set_password(Some("***"));
                }
                url.into()
            }
            Err(_) => "<invalid database url>".to_string(),
        }
    }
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
            ("JWT_SECRET", "test-secret"),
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
            ("JWT_SECRET", "test-secret"),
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
            ("JWT_SECRET", "test-secret"),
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
}
