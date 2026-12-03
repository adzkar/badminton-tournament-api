use badminton_tournament_api::{
    build_app,
    config::{AppConfig, AppEnv},
    infrastructure::redis_rate_limiter::RedisRateLimiter,
};
use std::net::SocketAddr;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = AppConfig::from_env()?;
    init_tracing(config.app_env);
    let database_target = config.redacted_database_url();

    let db = sea_orm::Database::connect(&config.database_url)
        .await
        .map_err(|e| {
            tracing::error!(
                database_target = %database_target,
                error = %e,
                "failed to connect to database"
            );
            e
        })?;

    db.ping().await.map_err(|e| {
        tracing::error!(error = %e, "database ping failed");
        e
    })?;
    tracing::info!("database connection established successfully");

    let bind_address = format!("{}:{}", config.host, config.port);
    let rate_limiter = RedisRateLimiter::connect(&config.rate_limit, &config.jwt_secret).await?;
    let app = build_app(db, config, rate_limiter);

    tracing::info!(
        bind_address = %bind_address,
        "badminton tournament api listening"
    );
    let listener = tokio::net::TcpListener::bind(&bind_address).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}

fn init_tracing(app_env: AppEnv) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("badminton_tournament_api=info,tower_http=info"));

    if app_env.is_production() {
        tracing_subscriber::fmt()
            .json()
            .with_env_filter(filter)
            .init();
    } else {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }
}
