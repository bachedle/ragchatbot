use axum::{Router, routing::get};

type AppError = Box<dyn std::error::Error + Send + Sync>;
type AppResult<T> = Result<T, AppError>;

struct Config {
    bind_addr: String,
    db_path: String,
}

impl Config {
    fn from_env() -> Self {
        Self {
            bind_addr: std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string()),
            db_path: std::env::var("DATABASE_PATH").unwrap_or_else(|_| "ragchatbot.db".to_string()),
        }
    }
}

async fn health() -> &'static str {
    "ok"
}

async fn index() -> &'static str {
    include_str!("../static/index.html")
}

fn app() -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/", get(index))
}

#[tokio::main]
async fn main() -> AppResult<()> {
    let config = Config::from_env();
    let _db = rusqlite::Connection::open(&config.db_path)?;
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
