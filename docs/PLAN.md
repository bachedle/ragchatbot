# Plan

Small milestones. Check off tasks; add notes only when needed. Verify before marking done.

## M0 - Baseline (this session)
- [x] Create `AGENTS.md` governance rules.
- [x] Create `.opencode/skills/recall/SKILL.md` and `.opencode/skills/handover/SKILL.md`.
- [x] Create `docs/DECISIONS.md`, `docs/PLAN.md`, `docs/STATE.md`.
- [ ] Checkpoint: user reviews and commits Milestone 0. (no app code)

## M1 - Project skeleton (Rust)
- [ ] Init Cargo workspace/app (`backend/` or root) with Axum, SQLite (sqlx/rusqlite), config, error type.
- [ ] Add health endpoint + serve static web placeholder.
- [ ] Add `cargo fmt`/`clippy`/`test` baseline; record real commands.
- [ ] Checkpoint: `cargo test` and server start pass locally.

## M2 - Catalog & import (phase 1 data)
- [ ] Define product schema (name, sku, category, vendor, price, currency, source, updated_at, attrs JSON).
- [ ] Import Excel/CSV price list into SQLite; manual add/edit.
- [ ] Product-link fetch (URL -> name/price/metadata) with user confirmation before save.
- [ ] Checkpoint: sample list imported; product lookup returns top candidates.

## M3 - Quote engine & Excel
- [ ] Define quote schema (customer, seller, date, lines, qty, unit price, discount/promo rule, bonus lines, totals).
- [ ] Deterministic rules engine for promotions/bundles/bonus-free items (data-driven rules).
- [ ] Fill Excel template / generate quote file using confirmed format + filename pattern.
- [ ] Checkpoint: sample quote reproduced from structured input; totals match rules.

## M4 - Need-to-product recommendation ("RAG-lite")
- [ ] Ingest product/Windows-Office spec docs; chunk/index for retrieval.
- [ ] Recommend top 3 products for a need (structured output: name, SKU, why-fit). No promo/pricing invented.
- [ ] Support Vietnamese input, English output/UI.
- [ ] Checkpoint: 3 real queries return top 3 sensible products with citations/source refs.

## M5 - Web UI
- [ ] Quote builder screen (customer info, line items, qty, apply rules, totals, export).
- [ ] Chat/lookup panel that can add selected product to quote.
- [ ] Import/upload screen for price lists/docs.
- [ ] Checkpoint: end-to-end manual quote from UI.

## M6 - Windows packaging
- [ ] Package server+UI as Windows exe/installer; document run/backup steps.
- [ ] Checkpoint: runs on Windows, opens browser, creates quote file.

## M7 - Phase 2 ingestion
- [ ] Crawler/POS adapter interface + one concrete adapter (after URL/auth/permission confirmed).
- [ ] Scheduled sync / dedupe / change log.
- [ ] Checkpoint: catalog refresh without manual import.

## M8 - Future (not MVP)
- [ ] Auth, roles, shared deployment, audit log.
- [ ] Python fine-tune/local-model path (only if needed).

## Open questions (block details, not M0)
- [ ] Q10: "JEV" = JSON-structured response? exact fields?
- [ ] Q11: "quote can be free text" = chat preview only, or also export?
- [ ] Q12: output .xls (BIFF8) vs .xlsx template?
- [ ] Q13: free cloud LLM+local embeddings vs fully local Ollama?
- [ ] Need real product/price list + 2-3 example quotes (VN/EN) + POS/website details.
