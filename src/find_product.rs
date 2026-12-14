use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::AppResult;

const CATALOG_JSON: &str = include_str!("../data/products.json");
const MAX_MATCHES: usize = 3;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SourceDoc {
    pub file_or_url: String,
    pub locator: String,
    pub snippet: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ProductRecord {
    pub sku: String,
    pub product_name: String,
    pub keywords: Vec<String>,
    pub source_doc: SourceDoc,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProductMatch {
    pub sku: String,
    pub product_name: String,
    pub source_doc: SourceDoc,
}

pub trait ModelProvider: Send + Sync {
    fn rank(&self, query: &str, candidates: &[ProductRecord]) -> Vec<f32>;
}

pub struct LexicalProvider;

impl ModelProvider for LexicalProvider {
    fn rank(&self, query: &str, candidates: &[ProductRecord]) -> Vec<f32> {
        let normalized = normalize(query);
        let query_tokens = tokens(&normalized).collect::<Vec<_>>();
        candidates
            .iter()
            .map(|record| lexical_score(&query_tokens, record))
            .collect()
    }
}

pub fn find_products(query: &str, provider: &dyn ModelProvider) -> AppResult<Vec<ProductMatch>> {
    let catalog: Vec<ProductRecord> = serde_json::from_str(CATALOG_JSON)?;
    let scores = provider.rank(query, &catalog);
    let mut ranked = catalog
        .into_iter()
        .zip(scores)
        .filter(|(_, score)| *score > 0.0)
        .collect::<Vec<(ProductRecord, f32)>>();
    ranked.sort_by(|(left, left_score), (right, right_score)| {
        right_score
            .total_cmp(left_score)
            .then_with(|| left.product_name.cmp(&right.product_name))
    });
    Ok(ranked
        .into_iter()
        .take(MAX_MATCHES)
        .map(|(record, _)| ProductMatch {
            sku: record.sku,
            product_name: record.product_name,
            source_doc: record.source_doc,
        })
        .collect())
}

fn lexical_score(query_tokens: &[&str], record: &ProductRecord) -> f32 {
    let query_set = query_tokens.iter().copied().collect::<BTreeSet<_>>();
    let name = normalize(&record.product_name);
    let name_tokens = tokens(&name).collect::<BTreeSet<_>>();
    let mut score = 0.0f32;
    let mut name_hits = 0;
    let mut phrase_hit = false;
    let mut keyword_hits = BTreeSet::new();

    for keyword in &record.keywords {
        let keyword = normalize(keyword);
        if keyword.is_empty() {
            continue;
        }
        if contains_phrase(query_tokens, &keyword) {
            phrase_hit = true;
            score += keyword.split_whitespace().count() as f32;
        }
        for token in tokens(&keyword) {
            if query_set.contains(token) {
                keyword_hits.insert(token.to_string());
            }
        }
    }
    for token in query_tokens {
        if name_tokens.contains(token) {
            name_hits += 1;
            score += 2.0;
        }
    }
    if !phrase_hit && name_hits == 0 && keyword_hits.len() < 2 {
        return 0.0;
    }
    score += keyword_hits.len() as f32;

    if score == 0.0 {
        0.0
    } else {
        score / (score + 5.0)
    }
}

fn contains_phrase(query_tokens: &[&str], phrase: &str) -> bool {
    let phrase_tokens = phrase.split_whitespace().collect::<Vec<_>>();
    if phrase_tokens.is_empty() || phrase_tokens.len() > query_tokens.len() {
        return false;
    }
    query_tokens
        .windows(phrase_tokens.len())
        .any(|window| window == phrase_tokens.as_slice())
}

fn normalize(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.nfd() {
        if is_combining_mark(character) {
            continue;
        }
        for lower in character.to_lowercase() {
            output.push(if lower == 'đ' { 'd' } else { lower });
        }
    }
    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tokens(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(|character: char| !character.is_alphanumeric())
        .filter(|token| !token.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(query: &str) -> Vec<ProductMatch> {
        find_products(query, &LexicalProvider).expect("embedded catalog should parse")
    }

    #[test]
    fn matches_english_need_with_product_names() {
        let matches = search("office for a small business with email and teams");
        assert!(!matches.is_empty());
        assert!(matches.len() <= MAX_MATCHES);
        let first = matches[0].product_name.to_lowercase();
        assert!(first.contains("microsoft 365") || first.contains("office"));
        assert!(matches.iter().all(|entry| {
            entry.sku.starts_with("SO")
                && entry.source_doc.file_or_url == "data/win-office.xlsx"
                && !entry.source_doc.locator.is_empty()
        }));
    }

    #[test]
    fn matches_vietnamese_need_without_diacritics() {
        let accented = search("tôi cần văn phòng bản quyền cho sinh viên");
        let plain = search("toi can van phong ban quyen cho sinh vien");
        assert!(!accented.is_empty());
        assert_eq!(
            accented
                .iter()
                .map(|entry| entry.sku.as_str())
                .collect::<Vec<_>>(),
            plain
                .iter()
                .map(|entry| entry.sku.as_str())
                .collect::<Vec<_>>()
        );
        let first = accented[0].product_name.to_lowercase();
        assert!(first.contains("office") || first.contains("365"));
    }

    #[test]
    fn matches_real_sku_from_the_catalog() {
        let matches = search("SOOF0084");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].sku, "SOOF0084");
        assert!(matches[0].product_name.contains("Office Home 2024"));
    }

    #[test]
    fn caps_results_at_three_and_orders_by_score() {
        let matches = search("windows 11 pro for business");
        assert_eq!(matches.len(), MAX_MATCHES);
        assert!(matches[0].product_name.contains("Windows 11 Pro"));
        assert!(
            matches
                .iter()
                .all(|entry| entry.product_name.contains("Windows"))
        );
    }

    #[test]
    fn returns_empty_for_unrelated_need() {
        assert!(search("may in laser den trang").is_empty());
        assert!(search("which product should i buy").is_empty());
        assert!(search("").is_empty());
    }

    #[test]
    fn lexical_scores_are_probabilities_and_deterministic() {
        let catalog: Vec<ProductRecord> =
            serde_json::from_str(CATALOG_JSON).expect("embedded catalog should parse");
        let provider = LexicalProvider;
        let first = provider.rank("windows 11", &catalog);
        let second = provider.rank("windows 11", &catalog);
        assert_eq!(first, second);
        assert!(first.iter().all(|score| (0.0..1.0).contains(score)));
    }
}
