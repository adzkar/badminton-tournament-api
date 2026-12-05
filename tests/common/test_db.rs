use std::env;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::Router;
use badminton_tournament_api::build_app;
use badminton_tournament_api::config::{
    AppConfig, AppEnv, CorsConfig, CorsOriginPolicy, RateLimitConfig,
};
use badminton_tournament_api::infrastructure::redis_rate_limiter::RedisRateLimiter;
use migration::{Migrator, MigratorTrait};
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;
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

    /// Create a test application and a counter for PostgreSQL statements executed through SeaORM.
    pub async fn new_with_query_counter() -> (Self, Arc<AtomicUsize>) {
        let query_counter = Arc::new(AtomicUsize::new(0));
        let base_url = test_database_url();
        let test = Self::new_with_database_urls(
            base_url.clone(),
            base_url,
            |_| {},
            Some(query_counter.clone()),
        )
        .await;

        (test, query_counter)
    }

    /// Create a test application with customized security configuration.
    pub async fn new_with_customization(customize: impl FnOnce(&mut AppConfig)) -> Self {
        let base_url = test_database_url();
        Self::new_with_database_urls(base_url.clone(), base_url, customize, None).await
    }

    /// Create a test application whose PostgreSQL traffic can be interrupted and restored.
    pub async fn new_with_postgres_proxy() -> (Self, TestPostgresProxy) {
        let direct_base_url = test_database_url();
        let proxy = TestPostgresProxy::start(&direct_base_url).await;
        let proxied_base_url = proxy.proxied_database_url(&direct_base_url);
        let test =
            Self::new_with_database_urls(proxied_base_url, direct_base_url, |_| {}, None).await;

        (test, proxy)
    }

    async fn new_with_database_urls(
        connect_base_url: String,
        cleanup_base_url: String,
        customize: impl FnOnce(&mut AppConfig),
        query_counter: Option<Arc<AtomicUsize>>,
    ) -> Self {
        let schema_name = format!("badminton_test_{}", Uuid::new_v4().simple());
        let admin = Database::connect(&connect_base_url)
            .await
            .expect("failed to connect to test database");
        admin
            .execute(Statement::from_string(
                DbBackend::Postgres,
                format!("CREATE SCHEMA {}", quote_ident(&schema_name)),
            ))
            .await
            .expect("failed to create disposable test schema");

        let test_url = database_url_with_search_path(&connect_base_url, &schema_name);
        let mut db = Database::connect(&test_url)
            .await
            .expect("failed to connect to disposable test schema");
        if let Some(query_counter) = query_counter {
            db.set_metric_callback(move |_info| {
                query_counter.fetch_add(1, Ordering::SeqCst);
            });
        }
        assert_schema_selected(&db, &schema_name).await;

        Migrator::up(&db, None)
            .await
            .expect("failed to migrate disposable test schema");

        let mut config = test_app_config(&connect_base_url, &schema_name);
        customize(&mut config);
        let rate_limiter = RedisRateLimiter::connect(&config.rate_limit, &config.jwt_secret)
            .await
            .expect("failed to connect to test Redis instance");
        let app = build_app(db.clone(), config, rate_limiter);

        Self {
            app,
            db,
            schema_name,
            base_url: cleanup_base_url,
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

/// A loopback TCP proxy that can temporarily interrupt PostgreSQL connectivity in tests.
pub struct TestPostgresProxy {
    port: u16,
    enabled: watch::Sender<bool>,
    listener_task: JoinHandle<()>,
}

impl TestPostgresProxy {
    async fn start(database_url: &str) -> Self {
        let url = Url::parse(database_url).expect("TEST_DATABASE_URL must be a valid URL");
        let target_host = url
            .host_str()
            .filter(|host| !host.is_empty())
            .expect("proxied PostgreSQL tests require a TCP database host")
            .to_string();
        let target_port = url.port().unwrap_or(5432);
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("failed to bind PostgreSQL test proxy");
        let port = listener
            .local_addr()
            .expect("failed to inspect PostgreSQL test proxy address")
            .port();
        let (enabled, enabled_rx) = watch::channel(true);
        let enabled_for_listener = enabled.clone();

        let listener_task = tokio::spawn(async move {
            loop {
                let Ok((mut client, _)) = listener.accept().await else {
                    continue;
                };
                if !*enabled_rx.borrow() {
                    continue;
                }

                let target_host = target_host.clone();
                let connection_enabled = enabled_for_listener.subscribe();
                tokio::spawn(async move {
                    if !*connection_enabled.borrow() {
                        return;
                    }
                    let Ok(mut server) =
                        TcpStream::connect((target_host.as_str(), target_port)).await
                    else {
                        return;
                    };
                    if !*connection_enabled.borrow() {
                        return;
                    }

                    tokio::select! {
                        _ = copy_bidirectional(&mut client, &mut server) => {},
                        _ = wait_until_disabled(connection_enabled) => {},
                    }
                });
            }
        });

        Self {
            port,
            enabled,
            listener_task,
        }
    }

    /// Drop active proxied connections and reject new connections.
    pub fn disable(&self) {
        let _ = self.enabled.send(false);
    }

    /// Allow new proxied connections after an interruption.
    pub fn enable(&self) {
        let _ = self.enabled.send(true);
    }

    fn proxied_database_url(&self, database_url: &str) -> String {
        let mut url = Url::parse(database_url).expect("TEST_DATABASE_URL must be a valid URL");
        url.set_host(Some("127.0.0.1"))
            .expect("failed to point test database URL at proxy host");
        url.set_port(Some(self.port))
            .expect("failed to point test database URL at proxy port");
        url.into()
    }
}

impl Drop for TestPostgresProxy {
    fn drop(&mut self) {
        self.listener_task.abort();
    }
}

async fn wait_until_disabled(mut enabled: watch::Receiver<bool>) {
    loop {
        if !*enabled.borrow_and_update() {
            return;
        }
        if enabled.changed().await.is_err() {
            return;
        }
    }
}

fn test_database_url() -> String {
    dotenvy::dotenv().ok();
    env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        panic!("TEST_DATABASE_URL must point to a PostgreSQL database for integration tests")
    })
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
