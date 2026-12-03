use badminton_tournament_api::{build_app, config::AppConfig};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let config = AppConfig::from_env()?;
    let database_target = config.redacted_database_url();

    let db = sea_orm::Database::connect(&config.database_url)
        .await
        .map_err(|e| {
            tracing::error!(
                "❌ Failed to connect to database at {}: {}",
                database_target,
                e
            );
            e
        })?;

    db.ping().await.map_err(|e| {
        tracing::error!("❌ Database ping failed: {}", e);
        e
    })?;
    tracing::info!("✅ Database connection established successfully");

    let app = build_app(db, config.jwt_secret.clone());

    let bind_address = format!("{}:{}", config.host, config.port);
    tracing::info!("🚀 Badminton Tournament API listening on {}", bind_address);
    let listener = tokio::net::TcpListener::bind(&bind_address).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
