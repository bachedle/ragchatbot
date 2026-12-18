# Decisions

Format: `YYYY-MM-DD | decision | rationale`. Max 3 lines per entry.

- 2026-12-07 | Memory & workflow: file-backed state (`AGENTS.md`, `docs/STATE.md`, `docs/DECISIONS.md`, `docs/PLAN.md`) + `/recall` & `/handover` skills + `ponytail` discipline.
  Rationale: keeps OpenCode sessions lightweight, survives `/new` and Codespace resets, and prevents context bloat. Rejected: relying on long chat history or full-repo scans.

- 2026-12-07 | Product: quote-first tool; chat only finds up to 3 matching products. Product-name-first output has no extra prose. Free-text chat preview; structured `.xlsx` export follows the quote template. `find_product` returns `[{sku, product_name, source_doc}]`.
  Rationale: user wants fast quoting, not a chatty bot. RAG decides which product fits the need. Pricing, promotions, discounts, bundles, bonus-free items, and quote output are separate explicit flows. Deterministic rules apply them automatically; LLMs never compute or invent pricing.

- 2026-12-07 | Scope: MVP recommends Windows/Office by need. English UI; Vietnamese or English input. Long-run catalog covers everything sold; data model and import extend beyond 2 categories.
  Rationale: confirmed now versus later. MVP covers product-fit matching with source references. Policy lookup, promo explanation, crawler/POS sync, auth, team use, and multi-tenant operation are deferred.

- 2026-12-07 | Stack/deploy [SUPERSEDED 2026-12-08]: Rust (Axum) backend + web UI + SQLite, packaged as local Windows exe/installer; same code deployable to server later. Single-user local now; auth/team/multi-tenant deferred.
  Rationale: local-first, simple ops, portable. No login in MVP; plan seam for future sharing/sale.

- 2026-12-07 | Ingestion: phase 1 = manual entry, product-link fetch, Excel/CSV/PDF/Word import. Phase 2 = crawler/POS sync (needs URL/auth/permission). Build ingestion behind a common interface.
  Rationale: crawler/POS is risky/unknown; import/link delivers value now.

- 2026-12-07 | AI (`find_product` only): `ModelProvider`; `MODEL_PROVIDER=lexical|jev`. Lexical matching is default and needs no paid key. Optional TypeSafe AI Jev uses `JEV_ENDPOINT=https://api.typesafe.ai/v1/systemone`, `JEV_MODEL=jev-latest`, `TYPESAFE_API_KEY`; supported gateway models can replace `JEV_MODEL`.
  Contract: retrieve trusted candidates; send Jev one `noul` match question per candidate plus `any_product_matches`. Jev returns match probabilities, not arbitrary JSON or pricing. Rust ranks results and returns at most 3 `[{sku, product_name, source_doc}]`. `source_doc={file_or_url, locator, snippet}`. `sku`, `product_name`, `source_doc` come from trusted retrieval/catalog records. Zero LLM pricing.
  Rationale: MVP needs no paid Jev. TypeSafe outputs are `choice`, `score`, `noul`, `box`; TypeSafe has no verified free/trial API credits. Vietnamese or English input; English UI. Test Vietnamese accuracy; no translation provider in MVP. Local embeddings and Python fine-tune/local model are deferred until needed. Rejected assumed OpenAI-compatible endpoint, arbitrary JSON-schema output, mandatory paid Jev.

- 2026-12-07 | Documents + Excel: legacy `.xls` sample `sample/201101.BG.congtykhach-20.HACOM.2026_LeHuuBach_20_7158.xls` is reference only. Re-save one clean `.xlsx` template. MVP outputs `.xlsx` + `.docx`. Filename `<NGAYTAO>01.BG.<CUSTOMER_NAME>-20.HACOM.<YEAR_OF_MAKING>_<SELLER_NAME>_20_<SELLER_ID>.xlsx`. Seller `LeHuuBach`, id `7158`. Optional `.xls` conversion later.
  Rationale: user template is source of truth. Verify clean `.xlsx` + `.docx` fields. Keep legacy `.xls` output out of MVP.

- 2026-12-07 | Rejected for MVP: chatbot-computed prices/promotions, LLM pricing, extra intents beyond `find_product`, crawler/POS-first, mandatory auth/multi-tenant, mandatory paid Jev, strong/paid-only model, Tauri-first, full RAG over every sales topic, policy/citation retrieval, legacy `.xls` output, arbitrary JSON-schema output from Jev, assumed OpenAI-compatible Jev endpoint.
  Rationale: smallest working diff; defer risky/unspecified pieces.

- 2026-12-08 | M1 skeleton: single root Cargo crate `ragchatbot`; direct deps `axum 0.8.9`, `tokio 1.54.1` (macros, net, rt-multi-thread), `rusqlite 0.43.0` (bundled). `Config { bind_addr, db_path }` from `BIND_ADDR` (default `127.0.0.1:8080`) and `DATABASE_PATH` (default `ragchatbot.db`); `AppError`/`AppResult`; `GET /health` + `GET /` (embedded `static/index.html`); one startup SQLite connection, no schema.
  Rationale: smallest runnable skeleton; no pooling/migrations/CRUD yet. Rejected: `backend/` layout, workspace, `sqlx`, `tower-http`/`ServeDir`, config framework, direct `anyhow`/`thiserror`, extra routes. Toolchain: Rust 1.100.1 at `$HOME/.cargo/bin`.

- 2026-12-08 | Stack/deploy revision: single-user deployable web app, not local Windows exe/installer. Keep Rust/Axum; replace SQLite/`rusqlite` with PostgreSQL `sqlx` `PgPool`; `DATABASE_URL`. Frontend = Vite + React + TypeScript in `frontend/`. Cloud-neutral Docker; backend serves `frontend/dist` + assets, `tower-http ServeDir`. No schema or migration. Supersedes 2026-12-07 Stack/deploy.
  Rationale: revised scope. Rejected dual targets, SQLite/PostgreSQL switch, Next.js, separate frontend backend, workspace, provider lock-in, added auth. Original M1 SQLite + embedded verification remains history.

- 2026-12-09 | Quote outputs: keep Windows/Office Jev `find_product`. Preserve Step 1 + Step 2 + `.xlsx` pricequote. Step 3 shared insert fields render HĐMB + DNTT + BBBG `.docx`. Reuse customer + pricequote; HĐMB price table + totals. No BBBG price table. BBBG `Tình trạng thiết bị`=`Mới 100% hoạt động tốt`.
  Rationale: revised scope. Fill one shared webpage once. No LLM pricing, invented fields, legal-template redesign, extra outputs. Per-file preview + optional PDF + originals for all 4.

- 2026-12-09 | Naming + field keys: `201101`→`<NGAYTAO>01`. `NGAYTAO`=creation `DDMM`. `CUSTOMER_SLUG`. UPPERCASE Vietnamese keys. `MST_khach`→`MST_KHACH`; `TEN_KHACH`→`TENDAIDIEN_KHACH`. Replace generated `201101`, `201101/HĐMB`, `201101/BBBG`, DNTT `201101.HĐMB`. `<NGAYTAO>01`, `<NAM>`, contract slug, `TONGGIA_*` reuse generated shared values. Keep `HĐMB`.
  Rationale: consistent output + contract references. No silent rename `congtykhach`, `tencongty_khach`, `TENCONGTYKHACH`; verified aliases only. No invented data, template renames, auto slug conversion, or source-code renaming. Committed `201101` samples are references.

- 2026-12-09 | Preview/PDF renderer: cloud-neutral LibreOffice headless in Docker renders `.xlsx` + `.docx`→PDF. Reuse PDFs per-file preview + optional download + Download All. Verify sample rendering. No provider.
  Rationale: shared renderer. No custom PDF reimplementation, extra cloud service, separate PDF template, or separate PDF-only output. PDF optional; originals retained.

- 2026-12-09 | Clean templates: `sample/templates/{BG.xlsx,HDMB, DNTT,BBBG}` derived from the committed `sample/` references. `<NGAYTAO>01`, `<TENCONGTY_KHACH>`, `<MST_KHACH>`, `<NGAY>/<THANG>/<NAM>`; sample product/checklist rows blanked; originals stay reference-only.
  Rationale: user supplied the 4 files and approved `.xls`→`.xlsx` conversion and scrubbing. No invented product rows, prices, or template redesign.

- 2026-12-09 | Field precedence: `TENCONGTY_KHACH` overrides `CUSTOMER_SLUG` for contract refs and filenames. `NGAY`/`THANG` default to `NGAYTAO` (four digits, DDMM); `NAM` required.
  Rationale: user chose `TENCONGTY_KHACH` as the contract slug source; signature dates derive from the creation date without a second entry.

- 2026-12-09 | BBBG delivery table renders from pricequote lines (`THONG_TIN_SP`, `SO_LUONG`, `BAO_HANH`) with fixed `Tình trạng thiết bị`; no prices. `replace_bbbg_tinh_trang_thiet_bi` removed.
  Rationale: BBBG must list delivered equipment without a price table; the sample checklist rows cannot ship to a customer.

- 2026-12-09 | Scrubbed docx rows keep run formatting but may have no `<w:t>`; renderer appends a namespaced `<w:t>` to the first run. `NGAYTAO` not four digits fails before any output.
  Rationale: real blank template rows, not placeholder text; silent empty cells and malformed unnamespaced text are avoided.

- 2026-12-14 | Pricequote fill: copy `BG.xlsx`, rewrite sheet1 inline strings, one row per quote line (template rows 16-17), totals from `TONGGIA_QUANT`, shift rows/merges when line count differs. `TENNV_NV`/`SDT_NV` required; `Có giá trị đến` stays blank.
  Rationale: template file never edited in place; numeric cells keep template styles; no invented validity period or pricing rules. Pack returns BG first, then the 3 `.docx`.

- 2026-12-14 | `find_product` demo first: lexical `ModelProvider` over embedded `data/products.json` (8 Windows/Office records, placeholder `MS365-*`/`OFFICE-*`/`WIN11-*` SKUs). Returns max 3 `{sku, product_name, source_doc}`; no prose or pricing. `MODEL_PROVIDER=jev` fails fast until the endpoint contract and key are verified.
  Rationale: demo needs deterministic VN/EN matching now; real catalog import and Jev stay deferred, with no guessed API or invented prices. Added `serde_json` (catalog) and `unicode-normalization` (diacritic folding).

- 2026-12-14 | Real catalog: `data/products.json` mapped from `data/win-office.xlsx` (43 Windows/Office SKUs, `SOOF*`/`SOWI*`, `source_doc` row locators). The sheet has no price, discount, bundle or bonus-free columns, so no pricing rules were derived. Jev deferred: TypeSafe has no free tier or trial credit.
  Rationale: use the real SKUs and names instead of placeholders; keep `win-office.xlsx` reference-only; invent nothing for Step 4 pricing.

- 2026-12-15 | Free-first matching: BM25 term weighting in `LexicalProvider` (std collections only, no new crate). `MODEL_PROVIDER=lexical` stays default; `jev` fails fast since a TypeSafe key needs prepaid credit, and no limited-time Zen offer is a dependency.
  Rationale: Jev has no free tier or trial credit; the same `find_product` usage stays free, deterministic and offline until a paid key is provided.

- 2026-12-15 | Document delivery: each `POST /api/documents` renders into `<tmp>/ragchatbot-documents/<16-hex job>/` and returns `{name, url, pdf_url}`. `GET /api/documents/{job}/{file}` serves originals and `pdf/` files after hex-job, filename and canonical-path checks; slug/`NAM` reject separators, `..` and control chars.
  Rationale: browser-reachable previews/downloads without exposing a static directory; std-only job ids; generated output is never committed.

- 2026-12-15 | Quote schema: `src/quote.rs` `Quote { customer, lines }`; money is integer VND (`u64`), line discount is optional percent rounded down, totals are Rust-computed. `POST /api/documents` takes `{fields, quote, include_pdf}` and derives `DONG_BAO_GIA` + `TONGGIA_QUANT` from the quote. Promotions/bundles/bonus lines deferred (no rules in `win-office.xlsx`); `TONGGIA_TEXT` stays caller-supplied.
  Rationale: integer VND avoids float rounding; one Rust total rule; zero LLM pricing. No invented promotion rules or amount-in-words wording.

- 2026-12-15 | Frontend: two ribbon windows ("Find", "Quote & Documents"), notebook theme (cream paper, ink text, Patrick Hand headings, Be Vietnam Pro/Noto Sans body+inputs, inline-SVG wobbly borders, hard offset shadows). No router or state library. PDF previews are pack-wide (`include_pdf`) and embedded per file when present.
  Rationale: English labels with Vietnamese-safe input fonts; previews embed LibreOffice PDFs so the template fonts stay unchanged. Per-file PDF generation would need a backend change, so it is deferred.

- 2026-12-15: PDF previews keep the template fonts through LibreOffice. Times New Roman is substituted by Liberation Serif (metric-compatible), with DejaVu Sans for a few glyphs; `fonts-liberation` stays the only font package in the image.
  Rationale: no proprietary Microsoft font is added. The substitution was verified on the rendered HĐMB, DNTT, BBBG and BG PDFs, and no unexpected whole-document fallback appeared.

- 2026-12-16 | Quote validity: `Có giá trị đến` in `BG.xlsx` now renders the creation date (`<NGAY>/<THANG>/<NAM>`, same as `Ngày báo giá`), superseding the blank field. Catalog stays `data/win-office.xlsx` (reference-only) with no external price-list pricing.
  Rationale: user confirmed the validity equals the quote creation date; no separate expiration rule was invented.

- 2026-12-18 | Quote lines carry an optional `product_link`, editable in the Quote window with an "Add line" action so Find is not required. Links must start with `http://` or `https://`. The link stays in the quote payload and is not rendered into the document templates, which have no link field.
  Rationale: user asked for the field in the quote line. No template field was invented.

- 2026-12-18 | Product-link preview: `POST /api/product_preview` fetches http(s) links with SSRF guards (block private, loopback, link-local and mapped IPv6, pin DNS, no redirects, 10s timeout, 2 MB cap) and parses OG meta, JSON-LD price or pasted text. Rows are editable (name, price, qty default 1, warranty, link); Confirm All appends quote lines. No SKU/OS fields, no cache.
  Rationale: hacom.vn answers 403 through Cloudflare, so pasted content is the fallback. Price is prefilled but confirmed by the user. BG fields are not invented.

- 2026-12-18 | Product extraction: three endpoints (`extract-from-urls`, `parse-content`, `import-dom`), JSON-LD Product/offers then OG then DOM/text fallbacks, SKU from the URL slug, CORS limited to localhost, 127.0.0.1 and chrome-extension. Cache is in-memory (`BTreeMap` + `Mutex`) with `force_refresh`, not SQLite.
  Rationale: the repo is PostgreSQL-only with no schema or migrations, so SQLite would reverse a recorded decision and the cache is an optimization. No LLM sees raw HTML; BG gets no SKU/OS field.

- 2026-12-18 | Link reading on Cloudflare sites: `extension/` MV3 extension retries failed links in background browser tabs and imports the rendered DOM through `POST /api/products/import-dom`. Server fetch follows up to 5 SSRF-checked redirects in batches of 4, cache evicts oldest past 20 entries, failed rows fill name/SKU from `data/products.json`, and paste fallback accepts clipboard HTML/text.
  Rationale: hacom.vn, third-party proxies and headless browsers all hit Cloudflare 403/challenge; the user's browser session is the only reliable source. No challenge bypass is attempted.

- 2026-12-19 | POS inventory: `POST /api/inventory/sync` pulls paginated `TblInventorySerialOnhand` pages for branch 20 into a per-SKU in-memory snapshot (warehouses merged per SKU); `GET /api/inventory/lookup?sku=` reads it. Token precedence is request body, `Authorization: Bearer`, then `HACOM_POS_TOKEN` from env or `.env`; `.env` is gitignored and the token is never returned, logged or stored in snapshots.
  Rationale: POS API is the live stock/name source without hardcoding credentials; in-memory matches the existing cache pattern and avoids unplanned schema migrations. `Find` window hosts sync + SKU lookup.

- 2026-12-19 | Quote lines now carry `sku` instead of `product_link`. The Quote window hosts Inventory & SKU lookup: adding a SKU fills product name and caps quantity at synced on-hand stock; price and warranty stay editable because the POS inventory API supplies neither. The product-link panel is no longer mounted; its backend endpoints and extension remain available but unused by the UI.
  Rationale: the POS inventory is the reliable product/stock source. No price or warranty field was invented from an API that does not return them.

- 2026-12-19 | Replaced the warehouse inventory sync + snapshot with live HACOM POS `TblItem/search-sell?inv=2782&key={sku}` lookup (`inv=2782` = Gò Vấp). Exact `productCode` match returns `price` (fallback `webPrice`), `warranty`, `tons` stock and warehouse; `/api/inventory/sync` was removed. Token is still env/`.env` or transient `Authorization: Bearer`; the UI prefills price/warranty from POS and keeps them editable.
  Rationale: search-sell gives direct SKU lookup plus pricing and warranty without a 10-page sync, so the snapshot had no remaining caller. Fuzzy search results are filtered to exact product codes.

- 2026-12-19 | `POST /api/documents` errors return 400 instead of 200 text/plain; PDF preview failures keep the originals with `pdf_url: null` and log the cause.
  Rationale: a missing LibreOffice on Windows returned 200 text/plain `program not found` and crashed the UI's JSON parse; PDF previews are optional per the earlier decision.
