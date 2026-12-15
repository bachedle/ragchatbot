use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::AppResult;

const CATALOG_JSON: &str = include_str!("../data/products.json");
const MAX_MATCHES: usize = 3;
const BM25_K1: f32 = 1.2;
const BM25_B: f32 = 0.75;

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
        let query_set = query_tokens.iter().copied().collect::<BTreeSet<_>>();
        let documents = candidates
            .iter()
            .map(DocumentTerms::from_record)
            .collect::<Vec<_>>();
        let stats = Bm25Stats::new(&documents);
        candidates
            .iter()
            .zip(&documents)
            .map(|(record, document)| {
                if !qualifies(&query_tokens, &query_set, record) {
                    return 0.0;
                }
                let score = stats.score(&query_tokens, document);
                score / (score + 5.0)
            })
            .collect()
    }
}

struct DocumentTerms {
    frequencies: BTreeMap<String, f32>,
    length: f32,
}

impl DocumentTerms {
    fn from_record(record: &ProductRecord) -> Self {
        let mut frequencies: BTreeMap<String, f32> = BTreeMap::new();
        let name = normalize(&record.product_name);
        for token in tokens(&name) {
            // A product-name term is a stronger signal than a keyword term.
            *frequencies.entry(token.to_string()).or_insert(0.0) += 2.0;
        }
        for keyword in &record.keywords {
            let keyword = normalize(keyword);
            for token in tokens(&keyword) {
                *frequencies.entry(token.to_string()).or_insert(0.0) += 1.0;
            }
        }
        let length = frequencies.values().sum();
        Self {
            frequencies,
            length,
        }
    }
}

struct Bm25Stats {
    document_frequency: BTreeMap<String, usize>,
    average_length: f32,
    documents: usize,
}

impl Bm25Stats {
    fn new(documents: &[DocumentTerms]) -> Self {
        let mut document_frequency: BTreeMap<String, usize> = BTreeMap::new();
        for document in documents {
            for term in document.frequencies.keys() {
                *document_frequency.entry(term.clone()).or_insert(0) += 1;
            }
        }
        let average_length = if documents.is_empty() {
            1.0
        } else {
            documents
                .iter()
                .map(|document| document.length)
                .sum::<f32>()
                / documents.len() as f32
        };
        Self {
            document_frequency,
            average_length: average_length.max(1.0),
            documents: documents.len(),
        }
    }

    fn idf(&self, term: &str) -> f32 {
        let frequency = self.document_frequency.get(term).copied().unwrap_or(0) as f32;
        (1.0 + (self.documents as f32 - frequency + 0.5) / (frequency + 0.5)).ln()
    }

    fn score(&self, query_tokens: &[&str], document: &DocumentTerms) -> f32 {
        let mut score = 0.0;
        for term in query_tokens {
            let frequency = document.frequencies.get(*term).copied().unwrap_or(0.0);
            if frequency == 0.0 {
                continue;
            }
            let normalization = frequency
                + BM25_K1 * (1.0 - BM25_B + BM25_B * document.length / self.average_length);
            score += self.idf(term) * frequency * (BM25_K1 + 1.0) / normalization;
        }
        score
    }
}

fn qualifies(query_tokens: &[&str], query_set: &BTreeSet<&str>, record: &ProductRecord) -> bool {
    let name = normalize(&record.product_name);
    let name_tokens = tokens(&name).collect::<BTreeSet<_>>();
    let name_hits = query_tokens
        .iter()
        .filter(|token| name_tokens.contains(**token))
        .count();
    let mut phrase_hit = false;
    let mut keyword_hits = BTreeSet::new();
    for keyword in &record.keywords {
        let keyword = normalize(keyword);
        if keyword.is_empty() {
            continue;
        }
        phrase_hit |= contains_phrase(query_tokens, &keyword);
        for token in tokens(&keyword) {
            if query_set.contains(token) {
                keyword_hits.insert(token.to_string());
            }
        }
    }
    phrase_hit || name_hits > 0 || keyword_hits.len() >= 2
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
    fn ranks_distinctive_terms_first() {
        let sql = search("sql server");
        assert!(sql[0].product_name.contains("SQL Server"));
        let teams = search("teams rooms pro");
        assert!(teams[0].product_name.contains("Teams Rooms Pro"));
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
