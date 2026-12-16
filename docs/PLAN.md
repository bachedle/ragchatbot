# Plan

Small milestones. Check off tasks; add notes only when needed. Verify before marking done.

Priority (2026-12-14): demo `find_product` (M4) before remaining M3 pricing and M5 UI.

## M0 - Baseline (this session)
- [x] Create `AGENTS.md` governance rules.
- [x] Create `.opencode/skills/recall/SKILL.md` and `.opencode/skills/handover/SKILL.md`.
- [x] Create `docs/DECISIONS.md`, `docs/PLAN.md`, `docs/STATE.md`.
- [x] Checkpoint: `docs: sync M0 resolutions` committed/pushed as `2d921a8`. (no app code)

## M1 - Project skeleton (Rust)
- [x] Init Cargo workspace/app (`backend/` or root) with Axum, SQLite (sqlx/rusqlite), config, error type.
- [x] Add health endpoint + serve static web placeholder.
- [x] Add `cargo fmt`/`clippy`/`test` baseline; record real commands.
- [x] Checkpoint: `cargo test` and server start pass locally. Commit `feat: add Rust server skeleton`.

## M1.5 - Web + PostgreSQL stack pivot
- [x] Replace `rusqlite` + `DATABASE_PATH` + SQLite artifacts with `sqlx` PostgreSQL `PgPool` + `DATABASE_URL`. Keep `BIND_ADDR`. No schema or migration.
- [x] Add `frontend/` Vite + React + TypeScript. Replace embedded `static/index.html`; serve `frontend/dist` + assets from Axum using `tower-http ServeDir`. No other app routes.
- [x] Add minimal cloud-neutral `Dockerfile`. Build `frontend/dist`; serve it + API from backend. `BIND_ADDR`, `DATABASE_URL`. No cloud provider.
- [x] Checkpoint: `cargo test`, React `npm run build`, PostgreSQL connection, `/health`, `/`, `cargo fmt`, `cargo clippy`, `git diff --check`. Commit `feat: pivot web postgresql stack`.

## M2 - Catalog & import (phase 1 data)
- [ ] Define product schema (name, sku, category, vendor, price, currency, source, updated_at, attrs JSON).
- [ ] Import Excel/CSV price lists, PDF/Word product docs, product-link data; manual add/edit. Product-link fetch needs user confirmation before save.
- [ ] Checkpoint: sample list imported; product lookup returns top candidates.

## M3 - Quote engine & documents
- [x] Define quote schema (customer, seller, date, lines, qty, unit price, discount/promo rule, bonus lines, totals). `src/quote.rs`: `Quote { customer, lines }`, `u64` VND totals, optional per-line discount percent. Seller/date stay in shared fields.
- [ ] Deterministic rules engine for promotions/discounts/bundles/bonus-free items (data-driven rules). Bonus items are free lines. Zero LLM pricing. Deferred: `win-office.xlsx` contains no pricing or promotion rules.
- [x] Fill clean `.xlsx` template. Implemented in `src/documents.rs`: fills shared fields, product lines, totals, and `Có giá trị đến` (creation date). Output filename `<NGAYTAO>01.BG.<CUSTOMER_NAME>-20.HACOM.<YEAR_OF_MAKING>_<SELLER_NAME>_20_<SELLER_ID>.xlsx`. Seller `LeHuuBach`, id `7158`.
- [x] Clean templates: BG `.xlsx` + HĐMB/DNTT/BBBG `.docx`. Fields + render verified. `NGAYTAO`=`DDMM`. `TENCONGTY_KHACH` (falls back to `CUSTOMER_SLUG`). No invented fields.
- [~] Step 3 after finalized pricequote: shared insert-field webpage; generate HĐMB + DNTT + BBBG `.docx`. Fill shared customer info once. `TENCONGTY_KHACH`, `NAM`, contract number, ký ngày/tháng/năm shared. HĐMB price table + totals + customer info; DNTT totals + customer info; BBBG customer info + checklist. BBBG `Tình trạng thiết bị`=`Mới 100% hoạt động tốt`. No BBBG price table.
- [~] Render per-file previews for pricequote + HĐMB + DNTT + BBBG. Optional PDF + Download All via shared LibreOffice renderer; originals + PDFs. Cloud-neutral Docker; no provider.
- [ ] Checkpoint: `.xlsx` pricequote + HĐMB + DNTT + BBBG `.docx` reproduced; totals match; every template field verified; shared fields fill all outputs; previews match; optional PDFs render. No extra outputs.

## M4 - Need-to-product recommendation (`find_product`)
- [~] Ingest product docs; chunk/index retrieval. Real catalog mapped from `data/win-office.xlsx` (43 Windows/Office SKUs); automated import pending.
- [x] Retrieve trusted candidates; match up to 3 products for a need. Structured output `[{sku, product_name, source_doc}]`. `source_doc={file_or_url, locator, snippet}`. No pricing/promo inference. Implemented in `src/find_product.rs` over the real catalog.
- [x] `ModelProvider`; `MODEL_PROVIDER=lexical|jev`. `LexicalProvider` uses BM25 term weighting (std only); `jev` fails fast because a TypeSafe key needs prepaid credit. Lexical matching needs no paid key.
- [ ] Jev adapter (deferred, paid key required): `noul` per candidate + `any_product_matches`; Rust ranks and caps at 3 trusted `sku`, `product_name`, `source_doc`.
- [~] English UI; Vietnamese or English input. VN/EN lexical tests pass; UI is M5. No translation provider unless tests fail.
- [ ] Checkpoint: real queries return up to 3 + no-match cases + accurate sources. Optional paid TypeSafe Jev only; no free-tier dependency. No other intents in MVP.

## M5 - Web UI
- [x] Quote builder screen (customer info, line items, qty, apply rules, totals, export). Built in `frontend/`; browser checkpoint pending.
- [x] Chat/lookup panel that can add selected product to quote. Find window with product cards.
- [ ] Import/upload screen for price lists/docs.
- [x] Checkpoint: end-to-end manual quote from UI. Verified headless (Playwright): find, add, generate, preview, download.

## M6 - Web packaging + deployment
- [ ] Package backend + built React UI as a cloud-neutral container; document env + run/backup steps. No cloud provider.
- [ ] Checkpoint: runs deployed; web app accessible; creates/downloads pricequote + HĐMB + DNTT + BBBG; optional PDFs.

## M7 - Phase 2 ingestion
- [ ] Crawler/POS adapter interface + one concrete adapter (after URL/auth/permission confirmed).
- [ ] Scheduled sync / dedupe / change log.
- [ ] Checkpoint: catalog refresh without manual import.

## M8 - Future (not MVP)
- [ ] Auth, roles, shared deployment, audit log.
- [ ] Python fine-tune/local-model path (only if needed).

## Resolved Q1-Q16 + remaining checkpoint inputs
- [x] Q1-Q16 are resolved in `docs/DECISIONS.md`. Q10 corrected: TypeSafe AI Jev returns `noul`, `choice`, `score`, `box`, not arbitrary JSON. Q11-Q16 include `.xlsx`, `find_product`, no required paid Jev, `MODEL_PROVIDER=lexical|jev`, `source_doc`, and corrected `noul` contract.
- [ ] Provide real product/price list + 2-3 example quotes (VN/EN).
- [~] Clean BG `.xlsx` + HĐMB + DNTT + BBBG `.docx` delivered in `sample/templates/`; docx fields + aliases + rendered samples verified. Remaining: `.xlsx` fill/render. Original `.xls` + `.docx` are references only.
- [ ] Phase 2 POS/website details + permissions only when crawler/POS sync starts. Auth details only when team/server mode starts.
