use std::{
    collections::BTreeMap,
    net::IpAddr,
    sync::{LazyLock, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use regex::{Captures, Regex};
use reqwest::Url;
use serde::{Deserialize, Serialize};

const MAX_ENTRIES: usize = 20;
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);
const FETCH_CONCURRENCY: usize = 4;
const MAX_REDIRECTS: usize = 5;
const MAX_MESSAGE_CHARS: usize = 160;

static CATALOG_NAMES: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct Entry {
        sku: String,
        product_name: String,
    }
    serde_json::from_str::<Vec<Entry>>(include_str!("../data/products.json"))
        .map(|entries| {
            entries
                .into_iter()
                .map(|entry| (entry.sku.to_lowercase(), entry.product_name))
                .collect()
        })
        .unwrap_or_default()
});

fn catalog_name_for_sku(sku: &str) -> Option<String> {
    CATALOG_NAMES.get(&sku.to_lowercase()).cloned()
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExtractRequest {
    pub urls: Vec<String>,
    #[serde(default)]
    pub force_refresh: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ParseContentRequest {
    pub url: Option<String>,
    pub content: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ImportDomRequest {
    pub url: Option<String>,
    pub html: String,
    pub title: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    Http,
    PastedHtml,
    PastedText,
    Extension,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractStatus {
    Ok,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct ExtractedProduct {
    pub url: Option<String>,
    pub status: ExtractStatus,
    pub http_status: Option<u16>,
    pub needs_manual_or_paste: bool,
    pub source_type: SourceType,
    pub sku: Option<String>,
    pub product_name: String,
    pub price_vnd: Option<u64>,
    pub warranty: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedProduct {
    pub sku: Option<String>,
    pub product_name: String,
    pub price_vnd: Option<u64>,
    pub warranty: String,
}

#[derive(Clone, Debug)]
struct FetchFailure {
    http_status: Option<u16>,
    message: String,
}

#[derive(Clone, Debug)]
struct CachedProduct {
    sku: Option<String>,
    product_name: String,
    price_vnd: Option<u64>,
    warranty: String,
    source_type: SourceType,
    fetched_at: u64,
}

static CACHE: LazyLock<Mutex<BTreeMap<String, CachedProduct>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

fn cache() -> std::sync::MutexGuard<'static, BTreeMap<String, CachedProduct>> {
    CACHE.lock().unwrap_or_else(|poison| poison.into_inner())
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}

pub fn normalized_url(raw: &str) -> String {
    match Url::parse(raw) {
        Ok(url) => {
            let port = url
                .port()
                .map(|port| format!(":{port}"))
                .unwrap_or_default();
            format!(
                "{}://{}{}{}",
                url.scheme(),
                url.host_str().unwrap_or("").to_lowercase(),
                port,
                url.path().trim_end_matches('/')
            )
        }
        Err(_) => raw.trim().to_lowercase(),
    }
}

pub fn sku_from_url(raw: &str) -> Option<String> {
    let url = Url::parse(raw).ok()?;
    let segment = url.path_segments()?.rfind(|segment| !segment.is_empty())?;
    let candidate = segment.rsplit('-').next()?.trim().to_lowercase();
    let valid = (3..=32).contains(&candidate.len())
        && candidate
            .chars()
            .all(|character| character.is_ascii_alphanumeric());
    valid.then_some(candidate)
}

pub async fn extract_from_urls(request: ExtractRequest) -> Result<Vec<ExtractedProduct>, String> {
    if request.urls.is_empty() {
        return Err("paste at least one product link".into());
    }
    if request.urls.len() > MAX_ENTRIES {
        return Err(format!("at most {MAX_ENTRIES} links per batch"));
    }
    let mut results = Vec::with_capacity(request.urls.len());
    for chunk in request.urls.chunks(FETCH_CONCURRENCY) {
        let handles = chunk
            .iter()
            .map(|url| {
                let url = url.clone();
                let force_refresh = request.force_refresh;
                tokio::spawn(async move { extract_one(&url, force_refresh).await })
            })
            .collect::<Vec<_>>();
        for (url, handle) in chunk.iter().zip(handles) {
            results.push(match handle.await {
                Ok(row) => row,
                Err(_) => failed_row(
                    Some(url.clone()),
                    FetchFailure {
                        http_status: None,
                        message: "the link reader failed".into(),
                    },
                ),
            });
        }
    }
    Ok(results)
}

async fn extract_one(url: &str, force_refresh: bool) -> ExtractedProduct {
    let key = normalized_url(url);
    let url_sku = sku_from_url(url);
    let cached = if force_refresh {
        None
    } else {
        cache().get(&key).cloned()
    };
    if let Some(cached) = cached {
        let age = now_seconds().saturating_sub(cached.fetched_at);
        return ExtractedProduct {
            url: Some(url.to_string()),
            status: ExtractStatus::Ok,
            http_status: None,
            needs_manual_or_paste: false,
            source_type: cached.source_type,
            sku: cached.sku.or(url_sku),
            product_name: cached.product_name,
            price_vnd: cached.price_vnd,
            warranty: cached.warranty,
            message: format!("from cache ({age}s old)"),
        };
    }
    match fetch_product_page(url).await {
        Ok(page) => {
            let parsed = parse_html_product(&page, None);
            let row = ok_row(
                Some(url.to_string()),
                SourceType::Http,
                parsed,
                url_sku,
                "read from the product page",
            );
            store(&key, &row);
            row
        }
        Err(failure) => failed_row(Some(url.to_string()), failure),
    }
}

pub fn parse_content(request: ParseContentRequest) -> Result<ExtractedProduct, String> {
    if request.content.trim().is_empty() {
        return Err("content is required".into());
    }
    let url_sku = request.url.as_deref().and_then(sku_from_url);
    let (source_type, parsed) = if HTML_TAG.is_match(&request.content) {
        (
            SourceType::PastedHtml,
            parse_html_product(&request.content, None),
        )
    } else {
        (SourceType::PastedText, parse_text_product(&request.content))
    };
    let row = ok_row(
        request.url.clone(),
        source_type,
        parsed,
        url_sku,
        "read from pasted content",
    );
    if let Some(url) = request.url.as_deref() {
        store(&normalized_url(url), &row);
    }
    Ok(row)
}

pub fn import_dom(request: ImportDomRequest) -> Result<ExtractedProduct, String> {
    if request.html.trim().is_empty() {
        return Err("html is required".into());
    }
    let url_sku = request.url.as_deref().and_then(sku_from_url);
    let parsed = parse_html_product(&request.html, request.title.as_deref());
    let row = ok_row(
        request.url.clone(),
        SourceType::Extension,
        parsed,
        url_sku,
        "read from the browser tab",
    );
    if let Some(url) = request.url.as_deref() {
        store(&normalized_url(url), &row);
    }
    Ok(row)
}

fn store(key: &str, row: &ExtractedProduct) {
    let mut entries = cache();
    if !entries.contains_key(key)
        && entries.len() >= MAX_ENTRIES
        && let Some(oldest) = entries
            .iter()
            .min_by_key(|(_, entry)| entry.fetched_at)
            .map(|(key, _)| key.clone())
    {
        entries.remove(&oldest);
    }
    entries.insert(
        key.to_string(),
        CachedProduct {
            sku: row.sku.clone(),
            product_name: row.product_name.clone(),
            price_vnd: row.price_vnd,
            warranty: row.warranty.clone(),
            source_type: row.source_type,
            fetched_at: now_seconds(),
        },
    );
}

fn ok_row(
    url: Option<String>,
    source_type: SourceType,
    parsed: ParsedProduct,
    url_sku: Option<String>,
    message: &str,
) -> ExtractedProduct {
    ExtractedProduct {
        url,
        status: ExtractStatus::Ok,
        http_status: None,
        needs_manual_or_paste: false,
        source_type,
        sku: parsed.sku.or(url_sku),
        product_name: parsed.product_name,
        price_vnd: parsed.price_vnd,
        warranty: parsed.warranty,
        message: message.to_string(),
    }
}

fn failed_row(url: Option<String>, failure: FetchFailure) -> ExtractedProduct {
    let url_sku = url.as_deref().and_then(sku_from_url);
    let catalog_name = url_sku.as_deref().and_then(catalog_name_for_sku);
    let message = match &catalog_name {
        Some(_) => format!(
            "{}; name filled from the local catalog, paste the page for price and warranty",
            failure.message
        ),
        None => failure.message,
    };
    ExtractedProduct {
        url,
        status: ExtractStatus::Failed,
        http_status: failure.http_status,
        needs_manual_or_paste: true,
        source_type: SourceType::Manual,
        sku: catalog_name.as_ref().and(url_sku),
        product_name: catalog_name.unwrap_or_default(),
        price_vnd: None,
        warranty: String::new(),
        message: message.chars().take(MAX_MESSAGE_CHARS).collect(),
    }
}

async fn fetch_product_page(url: &str) -> Result<String, FetchFailure> {
    let fail = |http_status: Option<u16>, message: String| FetchFailure {
        http_status,
        message,
    };
    let mut current = Url::parse(url).map_err(|_| fail(None, "invalid product link".into()))?;
    for hop in 0..=MAX_REDIRECTS {
        if !matches!(current.scheme(), "http" | "https") {
            return Err(fail(None, "only http and https links are supported".into()));
        }
        if !current.username().is_empty() || current.password().is_some() {
            return Err(fail(
                None,
                "links with credentials are not supported".into(),
            ));
        }
        let host = current
            .host_str()
            .ok_or_else(|| fail(None, "product link needs a host".into()))?
            .to_string();
        let port = current
            .port_or_known_default()
            .ok_or_else(|| fail(None, "product link needs a port".into()))?;
        let addresses = tokio::net::lookup_host((host.as_str(), port))
            .await
            .map_err(|_| fail(None, format!("cannot resolve {host}")))?
            .collect::<Vec<_>>();
        if addresses.is_empty() {
            return Err(fail(None, format!("cannot resolve {host}")));
        }
        if let Some(address) = addresses
            .iter()
            .find(|address| is_blocked_address(address.ip()))
        {
            return Err(fail(
                None,
                format!("link points to a blocked address {}", address.ip()),
            ));
        }
        let pinned = addresses[0];
        let client = reqwest::Client::builder()
            .timeout(FETCH_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .resolve(&host, pinned)
            .build()
            .map_err(|_| fail(None, "cannot build the http client".into()))?;
        let mut response = client
            .get(current.clone())
            .header(
                reqwest::header::USER_AGENT,
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36",
            )
            .header(
                reqwest::header::ACCEPT,
                "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.8",
            )
            .header(reqwest::header::ACCEPT_LANGUAGE, "vi-VN,vi;q=0.9,en;q=0.8")
            .send()
            .await
            .map_err(|error| {
                let timed_out = error.is_timeout();
                fail(
                    None,
                    if timed_out {
                        "the site timed out".to_string()
                    } else {
                        format!("fetch failed: {error}")
                    },
                )
            })?;
        let status = response.status();
        if status.is_redirection() {
            if hop == MAX_REDIRECTS {
                return Err(fail(
                    Some(status.as_u16()),
                    format!("more than {MAX_REDIRECTS} redirects; paste the final URL"),
                ));
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| {
                    fail(
                        Some(status.as_u16()),
                        "the link redirects without a location".into(),
                    )
                })?;
            current = current.join(location).map_err(|_| {
                fail(
                    Some(status.as_u16()),
                    "the redirect target is not a valid link".into(),
                )
            })?;
            continue;
        }
        if !status.is_success() {
            return Err(fail(
                Some(status.as_u16()),
                format!(
                    "the site answered HTTP {}; paste the page content instead",
                    status.as_u16()
                ),
            ));
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(content_type.starts_with("text/html")
            || content_type.starts_with("application/xhtml")
            || content_type.starts_with("text/plain"))
        {
            return Err(fail(
                Some(status.as_u16()),
                format!("unsupported content type {content_type}"),
            ));
        }
        if let Some(length) = response.content_length()
            && length > MAX_BODY_BYTES as u64
        {
            return Err(fail(Some(status.as_u16()), "page is too large".into()));
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|error| {
            fail(
                None,
                if error.is_timeout() {
                    "the site timed out".to_string()
                } else {
                    format!("read failed: {error}")
                },
            )
        })? {
            body.extend_from_slice(&chunk);
            if body.len() > MAX_BODY_BYTES {
                return Err(fail(Some(status.as_u16()), "page is too large".into()));
            }
        }
        return String::from_utf8(body)
            .map_err(|_| fail(Some(status.as_u16()), "page is not valid UTF-8".into()));
    }
    Err(fail(None, "too many redirects".into()))
}

pub fn is_blocked_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => {
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || v4.octets()[0] == 0
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_blocked_address(IpAddr::V4(v4));
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

pub fn parse_html_product(html: &str, title_hint: Option<&str>) -> ParsedProduct {
    let json = json_ld_product(html);
    let text = strip_tags(html);
    let product_name = json
        .as_ref()
        .and_then(|product| product.name.clone())
        .or_else(|| meta_content(html, "og:title"))
        .or_else(|| tag_text(html, "title"))
        .or_else(|| title_hint.map(str::to_string))
        .or_else(|| {
            text.lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .map(str::to_string)
        })
        .unwrap_or_default();
    let price_vnd = json
        .as_ref()
        .and_then(|product| product.price.as_deref())
        .and_then(parse_price)
        .or_else(|| {
            meta_content(html, "product:price:amount")
                .or_else(|| meta_content(html, "og:price:amount"))
                .or_else(|| meta_content(html, "price"))
                .and_then(|price| parse_price(&price))
        })
        .or_else(|| find_price(&text));
    ParsedProduct {
        sku: json.and_then(|product| product.sku),
        product_name,
        price_vnd,
        warranty: find_warranty(&text),
    }
}

pub fn parse_text_product(text: &str) -> ParsedProduct {
    let lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    let product_name = lines
        .iter()
        .find_map(|line| labelled_value(line, &["tên sản phẩm", "sản phẩm", "product name"]))
        .or_else(|| lines.first().map(|line| line.to_string()))
        .unwrap_or_default();
    let sku = lines
        .iter()
        .find_map(|line| labelled_value(line, &["sku", "mã sản phẩm", "model"]))
        .map(|value| value.to_lowercase())
        .filter(|value| !value.is_empty());
    ParsedProduct {
        sku,
        product_name,
        price_vnd: find_price(text),
        warranty: find_warranty(text),
    }
}

#[derive(Clone, Debug, Default)]
struct JsonProduct {
    name: Option<String>,
    sku: Option<String>,
    price: Option<String>,
}

fn json_ld_product(html: &str) -> Option<JsonProduct> {
    for script in JSON_LD.captures_iter(html) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&script[1])
            && let Some(product) = find_json_product(&value)
        {
            return Some(product);
        }
    }
    None
}

fn find_json_product(value: &serde_json::Value) -> Option<JsonProduct> {
    match value {
        serde_json::Value::Object(map) => {
            if is_product_type(map.get("@type")) {
                return Some(JsonProduct {
                    name: map.get("name").and_then(json_scalar),
                    sku: map.get("sku").and_then(json_scalar),
                    price: map
                        .get("offers")
                        .and_then(find_offer_price)
                        .or_else(|| map.get("price").and_then(json_scalar)),
                });
            }
            map.values().find_map(find_json_product)
        }
        serde_json::Value::Array(items) => items.iter().find_map(find_json_product),
        _ => None,
    }
}

fn is_product_type(value: Option<&serde_json::Value>) -> bool {
    match value {
        Some(serde_json::Value::String(name)) => name == "Product",
        Some(serde_json::Value::Array(items)) => {
            items.iter().any(|item| item.as_str() == Some("Product"))
        }
        _ => false,
    }
}

fn find_offer_price(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => map
            .get("price")
            .and_then(json_scalar)
            .or_else(|| map.get("lowPrice").and_then(json_scalar))
            .or_else(|| map.values().find_map(find_offer_price)),
        serde_json::Value::Array(items) => items.iter().find_map(find_offer_price),
        _ => None,
    }
}

fn json_scalar(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::Number(number) => Some(number.to_string()),
        serde_json::Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

fn label_text(value: &str) -> String {
    value.trim().trim_end_matches(':').trim().to_lowercase()
}

fn labelled_value(line: &str, labels: &[&str]) -> Option<String> {
    let (label, value) = line.split_once(':')?;
    let label = label_text(label);
    labels
        .iter()
        .any(|candidate| label == *candidate)
        .then(|| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn meta_content(html: &str, key: &str) -> Option<String> {
    for meta in META_TAG.find_iter(html) {
        let mut name = None;
        let mut content = None;
        for attribute in ATTRIBUTE.captures_iter(meta.as_str()) {
            match attribute[1].to_ascii_lowercase().as_str() {
                "property" | "name" | "itemprop" => name = Some(attribute[2].to_string()),
                "content" => content = Some(attribute[2].to_string()),
                _ => {}
            }
        }
        if name.as_deref() == Some(key) {
            return content;
        }
    }
    None
}

fn tag_text(html: &str, tag: &str) -> Option<String> {
    let pattern = Regex::new(&format!(r"(?is)<{tag}\b[^>]*>(.*?)</{tag}>")).ok()?;
    let inner = pattern.captures(html)?.get(1)?.as_str();
    Some(strip_tags(inner).trim().to_string()).filter(|text| !text.is_empty())
}

fn strip_tags(html: &str) -> String {
    let without_scripts = SCRIPT_STYLE.replace_all(html, " ");
    let without_blocks = BLOCK_TAG.replace_all(&without_scripts, "\n");
    let without_tags = ANY_TAG.replace_all(&without_blocks, " ");
    decode_entities(&without_tags)
}

fn decode_entities(text: &str) -> String {
    let mut output = text.to_string();
    for (from, to) in [
        ("&amp;", "&"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&#39;", "'"),
        ("&nbsp;", " "),
    ] {
        output = output.replace(from, to);
    }
    NUMERIC_ENTITY
        .replace_all(&output, |captures: &Captures| {
            let radix = if &captures[1] == "x" { 16 } else { 10 };
            u32::from_str_radix(&captures[2], radix)
                .ok()
                .and_then(char::from_u32)
                .map(String::from)
                .unwrap_or_default()
        })
        .into_owned()
}

fn find_price(text: &str) -> Option<u64> {
    for line in text.lines() {
        if PRICE_HINT.is_match(line)
            && let Some(number) = NUMBER.find(line)
        {
            return parse_price(number.as_str());
        }
    }
    None
}

fn parse_price(raw: &str) -> Option<u64> {
    // shortcut: separators are assumed to be thousands groups, no decimal VND.
    let digits = raw.chars().filter(char::is_ascii_digit).collect::<String>();
    if digits.is_empty() {
        return None;
    }
    digits.parse().ok()
}

fn find_warranty(text: &str) -> String {
    let lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    for (index, line) in lines.iter().enumerate() {
        let lower = line.to_lowercase();
        if !(lower.contains("bảo hành") || lower.contains("warranty")) {
            continue;
        }
        let value = if matches!(
            label_text(line).as_str(),
            "bảo hành" | "bảo hành sản phẩm" | "warranty" | "thời gian bảo hành"
        ) {
            lines.get(index + 1).copied().unwrap_or_default()
        } else if let Some((_, value)) = line.split_once(':') {
            value.trim()
        } else {
            line
        };
        if !value.is_empty() {
            return value.chars().take(120).collect();
        }
    }
    String::new()
}

static HTML_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<[a-z][^>]*>").unwrap());
static META_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<meta\b[^>]*>").unwrap());
static ATTRIBUTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)([a-z:-]+)\s*=\s*["']([^"']*)["']"#).unwrap());
static JSON_LD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<script[^>]+application/ld\+json[^>]*>(.*?)</script>"#).unwrap()
});
static SCRIPT_STYLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?is)<script\b[^>]*>.*?</script>|<style\b[^>]*>.*?</style>|<noscript\b[^>]*>.*?</noscript>",
    )
    .unwrap()
});
static ANY_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<[^>]+>").unwrap());
static BLOCK_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)</?(?:p|div|tr|td|th|li|br|h[1-6])\b[^>]*>").unwrap());
static NUMERIC_ENTITY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&#(x?)([0-9a-fA-F]+);").unwrap());
static PRICE_HINT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(giá|price|₫|vnđ|vnd)").unwrap());
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d[\d.,]*\d|\d").unwrap());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_sku_from_the_trailing_slug() {
        assert_eq!(
            sku_from_url(
                "https://hacom.vn/tay-cam-choi-game-khong-day-gamesir-g7pro-8k-pc-royal-2-edition-gpgs0034"
            ),
            Some("gpgs0034".into())
        );
        assert_eq!(
            sku_from_url("https://example.com/product/SOOF0105?ref=abc"),
            Some("soof0105".into())
        );
        assert_eq!(sku_from_url("https://example.com/"), None);
        assert_eq!(sku_from_url("not a url"), None);
    }

    #[test]
    fn normalizes_urls_for_the_cache_key() {
        assert_eq!(
            normalized_url("https://HACOM.vn/product/abc/?ref=1#top"),
            "https://hacom.vn/product/abc"
        );
    }

    #[test]
    fn parses_json_ld_product_with_offers_price() {
        let html = r#"
            <html><head><title>ignored</title>
            <script type="application/ld+json">
            {"@context":"https://schema.org","@type":"Product","name":"Tai nghe Gamesir G7 Pro",
             "sku":"GPGS0034","offers":{"@type":"Offer","price":"1290000","priceCurrency":"VND"}}
            </script></head><body></body></html>
        "#;
        let product = parse_html_product(html, None);
        assert_eq!(product.product_name, "Tai nghe Gamesir G7 Pro");
        assert_eq!(product.sku.as_deref(), Some("GPGS0034"));
        assert_eq!(product.price_vnd, Some(1_290_000));
    }

    #[test]
    fn parses_open_graph_metadata_when_json_ld_is_missing() {
        let html = r#"
            <html><head>
            <meta property="og:title" content="Microsoft 365 Business Basic" />
            <meta property="product:price:amount" content="1.590.000" />
            </head><body><p>Bảo hành: 12 tháng</p></body></html>
        "#;
        let product = parse_html_product(html, None);
        assert_eq!(product.product_name, "Microsoft 365 Business Basic");
        assert_eq!(product.price_vnd, Some(1_590_000));
        assert_eq!(product.warranty, "12 tháng");
    }

    #[test]
    fn parses_itemprop_price_meta() {
        let html = r#"
            <html><head><title>Microsoft 365</title>
            <meta itemprop="price" content="1590000"></head><body></body></html>
        "#;
        let product = parse_html_product(html, None);
        assert_eq!(product.price_vnd, Some(1_590_000));
    }

    #[test]
    fn ignores_script_contents_when_reading_warranty() {
        let html = r#"
            <html><head><script>{"warranty":"Bảo hành: 99 tháng"}</script></head>
            <body><p>Bảo hành: 12 tháng</p></body></html>
        "#;
        let product = parse_html_product(html, None);
        assert_eq!(product.warranty, "12 tháng");
    }

    #[test]
    fn parses_plain_text_price_and_warranty() {
        let text = "Phần mềm Microsoft 365 Business Basic\nGiá bán: 1.290.000 đ\nBảo hành: 24 tháng\nMã sản phẩm: SOOF0105";
        let product = parse_text_product(text);
        assert_eq!(
            product.product_name,
            "Phần mềm Microsoft 365 Business Basic"
        );
        assert_eq!(product.sku.as_deref(), Some("soof0105"));
        assert_eq!(product.price_vnd, Some(1_290_000));
        assert_eq!(product.warranty, "24 tháng");
    }

    #[test]
    fn parses_common_price_shapes() {
        assert_eq!(parse_price("1.234.000"), Some(1_234_000));
        assert_eq!(parse_price("1,234,000"), Some(1_234_000));
        assert_eq!(parse_price("1234000"), Some(1_234_000));
        assert_eq!(parse_price("abc"), None);
    }

    #[test]
    fn contact_for_price_stays_null() {
        let text = "Windows 11 Pro\nGiá: Liên hệ\nBảo hành: 12 tháng";
        let product = parse_text_product(text);
        assert_eq!(product.price_vnd, None);
    }

    #[test]
    fn failed_row_fills_the_name_from_the_local_catalog() {
        let row = failed_row(
            Some("https://hacom.vn/phan-mem-microsoft-office-home-2024-soof0084".into()),
            FetchFailure {
                http_status: Some(403),
                message: "the site answered HTTP 403".into(),
            },
        );
        assert_eq!(row.status, ExtractStatus::Failed);
        assert_eq!(row.sku.as_deref(), Some("soof0084"));
        assert!(row.product_name.contains("Microsoft Office Home 2024"));
        assert!(row.needs_manual_or_paste);
        assert!(row.message.contains("local catalog"));
    }

    #[test]
    fn http_403_maps_to_the_fallback_schema() {
        let row = failed_row(
            Some("https://hacom.vn/example".into()),
            FetchFailure {
                http_status: Some(403),
                message: "the site answered HTTP 403; paste the page content instead".into(),
            },
        );
        assert_eq!(row.status, ExtractStatus::Failed);
        assert_eq!(row.http_status, Some(403));
        assert!(row.needs_manual_or_paste);
        assert_eq!(row.source_type, SourceType::Manual);
        assert_eq!(row.url.as_deref(), Some("https://hacom.vn/example"));
        assert!(row.product_name.is_empty());
    }

    #[test]
    fn blocks_private_and_local_addresses() {
        for blocked in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(is_blocked_address(blocked.parse().unwrap()), "{blocked}");
        }
        for allowed in ["8.8.8.8", "103.1.2.3", "2606:4700::1111"] {
            assert!(!is_blocked_address(allowed.parse().unwrap()), "{allowed}");
        }
    }

    #[tokio::test]
    async fn rejects_blocked_links_without_network() {
        let rows = extract_from_urls(ExtractRequest {
            urls: vec!["http://169.254.169.254/latest/meta-data".into()],
            force_refresh: true,
        })
        .await
        .expect("a blocked link is a row, not an error");
        assert_eq!(rows[0].status, ExtractStatus::Failed);
        assert!(rows[0].message.contains("blocked address"));
        assert!(rows[0].needs_manual_or_paste);
    }

    #[tokio::test]
    async fn caps_batch_size() {
        let request = ExtractRequest {
            urls: (0..=MAX_ENTRIES)
                .map(|_| "https://example.com/x".into())
                .collect(),
            force_refresh: false,
        };
        assert!(extract_from_urls(request).await.is_err());
    }

    #[test]
    fn pastes_are_cached_by_normalized_url() {
        let request = ParseContentRequest {
            url: Some("https://cache-test.example/product/ABC/?x=1".into()),
            content: "Sản phẩm: Cache Test\nGiá: 1.000.000\nBảo hành: 12 tháng".into(),
        };
        let row = parse_content(request.clone()).expect("pasted content should parse");
        assert_eq!(row.source_type, SourceType::PastedText);
        let cached = cache()
            .get(&normalized_url(request.url.as_deref().unwrap()))
            .cloned()
            .expect("parsed content should be cached");
        assert_eq!(cached.product_name, "Cache Test");
        assert_eq!(cached.price_vnd, Some(1_000_000));
    }
}
