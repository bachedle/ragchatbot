# Decisions

Format: `YYYY-MM-DD | decision | rationale`. Max 3 lines per entry.

- 2026-12-07 | Memory & workflow: file-backed state (`AGENTS.md`, `docs/STATE.md`, `docs/DECISIONS.md`, `docs/PLAN.md`) + `/recall` & `/handover` skills + `ponytail` discipline.
  Rationale: keeps OpenCode sessions lightweight, survives `/new` and Codespace resets, and prevents context bloat. Rejected: relying on long chat history or full-repo scans.

- 2026-12-07 | Product: quote-first tool; chat only finds up to 3 matching products. Product-name-first output has no extra prose. Free-text chat preview; structured `.xlsx` export follows the quote template. `find_product` returns `[{sku, product_name, source_doc}]`.
  Rationale: user wants fast quoting, not a chatty bot. RAG decides which product fits the need. Pricing, promotions, discounts, bundles, bonus-free items, and quote output are separate explicit flows. Deterministic rules apply them automatically; LLMs never compute or invent pricing.

- 2026-12-07 | Scope: MVP recommends Windows/Office by need. English UI; Vietnamese or English input. Long-run catalog covers everything sold; data model and import extend beyond 2 categories.
  Rationale: confirmed now versus later. MVP covers product-fit matching with source references. Policy lookup, promo explanation, crawler/POS sync, auth, team use, and multi-tenant operation are deferred.

- 2026-12-07 | Stack/deploy: Rust (Axum) backend + web UI + SQLite, packaged as local Windows exe/installer; same code deployable to server later. Single-user local now; auth/team/multi-tenant deferred.
  Rationale: local-first, simple ops, portable. No login in MVP; plan seam for future sharing/sale.

- 2026-12-07 | Ingestion: phase 1 = manual entry, product-link fetch, Excel/CSV/PDF/Word import. Phase 2 = crawler/POS sync (needs URL/auth/permission). Build ingestion behind a common interface.
  Rationale: crawler/POS is risky/unknown; import/link delivers value now.

- 2026-12-07 | AI (`find_product` only): `ModelProvider`; `MODEL_PROVIDER=lexical|jev`. Lexical matching is default and needs no paid key. Optional TypeSafe AI Jev uses `JEV_ENDPOINT=https://api.typesafe.ai/v1/systemone`, `JEV_MODEL=jev-latest`, `TYPESAFE_API_KEY`; supported gateway models can replace `JEV_MODEL`.
  Contract: retrieve trusted candidates; send Jev one `noul` match question per candidate plus `any_product_matches`. Jev returns match probabilities, not arbitrary JSON or pricing. Rust ranks results and returns at most 3 `[{sku, product_name, source_doc}]`. `source_doc={file_or_url, locator, snippet}`. `sku`, `product_name`, `source_doc` come from trusted retrieval/catalog records. Zero LLM pricing.
  Rationale: MVP needs no paid Jev. TypeSafe outputs are `choice`, `score`, `noul`, `box`; TypeSafe has no verified free/trial API credits. Vietnamese or English input; English UI. Test Vietnamese accuracy; no translation provider in MVP. Local embeddings and Python fine-tune/local model are deferred until needed. Rejected assumed OpenAI-compatible endpoint, arbitrary JSON-schema output, mandatory paid Jev.

- 2026-12-07 | Excel: legacy `.xls` sample `sample/201101.BG.congtykhach-20.HACOM.2026_LeHuuBach_20_7158.xls` is reference only. Re-save one clean `.xlsx` template. MVP outputs `.xlsx`. Filename `201101.BG.<CUSTOMER_NAME>-20.HACOM.<YEAR_OF_MAKING>_<SELLER_NAME>_20_<SELLER_ID>.xlsx`. Seller `LeHuuBach`, id `7158`. Optional `.xls` conversion later.
  Rationale: user template is source of truth. Verify clean `.xlsx` fields. Keep legacy `.xls` output out of MVP.

- 2026-12-07 | Rejected for MVP: chatbot-computed prices/promotions, LLM pricing, extra intents beyond `find_product`, crawler/POS-first, mandatory auth/multi-tenant, mandatory paid Jev, strong/paid-only model, Tauri-first, full RAG over every sales topic, policy/citation retrieval, legacy `.xls` output, arbitrary JSON-schema output from Jev, assumed OpenAI-compatible Jev endpoint.
  Rationale: smallest working diff; defer risky/unspecified pieces.

- 2026-12-08 | M1 skeleton: single root Cargo crate `ragchatbot`; direct deps `axum 0.8.9`, `tokio 1.54.1` (macros, net, rt-multi-thread), `rusqlite 0.43.0` (bundled). `Config { bind_addr, db_path }` from `BIND_ADDR` (default `127.0.0.1:8080`) and `DATABASE_PATH` (default `ragchatbot.db`); `AppError`/`AppResult`; `GET /health` + `GET /` (embedded `static/index.html`); one startup SQLite connection, no schema.
  Rationale: smallest runnable skeleton; no pooling/migrations/CRUD yet. Rejected: `backend/` layout, workspace, `sqlx`, `tower-http`/`ServeDir`, config framework, direct `anyhow`/`thiserror`, extra routes. Toolchain: Rust 1.100.1 at `$HOME/.cargo/bin`.
