use std::time::Duration;

use axum::http::{
    HeaderMap, StatusCode,
    header::{ACCEPT, AUTHORIZATION, ORIGIN, REFERER},
};
use reqwest::Url;
use serde::{Deserialize, Serialize};

const POS_SEARCH_SELL_URL: &str = "https://apis-pos.hacom.vn/api-pos/api/v1/TblItem/search-sell";
const POS_INV_ID: &str = "2782";
const POS_ORIGIN: &str = "https://pos.hacom.vn";
const POS_REFERER: &str = "https://pos.hacom.vn/";
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_UPSTREAM_MESSAGE_CHARS: usize = 160;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PosSellRow {
    product_code: Option<String>,
    product_name: Option<String>,
    unit: Option<String>,
    ware_house_code: Option<String>,
    #[serde(alias = "wareHouse")]
    warehouse: Option<String>,
    tons: Option<f64>,
    price: Option<f64>,
    web_price: Option<f64>,
    warranty: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PosSellResponse {
    success: Option<bool>,
    http_status_code: Option<u16>,
    data: Option<Vec<PosSellRow>>,
    message: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InventoryItem {
    pub sku: String,
    pub product_name: String,
    pub unit: String,
    pub price: u64,
    pub warranty: Option<String>,
    pub on_hand: f64,
    pub warehouse_code: Option<String>,
    pub warehouse_name: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct InventoryLookup {
    pub sku: String,
    pub item: Option<InventoryItem>,
}

/// Reads HACOM_POS_TOKEN from the process environment, falling back to `.env`.
pub fn pos_token_from_env() -> Option<String> {
    let from_env = std::env::var("HACOM_POS_TOKEN")
        .ok()
        .and_then(|value| normalize_token(&value));
    from_env.or_else(|| {
        std::fs::read_to_string(".env")
            .ok()
            .and_then(|contents| dotenv_value(&contents, "HACOM_POS_TOKEN"))
    })
}

fn dotenv_value(contents: &str, key: &str) -> Option<String> {
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line
            .strip_prefix("export ")
            .map(str::trim_start)
            .unwrap_or(line);
        let Some((name, raw)) = line.split_once('=') else {
            continue;
        };
        if name.trim() != key {
            continue;
        }
        let value = raw.trim();
        let value = if value.len() >= 2
            && ((value.starts_with('"') && value.ends_with('"'))
                || (value.starts_with('\'') && value.ends_with('\'')))
        {
            &value[1..value.len() - 1]
        } else {
            value
        };
        if let Some(value) = normalize_token(value) {
            return Some(value);
        }
    }
    None
}

fn normalize_token(raw: &str) -> Option<String> {
    let value = raw.trim();
    let value = match value.split_once(' ') {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("bearer") => rest.trim(),
        _ => value,
    };
    (!value.is_empty()).then(|| value.to_string())
}

fn token_from_header(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(AUTHORIZATION)?.to_str().ok()?.trim();
    let (scheme, value) = raw.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    normalize_token(value)
}

fn resolve_token(headers: &HeaderMap, env_token: Option<&str>) -> Result<String, String> {
    token_from_header(headers)
        .or_else(|| env_token.and_then(normalize_token))
        .ok_or_else(|| {
            "missing HACOM POS token; set HACOM_POS_TOKEN in .env or pass an Authorization: Bearer header"
                .to_string()
        })
}

fn normalize_sku(raw: &str) -> Result<String, String> {
    let sku = raw.trim();
    if sku.is_empty() {
        return Err("sku is required".to_string());
    }
    if sku.len() > 64
        || !sku.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        })
    {
        return Err(
            "sku may only contain letters, digits, '-', '_' or '.' up to 64 characters".to_string(),
        );
    }
    Ok(sku.to_ascii_uppercase())
}

fn upstream_message(message: &str) -> String {
    let cleaned = message
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_UPSTREAM_MESSAGE_CHARS)
        .collect::<String>();
    if cleaned.is_empty() {
        "HACOM POS reported a failed request".to_string()
    } else {
        format!("HACOM POS reported a failed request: {cleaned}")
    }
}

async fn fetch_search(
    client: &reqwest::Client,
    api_url: &str,
    token: &str,
    sku: &str,
) -> Result<Vec<PosSellRow>, String> {
    let mut url = Url::parse(api_url).map_err(|_| "invalid inventory API URL".to_string())?;
    url.query_pairs_mut()
        .append_pair("inv", POS_INV_ID)
        .append_pair("key", sku);
    let response = client
        .get(url)
        .bearer_auth(token)
        .header(ACCEPT, "application/json, text/plain, */*")
        .header(ORIGIN, POS_ORIGIN)
        .header(REFERER, POS_REFERER)
        .send()
        .await
        .map_err(|error| {
            if error.is_timeout() {
                "HACOM POS timed out".to_string()
            } else {
                "could not reach HACOM POS".to_string()
            }
        })?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("HACOM POS answered HTTP {}", status.as_u16()));
    }
    let body = response
        .text()
        .await
        .map_err(|_| "could not read the HACOM POS response".to_string())?;
    let parsed: PosSellResponse = serde_json::from_str(&body)
        .map_err(|_| "HACOM POS returned an unexpected response".to_string())?;
    if parsed.success == Some(false) || matches!(parsed.http_status_code, Some(code) if code != 200)
    {
        return Err(parsed
            .message
            .as_deref()
            .map(upstream_message)
            .unwrap_or_else(|| "HACOM POS reported a failed request".to_string()));
    }
    Ok(parsed.data.unwrap_or_default())
}

fn build_item(row: PosSellRow, sku: &str) -> InventoryItem {
    let price = row
        .price
        .filter(|price| *price > 0.0)
        .or(row.web_price.filter(|price| *price > 0.0))
        .unwrap_or(0.0)
        .round()
        .max(0.0) as u64;
    let warranty = row
        .warranty
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    InventoryItem {
        sku: row
            .product_code
            .as_deref()
            .map(str::trim)
            .filter(|code| !code.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| sku.to_string()),
        product_name: row.product_name.unwrap_or_default().trim().to_string(),
        unit: row.unit.unwrap_or_default().trim().to_string(),
        price,
        warranty,
        on_hand: row.tons.unwrap_or(0.0).max(0.0),
        warehouse_code: row
            .ware_house_code
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        warehouse_name: row
            .warehouse
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
    }
}

fn item_from_rows(rows: Vec<PosSellRow>, sku: &str) -> Option<InventoryItem> {
    rows.into_iter()
        .find(|row| {
            row.product_code
                .as_deref()
                .map(str::trim)
                .is_some_and(|code| code.eq_ignore_ascii_case(sku))
        })
        .map(|row| build_item(row, sku))
}

fn bad_request(message: String) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, message)
}

fn upstream(message: String) -> (StatusCode, String) {
    (StatusCode::BAD_GATEWAY, message)
}

pub async fn lookup_inventory(
    headers: &HeaderMap,
    raw_sku: &str,
    env_token: Option<&str>,
) -> Result<InventoryLookup, (StatusCode, String)> {
    lookup_inventory_from(POS_SEARCH_SELL_URL, headers, raw_sku, env_token).await
}

async fn lookup_inventory_from(
    api_url: &str,
    headers: &HeaderMap,
    raw_sku: &str,
    env_token: Option<&str>,
) -> Result<InventoryLookup, (StatusCode, String)> {
    let sku = normalize_sku(raw_sku).map_err(bad_request)?;
    let token = resolve_token(headers, env_token).map_err(bad_request)?;
    let client = reqwest::Client::builder()
        .timeout(FETCH_TIMEOUT)
        .build()
        .map_err(|_| upstream("cannot build the HACOM POS client".to_string()))?;
    let rows = fetch_search(&client, api_url, &token, &sku)
        .await
        .map_err(upstream)?;
    Ok(InventoryLookup {
        item: item_from_rows(rows, &sku),
        sku,
    })
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex},
    };

    use axum::{
        Json, Router,
        extract::{Query, State},
        http::{HeaderMap, StatusCode},
        routing::get,
    };
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn dotenv_value_handles_quotes_comments_and_export() {
        let contents = r#"
            # HACOM_POS_TOKEN=ignored
            OTHER=1
            export HACOM_POS_TOKEN="quoted-token"
        "#;
        assert_eq!(
            dotenv_value(contents, "HACOM_POS_TOKEN").as_deref(),
            Some("quoted-token")
        );
        assert_eq!(
            dotenv_value("HACOM_POS_TOKEN=plain", "HACOM_POS_TOKEN").as_deref(),
            Some("plain")
        );
        assert_eq!(dotenv_value("HACOM_POS_TOKEN=", "HACOM_POS_TOKEN"), None);
    }

    #[test]
    fn parses_the_sample_search_sell_response_with_price_and_warranty() {
        let response: PosSellResponse = serde_json::from_value(json!({
            "success": true,
            "httpStatusCode": 200,
            "data": [{
                "id": 209934.0,
                "productCode": "CPUI0525",
                "productName": "CPU Intel Core i5-12400F (Tray)",
                "unit": "Con",
                "wareHouseCode": "K20_HB",
                "wareHouse": "KHO Gò Vấp",
                "tons": 3,
                "price": 3099000.0,
                "price1": 3049000.0,
                "webPrice": 2799000.0,
                "warranty": "36 Tháng"
            }]
        }))
        .expect("sample response should parse");
        let item =
            item_from_rows(response.data.unwrap(), "CPUI0525").expect("exact SKU should match");
        assert_eq!(item.sku, "CPUI0525");
        assert_eq!(item.product_name, "CPU Intel Core i5-12400F (Tray)");
        assert_eq!(item.unit, "Con");
        assert_eq!(item.price, 3_099_000);
        assert_eq!(item.warranty.as_deref(), Some("36 Tháng"));
        assert_eq!(item.on_hand, 3.0);
        assert_eq!(item.warehouse_code.as_deref(), Some("K20_HB"));
        assert_eq!(item.warehouse_name.as_deref(), Some("KHO Gò Vấp"));
    }

    #[test]
    fn matches_only_the_exact_product_code_and_accepts_lowercase_warehouse() {
        let rows: Vec<PosSellRow> = serde_json::from_value(json!([
            { "productCode": "CPUI0524", "productName": "Other", "warehouse": "KHO Gò Vấp" },
            { "productCode": "cpui0525", "productName": "CPU i5-12400F", "warehouse": "KHO Gò Vấp", "tons": 3, "price": 0.0, "webPrice": 2799000.0, "warranty": " 36 Tháng " }
        ]))
        .unwrap();
        let item = item_from_rows(rows.clone(), "CPUI0525").expect("case-insensitive match");
        assert_eq!(item.product_name, "CPU i5-12400F");
        assert_eq!(item.price, 2_799_000);
        assert_eq!(item.warranty.as_deref(), Some("36 Tháng"));
        assert_eq!(item.warehouse_name.as_deref(), Some("KHO Gò Vấp"));
        assert!(item_from_rows(rows, "CPUI9999").is_none());
    }

    #[test]
    fn normalize_sku_uppercases_and_validates() {
        assert_eq!(normalize_sku(" cpui0525 ").unwrap(), "CPUI0525");
        assert!(normalize_sku(" ").is_err());
        assert!(normalize_sku("bad sku").is_err());
        assert!(normalize_sku(&"A".repeat(65)).is_err());
    }

    #[test]
    fn token_resolution_uses_header_then_env() {
        let empty = HeaderMap::new();
        assert_eq!(
            resolve_token(&empty, Some("env-token")).as_deref(),
            Ok("env-token")
        );
        assert!(resolve_token(&empty, None).is_err());
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, "Bearer header-token".parse().unwrap());
        assert_eq!(
            resolve_token(&headers, Some("env-token")).as_deref(),
            Ok("header-token")
        );
    }

    #[derive(Clone)]
    struct MockState {
        calls: Arc<Mutex<Vec<HashMap<String, String>>>>,
        expected_token: String,
    }

    async fn mock_search(
        State(state): State<MockState>,
        headers: HeaderMap,
        Query(query): Query<HashMap<String, String>>,
    ) -> (StatusCode, Json<Value>) {
        let mut recorded = HashMap::new();
        for (name, value) in &headers {
            recorded.insert(
                name.as_str().to_string(),
                value.to_str().unwrap_or_default().to_string(),
            );
        }
        for (name, value) in &query {
            recorded.insert(format!("query:{name}"), value.clone());
        }
        state.calls.lock().unwrap().push(recorded);

        let authorization = headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        if authorization != format!("Bearer {}", state.expected_token) {
            return (StatusCode::UNAUTHORIZED, Json(json!({ "success": false })));
        }
        (
            StatusCode::OK,
            Json(json!({
                "success": true,
                "httpStatusCode": 200,
                "data": [{
                    "productCode": "CPUI0525",
                    "productName": "CPU Intel Core i5-12400F (Tray)",
                    "unit": "Con",
                    "wareHouseCode": "K20_HB",
                    "warehouse": "KHO Gò Vấp",
                    "tons": 3,
                    "price": 3099000.0,
                    "webPrice": 2799000.0,
                    "warranty": "36 Tháng"
                }]
            })),
        )
    }

    async fn spawn_mock(
        expected_token: &str,
    ) -> (String, Arc<Mutex<Vec<HashMap<String, String>>>>) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let state = MockState {
            calls: calls.clone(),
            expected_token: expected_token.to_string(),
        };
        let router = Router::new()
            .route("/api-pos/api/v1/TblItem/search-sell", get(mock_search))
            .with_state(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock");
        let address = listener.local_addr().expect("mock address");
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        (
            format!("http://{address}/api-pos/api/v1/TblItem/search-sell"),
            calls,
        )
    }

    #[tokio::test]
    async fn lookup_calls_search_sell_with_required_headers_and_query() {
        let (api_url, calls) = spawn_mock("secret-token").await;
        let lookup = lookup_inventory_from(
            &api_url,
            &HeaderMap::new(),
            " cpui0525 ",
            Some("secret-token"),
        )
        .await
        .expect("lookup should succeed");
        assert_eq!(lookup.sku, "CPUI0525");
        let item = lookup.item.expect("exact SKU should be found");
        assert_eq!(item.price, 3_099_000);
        assert_eq!(item.warranty.as_deref(), Some("36 Tháng"));
        assert_eq!(item.on_hand, 3.0);

        let calls = calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 1);
        assert_eq!(
            calls[0].get("authorization").map(String::as_str),
            Some("Bearer secret-token")
        );
        assert_eq!(
            calls[0].get("origin").map(String::as_str),
            Some("https://pos.hacom.vn")
        );
        assert_eq!(
            calls[0].get("referer").map(String::as_str),
            Some("https://pos.hacom.vn/")
        );
        assert_eq!(
            calls[0].get("accept").map(String::as_str),
            Some("application/json, text/plain, */*")
        );
        assert_eq!(calls[0].get("query:inv").map(String::as_str), Some("2782"));
        assert_eq!(
            calls[0].get("query:key").map(String::as_str),
            Some("CPUI0525")
        );
    }

    #[tokio::test]
    async fn lookup_errors_never_include_the_token() {
        let (api_url, _) = spawn_mock("right-token").await;
        let error = lookup_inventory_from(
            &api_url,
            &HeaderMap::new(),
            "CPUI0525",
            Some("wrong-secret-token"),
        )
        .await
        .expect_err("401 should fail");
        let (status, message) = error;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert!(message.contains("HTTP 401"));
        assert!(!message.contains("wrong-secret-token"));
    }

    #[tokio::test]
    async fn missing_token_is_rejected_before_calling_upstream() {
        let error = lookup_inventory_from(
            "http://127.0.0.1:1/unused",
            &HeaderMap::new(),
            "CPUI0525",
            None,
        )
        .await
        .expect_err("missing token should fail");
        let (status, message) = error;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(message.contains("missing HACOM POS token"));
    }
}
