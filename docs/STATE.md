# State

## Milestone
M0 - Baseline docs + Q1-Q16 resolved. No application code. Baseline pushed `afd2094`. Docs sync pushed `2d921a8`.

## Completed
- `afd2094` pushed M0 baseline. `docs: sync M0 resolutions` committed/pushed as `2d921a8`.
- Q1-Q16 recorded. `.xlsx` MVP export. Original legacy `.xls` sample is reference only; re-save clean `.xlsx`.
- `find_product`. `ModelProvider`. `MODEL_PROVIDER=lexical|jev`. Lexical matching default; no paid key required. Optional TypeSafe AI Jev.
- Jev `noul` per trusted candidate + `any_product_matches`. Rust ranks match probabilities. Returns at most 3 `[{sku, product_name, source_doc}]`.
- `source_doc={file_or_url, locator, snippet}`. `sku`, `product_name`, `source_doc` come from trusted retrieval/catalog records. No arbitrary JSON.
- Deterministic rules for pricing, discounts, promotions, bundles, bonus-free items. Bonus items are free lines. Zero LLM pricing.
- Filename `201101.BG.<CUSTOMER_NAME>-20.HACOM.<YEAR_OF_MAKING>_<SELLER_NAME>_20_<SELLER_ID>.xlsx`. Seller `LeHuuBach`, id `7158`.
- Deployment: local Windows Rust Axum + web UI + SQLite; exe/installer; server later; single-user; auth/multi-tenant later.
- Phase 1: manual entry, product-link fetch, Excel/CSV/PDF/Word import. Phase 2: crawler/POS sync + permissions. Common interface.
- English UI; Vietnamese or English input. No translation provider in MVP. Local embeddings and Python fine-tune/local model deferred.
- Tracked `.xls` + `.docx` samples. Original `.xls` BIFF8 type confirmed. Clean `.xlsx` not created. No app verification because no code changed.

## Touched files / key interfaces
- `docs/DECISIONS.md`, `docs/PLAN.md`, `docs/STATE.md`. No app interfaces. Other files unchanged.

## Next step
- M0 docs complete. Start M1 scaffold only on instruction. Do not create application code now.

## Blockers / open questions
- Q1-Q16: none. Real product/price list; clean `.xlsx` template + verified field map; 2-3 sample quotes VN/EN.
- `rustc`, `cargo` absent. Phase 2 POS/website + permission details deferred. No verified TypeSafe free/trial credits.
