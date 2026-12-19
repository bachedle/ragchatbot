mod documents;
mod find_product;
mod inventory;
mod product_link;
mod quote;

use std::{
    hash::{BuildHasher, Hasher},
    path::{Path as FsPath, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};

use documents::{SharedInsertFields, render_document_pack, render_previews_and_optional_pdfs};
use find_product::{LexicalProvider, ModelProvider, ProductMatch, find_products};
use inventory::{InventoryLookup, lookup_inventory, pos_token_from_env};
use product_link::{
    ExtractRequest, ExtractedProduct, ImportDomRequest, ParseContentRequest, extract_from_urls,
    import_dom, parse_content,
};
use quote::Quote;
use sqlx::postgres::PgPoolOptions;
use tower_http::{
    cors::{AllowOrigin, Any, CorsLayer},
    services::ServeDir,
};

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
    pos_token: Option<String>,
}

async fn health() -> &'static str {
    "ok"
}

#[derive(Deserialize)]
struct DocumentPackRequest {
    fields: SharedInsertFields,
    quote: Quote,
    include_pdf: bool,
}

#[derive(Serialize)]
struct DocumentFile {
    name: String,
    url: String,
    pdf_url: Option<String>,
}

static JOB_COUNTER: AtomicU64 = AtomicU64::new(0);

fn documents_root() -> PathBuf {
    // shortcut: job folders are never pruned, add cleanup when the deployment serves many quotes.
    std::env::temp_dir().join("ragchatbot-documents")
}

fn new_job_id() -> String {
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    hasher.write_u128(nanos);
    hasher.write_u64(JOB_COUNTER.fetch_add(1, Ordering::Relaxed));
    format!("{:016x}", hasher.finish())
}

fn file_name(path: &FsPath) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_string()
}

fn encode_segment(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

fn document_url(job: &str, file: &str) -> String {
    format!("/api/documents/{job}/{}", encode_segment(file))
}

async fn render_documents(
    Json(request): Json<DocumentPackRequest>,
) -> Result<Json<Vec<DocumentFile>>, (StatusCode, String)> {
    let job = new_job_id();
    let output_dir = documents_root().join(&job);
    let template_dir = PathBuf::from("sample/templates");
    request
        .quote
        .validate()
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let mut fields = request.fields;
    fields.extend(request.quote.insert_fields());
    let lines = request.quote.to_dong_bao_gia();
    let originals = render_document_pack(&template_dir, &output_dir, &fields, &lines)
        .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
    // PDF previews are optional; keep the originals when LibreOffice is missing or fails.
    let rendered =
        match render_previews_and_optional_pdfs(&originals, &output_dir, request.include_pdf) {
            Ok(rendered) => rendered,
            Err(error) => {
                eprintln!("PDF previews skipped: {error}");
                originals
                    .into_iter()
                    .map(|original| (original, None))
                    .collect()
            }
        };
    Ok(Json(
        rendered
            .into_iter()
            .map(|(original, pdf)| {
                let name = file_name(&original);
                DocumentFile {
                    url: document_url(&job, &name),
                    pdf_url: pdf.map(|path| document_url(&job, &file_name(&path))),
                    name,
                }
            })
            .collect(),
    ))
}

fn resolve_document(job: &str, file: &str) -> Result<PathBuf, String> {
    if job.len() != 16 || !job.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("invalid job id".to_string());
    }
    if file.is_empty()
        || file.starts_with('.')
        || file.contains(['/', '\\', '\0'])
        || file.chars().any(char::is_control)
    {
        return Err("invalid file name".to_string());
    }
    let job_dir = documents_root()
        .join(job)
        .canonicalize()
        .map_err(|_| "job not found".to_string())?;
    for candidate in [job_dir.join(file), job_dir.join("pdf").join(file)] {
        if let Ok(canonical) = candidate.canonicalize()
            && canonical.starts_with(&job_dir)
            && canonical.is_file()
        {
            return Ok(canonical);
        }
    }
    Err("document not found".to_string())
}

async fn get_document(
    Path((job, file)): Path<(String, String)>,
) -> Result<Response, (StatusCode, String)> {
    let not_found = |message: String| (StatusCode::NOT_FOUND, message);
    let path = resolve_document(&job, &file).map_err(not_found)?;
    let bytes = std::fs::read(&path).map_err(|_| not_found("document not found".to_string()))?;
    let content_type = match path.extension().and_then(|extension| extension.to_str()) {
        Some("pdf") => "application/pdf",
        Some("xlsx") => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        Some("docx") => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        _ => "application/octet-stream",
    };
    let sanitized = file
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect::<String>();
    let disposition = if content_type == "application/pdf" {
        format!("inline; filename=\"{sanitized}\"")
    } else {
        format!("attachment; filename=\"{sanitized}\"")
    };
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&disposition).map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "invalid file name".to_string(),
            )
        })?,
    );
    Ok((StatusCode::OK, headers, bytes).into_response())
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

async fn extract_products(
    Json(request): Json<ExtractRequest>,
) -> Result<Json<Vec<ExtractedProduct>>, String> {
    extract_from_urls(request).await.map(Json)
}

async fn parse_pasted_content(
    Json(request): Json<ParseContentRequest>,
) -> Result<Json<ExtractedProduct>, String> {
    parse_content(request).map(Json)
}

async fn import_tab(
    Json(request): Json<ImportDomRequest>,
) -> Result<Json<ExtractedProduct>, String> {
    import_dom(request).map(Json)
}

#[derive(Deserialize)]
struct InventoryLookupQuery {
    sku: String,
}

async fn lookup_inventory_sku(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<InventoryLookupQuery>,
) -> Result<Json<InventoryLookup>, (StatusCode, String)> {
    lookup_inventory(&headers, &query.sku, state.pos_token.as_deref())
        .await
        .map(Json)
}

// Only the deployed frontend (FRONTEND_ORIGIN), local dev and the browser
// extension may call the API from a browser.
fn origin_allowed(origin: &str, frontend_origin: Option<&str>) -> bool {
    origin.starts_with("chrome-extension://")
        || origin.starts_with("http://localhost:")
        || origin.starts_with("http://127.0.0.1:")
        || frontend_origin == Some(origin)
}

fn app_cors() -> CorsLayer {
    let frontend_origin = std::env::var("FRONTEND_ORIGIN").ok();
    CorsLayer::new()
        .allow_methods([Method::GET, Method::POST])
        .allow_headers(Any)
        .allow_origin(AllowOrigin::predicate(move |origin, _| {
            origin_allowed(
                origin.to_str().unwrap_or_default(),
                frontend_origin.as_deref(),
            )
        }))
}

fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/documents", post(render_documents))
        .route("/api/documents/{job}/{file}", get(get_document))
        .route("/api/find_product", post(search_products))
        .route("/api/products/extract-from-urls", post(extract_products))
        .route("/api/products/parse-content", post(parse_pasted_content))
        .route("/api/inventory/lookup", get(lookup_inventory_sku))
        .route("/api/products/import-dom", post(import_tab))
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(app_cors())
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
    axum::serve(
        listener,
        app(AppState {
            provider,
            pos_token: pos_token_from_env(),
        }),
    )
    .await?;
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
            pos_token: None,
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

    #[tokio::test]
    async fn inventory_lookup_without_token_is_rejected() {
        let state = AppState {
            provider: Arc::new(LexicalProvider),
            pos_token: None,
        };
        let Err((status, message)) = lookup_inventory_sku(
            State(state),
            HeaderMap::new(),
            Query(InventoryLookupQuery {
                sku: "CPUI0525".into(),
            }),
        )
        .await
        else {
            panic!("missing token should be rejected");
        };
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(message.contains("missing HACOM POS token"));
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

    #[test]
    fn cors_allows_local_dev_extension_and_configured_frontend_only() {
        assert!(origin_allowed("http://localhost:5173", None));
        assert!(origin_allowed("chrome-extension://abc", None));
        assert!(origin_allowed(
            "https://quote.vercel.app",
            Some("https://quote.vercel.app")
        ));
        assert!(!origin_allowed(
            "https://evil.vercel.app",
            Some("https://quote.vercel.app")
        ));
        assert!(!origin_allowed("https://quote.vercel.app", None));
    }

    fn test_fields() -> SharedInsertFields {
        [
            ("TONGGIA_TEXT", "Mười bốn triệu bốn trăm nghìn đồng"),
            ("NAM", "2026"),
            ("NGAYTAO", "1209"),
            ("TENCONGTY_KHACH", "congtykhach"),
            ("TENNV_NV", "Trần Thị B"),
            ("SDT_NV", "0912345678"),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
    }

    fn test_quote() -> Quote {
        Quote {
            customer: quote::Customer {
                company_name: "CÔNG TY KIỂM TRA".into(),
                address: "123 Đường Kiểm Tra".into(),
                tax_id: "0123456789".into(),
                representative: "Nguyễn Văn A".into(),
                position: "Giám đốc".into(),
                delivery_address: Some("456 Đường Giao".into()),
                receiver: None,
                receiver_phone: None,
            },
            lines: vec![quote::QuoteLine {
                product_name: "Microsoft 365 Business Basic".into(),
                sku: Some("SOOF0090".into()),
                quantity: 2,
                unit_price: 8_000_000,
                discount_percent: Some(10),
                warranty: Some("12 tháng".into()),
            }],
        }
    }

    #[tokio::test]
    async fn documents_render_into_a_job_folder_and_are_served() {
        let template = PathBuf::from("sample/templates/BG.xlsx");
        let template_before = std::fs::read(&template).expect("template should read");
        let Json(files) = render_documents(Json(DocumentPackRequest {
            fields: test_fields(),
            quote: test_quote(),
            include_pdf: false,
        }))
        .await
        .expect("document pack should render");
        assert_eq!(files.len(), 4);
        assert_eq!(
            std::fs::read(&template).expect("template should read"),
            template_before
        );
        let job = files[0]
            .url
            .strip_prefix("/api/documents/")
            .and_then(|rest| rest.split('/').next())
            .expect("url should carry a job id")
            .to_string();

        use std::io::Read;
        let pricequote = documents_root().join(&job).join(&files[0].name);
        let mut archive = zip::ZipArchive::new(
            std::fs::File::open(&pricequote).expect("pricequote should exist"),
        )
        .expect("pricequote should be a zip");
        let mut sheet = String::new();
        archive
            .by_name("xl/worksheets/sheet1.xml")
            .expect("pricequote should have a sheet")
            .read_to_string(&mut sheet)
            .expect("sheet should read");
        // 2 x 8.000.000 less 10% = 14.400.000, from the typed Quote.
        assert!(sheet.contains("14400000"), "sheet total missing");
        assert!(sheet.contains("Trần Thị B"), "seller name missing");

        for file in &files {
            assert!(file.url.is_ascii());
            assert!(!file.url.contains(' '));
            assert!(file.url.ends_with(&encode_segment(&file.name)));
            assert!(file.pdf_url.is_none());
            let response = get_document(Path((job.clone(), file.name.clone())))
                .await
                .expect("document should be served");
            assert_eq!(response.status(), StatusCode::OK);
            let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("body should read");
            assert!(!body.is_empty());
        }

        let pdf_dir = documents_root().join(&job).join("pdf");
        std::fs::create_dir_all(&pdf_dir).expect("pdf dir");
        std::fs::write(pdf_dir.join("preview.pdf"), b"%PDF-1.4").expect("pdf file");
        let response = get_document(Path((job.clone(), "preview.pdf".to_string())))
            .await
            .expect("pdf should be served");
        assert_eq!(response.status(), StatusCode::OK);

        std::fs::remove_dir_all(documents_root().join(&job)).expect("cleanup");
    }

    #[tokio::test]
    async fn document_errors_return_a_non_success_status() {
        let mut fields = test_fields();
        fields.insert("NGAYTAO".into(), "12-9".into());
        let Err((status, message)) = render_documents(Json(DocumentPackRequest {
            fields,
            quote: test_quote(),
            include_pdf: false,
        }))
        .await
        else {
            panic!("invalid NGAYTAO should fail");
        };
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(message.contains("DDMM"));
    }

    #[tokio::test]
    async fn document_route_rejects_path_traversal() {
        let job = new_job_id();
        let job_dir = documents_root().join(&job);
        std::fs::create_dir_all(&job_dir).expect("job dir");
        std::fs::write(job_dir.join("ok.docx"), b"ok").expect("file");
        assert!(
            get_document(Path((job.clone(), "ok.docx".to_string())))
                .await
                .is_ok()
        );
        for file in ["..", "../Cargo.toml", ".env", "a\\b", ""] {
            assert!(
                get_document(Path((job.clone(), file.to_string())))
                    .await
                    .is_err(),
                "served {file}"
            );
        }
        assert!(
            get_document(Path(("..".to_string(), "Cargo.toml".to_string())))
                .await
                .is_err()
        );
        std::fs::remove_dir_all(&job_dir).expect("cleanup");
    }

    #[test]
    fn job_ids_are_unique_hex() {
        let first = new_job_id();
        let second = new_job_id();
        assert_ne!(first, second);
        assert_eq!(first.len(), 16);
        assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }

    #[test]
    fn app_builds_with_document_download_route() {
        let _ = app(AppState {
            provider: Arc::new(LexicalProvider),
            pos_token: None,
        });
    }
}
