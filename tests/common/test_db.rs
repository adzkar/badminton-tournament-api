use std::env;

use axum::Router;
use badminton_tournament_api::build_app;
use badminton_tournament_api::config::{
    AppConfig, AppEnv, CorsConfig, CorsOriginPolicy, RateLimitConfig,
};
use badminton_tournament_api::infrastructure::redis_rate_limiter::RedisRateLimiter;
use migration::{Migrator, MigratorTrait};
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use url::Url;
use uuid::Uuid;

pub const TEST_JWT_SECRET: &str = "test-jwt-secret-with-at-least-32-bytes";

/// A disposable PostgreSQL schema and a fully wired application router for one test.
pub struct TestDb {
    pub app: Router,
    pub db: DatabaseConnection,
    schema_name: String,
    base_url: String,
}

impl TestDb {
    /// Create an isolated schema in the test database and run the real migrations in it.
    pub async fn new() -> Self {
        Self::new_with_customization(|_| {}).await
    }

    /// Create a test application with customized security configuration.
    pub async fn new_with_customization(customize: impl FnOnce(&mut AppConfig)) -> Self {
        dotenvy::dotenv().ok();
        let base_url = env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
            panic!("TEST_DATABASE_URL must point to a PostgreSQL database for integration tests")
        });

        let schema_name = format!("badminton_test_{}", Uuid::new_v4().simple());
        let admin = Database::connect(&base_url)
            .await
            .expect("failed to connect to test database");
        admin
            .execute(Statement::from_string(
                DbBackend::Postgres,
                format!("CREATE SCHEMA {}", quote_ident(&schema_name)),
            ))
            .await
            .expect("failed to create disposable test schema");

        let test_url = database_url_with_search_path(&base_url, &schema_name);
        let db = Database::connect(&test_url)
            .await
            .expect("failed to connect to disposable test schema");
        assert_schema_selected(&db, &schema_name).await;

        Migrator::up(&db, None)
            .await
            .expect("failed to migrate disposable test schema");

        let mut config = test_app_config(&base_url, &schema_name);
        customize(&mut config);
        let rate_limiter = RedisRateLimiter::connect(&config.rate_limit, &config.jwt_secret)
            .await
            .expect("failed to connect to test Redis instance");
        let app = build_app(db.clone(), config, rate_limiter);

        Self {
            app,
            db,
            schema_name,
            base_url,
        }
    }

    /// Drop the disposable schema. Tests should call this explicitly after assertions.
    pub async fn cleanup(self) {
        let Self {
            app,
            db,
            schema_name,
            base_url,
        } = self;
        drop(app);
        drop(db);

        let admin = Database::connect(&base_url)
            .await
            .expect("failed to reconnect to test database");
        admin
            .execute(Statement::from_string(
                DbBackend::Postgres,
                format!(
                    "DROP SCHEMA IF EXISTS {} CASCADE",
                    quote_ident(&schema_name)
                ),
            ))
            .await
            .expect("failed to drop disposable test schema");
    }
}

fn test_app_config(database_url: &str, schema_name: &str) -> AppConfig {
    let redis_url = env::var("TEST_REDIS_URL")
        .or_else(|_| env::var("REDIS_URL"))
        .unwrap_or_else(|_| "redis://localhost:6379/0".to_string());

    AppConfig {
        database_url: database_url.to_string(),
        jwt_secret: TEST_JWT_SECRET.to_string(),
        host: "127.0.0.1".to_string(),
        port: 0,
        app_env: AppEnv::Test,
        cors: CorsConfig {
            origins: CorsOriginPolicy::AllowList(vec!["http://localhost:5173".to_string()]),
        },
        rate_limit: RateLimitConfig {
            redis_url,
            key_prefix: schema_name.to_string(),
            login_email_ip_per_minute: 5,
            login_ip_per_minute: 30,
            logout_ip_per_minute: 60,
            registration_ip_per_minute: 10,
            qr_player_ip_per_minute: 10,
            qr_ip_per_minute: 60,
            trust_proxy_headers: false,
        },
    }
}

async fn assert_schema_selected(db: &DatabaseConnection, expected_schema: &str) {
    let row = db
        .query_one(Statement::from_string(
            DbBackend::Postgres,
            "SELECT current_schema() AS schema_name".to_string(),
        ))
        .await
        .expect("failed to inspect test schema search path")
        .expect("current_schema query returned no rows");
    let current_schema: String = row
        .try_get("", "schema_name")
        .expect("failed to decode current schema");
    assert_eq!(
        expected_schema, current_schema,
        "test connection did not select the disposable schema"
    );
}

fn database_url_with_search_path(base_url: &str, schema_name: &str) -> String {
    let mut url = Url::parse(base_url).expect("TEST_DATABASE_URL must be a valid PostgreSQL URL");
    url.query_pairs_mut()
        .append_pair("options[search_path]", schema_name);
    url.into()
}

fn quote_ident(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}
