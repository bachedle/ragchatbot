use axum::{Router, routing::get};
use sqlx::postgres::PgPoolOptions;
use tower_http::services::ServeDir;

type AppError = Box<dyn std::error::Error + Send + Sync>;
type AppResult<T> = Result<T, AppError>;

struct Config {
    bind_addr: String,
    database_url: String,
}

impl Config {
    fn from_env() -> AppResult<Self> {
        Ok(Self {
            bind_addr: match std::env::var("BIND_ADDR") {
                Ok(value) => value,
                Err(std::env::VarError::NotPresent) => "127.0.0.1:8080".to_string(),
                Err(error) => return Err(error.into()),
            },
            database_url: std::env::var("DATABASE_URL")?,
        })
    }
}

async fn health() -> &'static str {
    "ok"
}

fn app() -> Router {
    Router::new()
        .route("/health", get(health))
        .fallback_service(ServeDir::new("frontend/dist"))
}

#[tokio::main]
async fn main() -> AppResult<()> {
    let config = Config::from_env()?;
    let _db = PgPoolOptions::new().connect(&config.database_url).await?;
    let listener = tokio::net::TcpListener::bind(&config.bind_addr).await?;
    axum::serve(listener, app()).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn health_returns_ok() {
        assert_eq!(health().await, "ok");
    }
}
