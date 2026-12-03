use std::process::ExitCode;

use badminton_tournament_api::config::AppConfig;
use badminton_tournament_api::infrastructure::database::superadmin_seed::ensure_superadmin;
use sea_orm::Database;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("failed to seed superadmin: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<String, Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let email = required_env("SEED_SUPERADMIN_EMAIL")?;
    let password = required_env("SEED_SUPERADMIN_PASSWORD")?;
    let name = std::env::var("SEED_SUPERADMIN_NAME").unwrap_or_else(|_| "Super Admin".to_string());

    let config = AppConfig::from_env()?;
    let db = Database::connect(&config.database_url).await?;
    let outcome = ensure_superadmin(&db, &email, &password, &name).await?;

    Ok(format!(
        "superadmin bootstrap completed for {email}: {outcome:?}"
    ))
}

fn required_env(name: &'static str) -> Result<String, Box<dyn std::error::Error>> {
    let value = std::env::var(name).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("missing required environment variable {name}"),
        )
    })?;
    if value.trim().is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("environment variable {name} must not be empty"),
        )
        .into());
    }
    Ok(value)
}
