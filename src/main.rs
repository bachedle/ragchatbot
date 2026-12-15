mod documents;
mod find_product;

use std::{path::PathBuf, sync::Arc};

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};

use documents::{
    DONG_BAO_GIA, SharedInsertFields, render_document_pack, render_previews_and_optional_pdfs,
};
use find_product::{LexicalProvider, ModelProvider, ProductMatch, find_products};
use sqlx::postgres::PgPoolOptions;
use tower_http::services::ServeDir;

type AppError = Box<dyn std::error::Error + Send + Sync>;
type AppResult<T> = Result<T, AppError>;

struct Config {
    bind_addr: String,
    database_url: String,
    model_provider: String,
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
            model_provider: std::env::var("MODEL_PROVIDER")
                .unwrap_or_else(|_| "lexical".to_string()),
        })
    }
}

#[derive(Clone)]
struct AppState {
    provider: Arc<dyn ModelProvider>,
}

async fn health() -> &'static str {
    "ok"
}

#[derive(Deserialize)]
struct DocumentPackRequest {
    fields: SharedInsertFields,
    lines: Vec<DONG_BAO_GIA>,
    include_pdf: bool,
}

#[derive(Serialize)]
struct DocumentFile {
    original: PathBuf,
    pdf: Option<PathBuf>,
}

async fn render_documents(
    Json(request): Json<DocumentPackRequest>,
) -> Result<Json<Vec<DocumentFile>>, String> {
    let output_dir = std::env::temp_dir().join("ragchatbot-documents");
    let template_dir = PathBuf::from("sample/templates");
    let originals =
        render_document_pack(&template_dir, &output_dir, &request.fields, &request.lines)
            .map_err(|error| error.to_string())?;
    let rendered = render_previews_and_optional_pdfs(&originals, &output_dir, request.include_pdf)
        .map_err(|error| error.to_string())?;
    Ok(Json(
        rendered
            .into_iter()
            .map(|(original, pdf)| DocumentFile { original, pdf })
            .collect(),
    ))
}

#[derive(Deserialize)]
struct FindProductRequest {
    query: String,
}

async fn search_products(
    State(state): State<AppState>,
    Json(request): Json<FindProductRequest>,
) -> Result<Json<Vec<ProductMatch>>, String> {
    find_products(&request.query, state.provider.as_ref())
        .map(Json)
        .map_err(|error| error.to_string())
}

fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/documents", post(render_documents))
        .route("/api/find_product", post(search_products))
        .with_state(state)
        .fallback_service(ServeDir::new("frontend/dist"))
}

fn provider_from_name(name: &str) -> AppResult<Arc<dyn ModelProvider>> {
    match name {
        "lexical" => Ok(Arc::new(LexicalProvider)),
        "jev" => Err(
            "MODEL_PROVIDER=jev needs a TypeSafe API key with prepaid credit; use MODEL_PROVIDER=lexical for the free path"
                .into(),
        ),
        other => Err(format!("unknown MODEL_PROVIDER {other}").into()),
    }
}

#[tokio::main]
async fn main() -> AppResult<()> {
    let config = Config::from_env()?;
    let provider = provider_from_name(&config.model_provider)?;
    let _db = PgPoolOptions::new().connect(&config.database_url).await?;
    let listener = tokio::net::TcpListener::bind(&config.bind_addr).await?;
    axum::serve(listener, app(AppState { provider })).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn health_returns_ok() {
        assert_eq!(health().await, "ok");
    }

    #[tokio::test]
    async fn find_product_route_honors_vietnamese_query() {
        let state = AppState {
            provider: Arc::new(LexicalProvider),
        };
        let Json(matches) = search_products(
            State(state),
            Json(FindProductRequest {
                query: "tôi cần văn phòng cho sinh viên".into(),
            }),
        )
        .await
        .expect("lexical provider should answer");
        assert!(!matches.is_empty());
        assert!(matches.len() <= 3);
        assert!(matches.iter().all(|entry| !entry.product_name.is_empty()));
    }

    #[test]
    fn provider_selection_keeps_lexical_free_and_jev_fail_fast() {
        assert!(provider_from_name("lexical").is_ok());
        let Err(error) = provider_from_name("jev") else {
            panic!("jev without a paid key should fail fast");
        };
        assert!(error.to_string().contains("prepaid credit"));
        assert!(provider_from_name("other").is_err());
    }
}
