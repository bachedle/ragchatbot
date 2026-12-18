use std::{net::IpAddr, sync::LazyLock, time::Duration};

use regex::{Captures, Regex};
use reqwest::Url;
use serde::{Deserialize, Serialize};

const MAX_ENTRIES: usize = 20;
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_MESSAGE_CHARS: usize = 160;

#[derive(Clone, Debug, Deserialize)]
pub struct PreviewEntry {
    pub url: Option<String>,
    pub content: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewStatus {
    Fetched,
    Pasted,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProductPreview {
    pub status: PreviewStatus,
    pub product_name: String,
    pub unit_price: Option<u64>,
    pub quantity: u32,
    pub warranty: String,
    pub product_link: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedProduct {
    pub product_name: String,
    pub unit_price: Option<u64>,
    pub warranty: String,
}

pub async fn preview_entries(entries: Vec<PreviewEntry>) -> Result<Vec<ProductPreview>, String> {
    if entries.is_empty() {
        return Err("paste at least one product link or page content".into());
    }
    if entries.len() > MAX_ENTRIES {
        return Err(format!("at most {MAX_ENTRIES} entries per batch"));
    }
    let mut previews = Vec::with_capacity(entries.len());
    for entry in entries {
        previews.push(preview_entry(entry).await);
    }
    Ok(previews)
}

async fn preview_entry(entry: PreviewEntry) -> ProductPreview {
    if let Some(content) = entry
        .content
        .as_deref()
        .filter(|content| !content.trim().is_empty())
    {
        return from_parsed(
            PreviewStatus::Pasted,
            parse_product(content),
            entry.url,
            "read from pasted content",
        );
    }
    let Some(url) = entry.url.filter(|url| !url.trim().is_empty()) else {
        return failed(None, "entry needs a product link or pasted content");
    };
    match fetch_product_page(&url).await {
        Ok(page) => from_parsed(
            PreviewStatus::Fetched,
            parse_product(&page),
            Some(url),
            "read from the product page",
        ),
        Err(error) => failed(Some(url), &error),
    }
}

fn from_parsed(
    status: PreviewStatus,
    parsed: ParsedProduct,
    product_link: Option<String>,
    message: &str,
) -> ProductPreview {
    ProductPreview {
        status,
        product_name: parsed.product_name,
        unit_price: parsed.unit_price,
        quantity: 1,
        warranty: parsed.warranty,
        product_link,
        message: message.to_string(),
    }
}

fn failed(product_link: Option<String>, message: &str) -> ProductPreview {
    ProductPreview {
        status: PreviewStatus::Failed,
        product_name: String::new(),
        unit_price: None,
        quantity: 1,
        warranty: String::new(),
        product_link,
        message: message.chars().take(MAX_MESSAGE_CHARS).collect(),
    }
}

pub async fn fetch_product_page(url: &str) -> Result<String, String> {
    let parsed = Url::parse(url).map_err(|_| "invalid product link".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("only http and https links are supported".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("links with credentials are not supported".into());
    }
    let host = parsed
        .host_str()
        .ok_or("product link needs a host")?
        .to_string();
    let port = parsed
        .port_or_known_default()
        .ok_or("product link needs a port")?;
    let addresses = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|_| format!("cannot resolve {host}"))?
        .collect::<Vec<_>>();
    if addresses.is_empty() {
        return Err(format!("cannot resolve {host}"));
    }
    if let Some(address) = addresses
        .iter()
        .find(|address| is_blocked_address(address.ip()))
    {
        return Err(format!("link points to a blocked address {}", address.ip()));
    }
    let pinned = addresses[0];
    let client = reqwest::Client::builder()
        .timeout(FETCH_TIMEOUT)
        // No redirects: each hop would need the same address checks.
        .redirect(reqwest::redirect::Policy::none())
        .resolve(&host, pinned)
        .build()
        .map_err(|_| "cannot build the http client".to_string())?;
    let mut response = client
        .get(parsed)
        .send()
        .await
        .map_err(|error| format!("fetch failed: {error}"))?;
    if response.status().is_redirection() {
        return Err("the link redirects; paste the final URL or the page content".into());
    }
    if !response.status().is_success() {
        return Err(format!(
            "the site answered HTTP {}",
            response.status().as_u16()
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
        return Err(format!("unsupported content type {content_type}"));
    }
    if let Some(length) = response.content_length()
        && length > MAX_BODY_BYTES as u64
    {
        return Err("page is too large".into());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("read failed: {error}"))?
    {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_BODY_BYTES {
            return Err("page is too large".into());
        }
    }
    String::from_utf8(body).map_err(|_| "page is not valid UTF-8".to_string())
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

pub fn parse_product(content: &str) -> ParsedProduct {
    if HTML_TAG.is_match(content) {
        parse_html(content)
    } else {
        parse_text(content)
    }
}

fn parse_html(html: &str) -> ParsedProduct {
    let text = strip_tags(html);
    let mut product = ParsedProduct {
        product_name: meta_content(html, "og:title")
            .or_else(|| tag_text(html, "title"))
            .or_else(|| {
                text.lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty())
                    .map(str::to_string)
            })
            .unwrap_or_default(),
        unit_price: meta_content(html, "product:price:amount")
            .or_else(|| meta_content(html, "og:price:amount"))
            .or_else(|| json_ld_price(html))
            .and_then(|price| parse_price(&price)),
        warranty: find_warranty(&text),
    };
    if product.unit_price.is_none() {
        product.unit_price = find_price(&text);
    }
    product
}

fn parse_text(text: &str) -> ParsedProduct {
    let lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    let name = lines
        .iter()
        .find_map(|line| labelled_value(line, &["tên sản phẩm", "sản phẩm", "product name"]))
        .or_else(|| lines.first().map(|line| line.to_string()))
        .unwrap_or_default();
    ParsedProduct {
        product_name: name,
        unit_price: find_price(text),
        warranty: find_warranty(text),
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
                "property" | "name" => name = Some(attribute[2].to_string()),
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

fn json_ld_price(html: &str) -> Option<String> {
    for script in JSON_LD.captures_iter(html) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&script[1])
            && let Some(price) = find_json_price(&value)
        {
            return Some(price);
        }
    }
    None
}

fn find_json_price(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => {
            if let Some(price) = map.get("price").and_then(json_scalar) {
                return Some(price);
            }
            map.values().find_map(find_json_price)
        }
        serde_json::Value::Array(items) => items.iter().find_map(find_json_price),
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

fn strip_tags(html: &str) -> String {
    let without_blocks = BLOCK_TAG.replace_all(html, "\n");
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
    fn parses_open_graph_product_metadata() {
        let html = r#"
            <html><head>
            <title>Fallback title</title>
            <meta property="og:title" content="Tai nghe Gamesir G7 Pro" />
            <meta property="product:price:amount" content="1.290.000" />
            </head><body><p>Bảo hành: 12 tháng</p></body></html>
        "#;
        let product = parse_product(html);
        assert_eq!(product.product_name, "Tai nghe Gamesir G7 Pro");
        assert_eq!(product.unit_price, Some(1_290_000));
        assert_eq!(product.warranty, "12 tháng");
    }

    #[test]
    fn parses_json_ld_price_when_meta_is_missing() {
        let html = r#"
            <html><head><title>M365 Business</title>
            <script type="application/ld+json">
            {"@type":"Product","name":"M365 Business","offers":{"@type":"Offer","price":"2500000"}}
            </script></head><body></body></html>
        "#;
        let product = parse_product(html);
        assert_eq!(product.product_name, "M365 Business");
        assert_eq!(product.unit_price, Some(2_500_000));
    }

    #[test]
    fn parses_pasted_plain_text() {
        let text = "Phần mềm Microsoft 365 Business Basic\nGiá bán: 1.590.000 đ\nBảo hành: 12 tháng\nMã sản phẩm: SOOF0105";
        let product = parse_product(text);
        assert_eq!(
            product.product_name,
            "Phần mềm Microsoft 365 Business Basic"
        );
        assert_eq!(product.unit_price, Some(1_590_000));
        assert_eq!(product.warranty, "12 tháng");
    }

    #[test]
    fn reads_labelled_product_name() {
        let text = "Trang sản phẩm\nTên sản phẩm: Windows 11 Pro\nGiá: 3.200.000";
        let product = parse_product(text);
        assert_eq!(product.product_name, "Windows 11 Pro");
        assert_eq!(product.unit_price, Some(3_200_000));
    }

    #[test]
    fn parses_common_price_shapes() {
        assert_eq!(parse_price("1.234.000"), Some(1_234_000));
        assert_eq!(parse_price("1,234,000"), Some(1_234_000));
        assert_eq!(parse_price("1234000"), Some(1_234_000));
        assert_eq!(parse_price("abc"), None);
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
    async fn previews_pasted_content_without_network() {
        let previews = preview_entries(vec![PreviewEntry {
            url: Some("https://hacom.vn/example".into()),
            content: Some("Sản phẩm: Windows 11 Home\nGiá: 2.990.000\nBảo hành: 12 tháng".into()),
        }])
        .await
        .expect("pasted content should parse");
        assert_eq!(previews.len(), 1);
        assert_eq!(previews[0].status, PreviewStatus::Pasted);
        assert_eq!(previews[0].product_name, "Windows 11 Home");
        assert_eq!(previews[0].unit_price, Some(2_990_000));
        assert_eq!(previews[0].quantity, 1);
        assert_eq!(
            previews[0].product_link.as_deref(),
            Some("https://hacom.vn/example")
        );
    }

    #[tokio::test]
    async fn rejects_blocked_links_without_network() {
        let previews = preview_entries(vec![PreviewEntry {
            url: Some("http://169.254.169.254/latest/meta-data".into()),
            content: None,
        }])
        .await
        .expect("a blocked link is a row, not an error");
        assert_eq!(previews[0].status, PreviewStatus::Failed);
        assert!(previews[0].message.contains("blocked address"));
    }

    #[tokio::test]
    async fn caps_batch_size() {
        let entries = (0..=MAX_ENTRIES)
            .map(|_| PreviewEntry {
                url: None,
                content: Some("x".into()),
            })
            .collect();
        assert!(preview_entries(entries).await.is_err());
    }
}
