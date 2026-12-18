# State

## Milestone
`find_product` runs on the real Windows/Office catalog mapped from `data/win-office.xlsx`. The two-window UI is verified end to end in a headless browser. Real price list, pricing rules and Jev remain.

## Completed
- Clean templates in `sample/templates`: `BG.xlsx`, `HDMB.docx`, `DNTT.docx`, `BBBG.docx`. Derived from the committed `sample/` references; originals untouched.
- `201101`→`<NGAYTAO>01`; contract slug `<TENCONGTY_KHACH>`; `MST_khach`→`MST_KHACH`; signature dates `<NGAY>/<THANG>/<NAM>`; sample product/checklist rows, `(MẪU)`, `(ĐÂY LÀ VI DỤ)` removed.
- Renderer reads `sample/templates`. `TENCONGTY_KHACH` overrides `CUSTOMER_SLUG`; `NGAY`/`THANG` default from `NGAYTAO`; `NGAYTAO` validated as four digits (DDMM).
- BBBG delivery rows render from pricequote lines with fixed `Mới 100% hoạt động tốt`; no BBBG price table. HĐMB table + total unchanged.
- Blank template rows get a namespaced `<w:t>` on render (scrubbed rows kept run formatting but no text node).
- `BG.xlsx` pricequote renderer copies the template, fills inline-string fields, replaces the 2 product rows with one row per quote line (totals row and merges shift when line count differs), and writes `TONGGIA_QUANT` into the total cell. `Có giá trị đến` carries the creation date (`NGAY/THANG/NAM`).
- `POST /api/documents` renders into a job folder and returns `{name, url, pdf_url}`; `GET /api/documents/{job}/{file}` serves originals and PDFs with traversal checks. `TENNV_NV` and `SDT_NV` are required insert fields.
- `find_product` in `src/find_product.rs`: lexical `ModelProvider` with BM25 term weighting (std only), VN/EN diacritic folding, max 3 `{sku, product_name, source_doc}` over `data/products.json` (43 real SKUs from `data/win-office.xlsx`). `POST /api/find_product`; `MODEL_PROVIDER=lexical` default, `jev` fails fast (paid key). No prose or pricing.
- `Quote` in `src/quote.rs`: typed customer + line items (name, optional SKU, qty, unit price, optional discount percent, optional warranty) with deterministic `u64` VND totals, `DONG_BAO_GIA` mapping, and insert-field mapping. `POST /api/documents` takes `{fields, quote, include_pdf}`; discount rounds down; SKUs are validated. Promotions/bundles/bonus lines deferred, the real sheet has no rules.
- Two-window UI in `frontend/`: notebook ribbon ("Find", "Quote & Documents", collapses under 768px), product cards, line table with qty/price/discount/totals, customer + document fields, PDF previews, Download All, sticky total strip.
- Product extraction: `src/product_link.rs` with `POST /api/products/extract-from-urls` (guarded fetch, in-memory cache, `force_refresh`), `/parse-content` (HTML or text) and `/import-dom` (CORS for localhost and chrome-extension). Rows carry `source_type`, `sku` from the URL slug, name, price, warranty, `http_status`, `needs_manual_or_paste`. The old Quote-window product-link panel is unmounted/removed; backend endpoints and extension remain available but unused by the UI.
- Cloudflare link reading: `extension/` (MV3, load unpacked) bridges localhost app pages to background tabs to capture blocked product DOMs, imported via `/import-dom`. Server fetch follows SSRF-checked redirects in batches of 4, caps cache at 20, and fills failed row names from `data/products.json`. No longer mounted in the UI after the SKU inventory switch.
- POS SKU lookup: `src/inventory.rs` calls HACOM POS `search-sell?inv=2782&key={sku}` live via `GET /api/inventory/lookup?sku=` (no sync/snapshot). It matches the exact product code case-insensitively and returns product name, unit, `price` (fallback `webPrice`), `warranty`, `tons` stock, and warehouse. Token comes from `Authorization: Bearer` (transient UI input) or `HACOM_POS_TOKEN` in env/`.env` (gitignored; `.env.example` added) and is never returned or logged. Quote window "Inventory & SKU lookup" prefills price and warranty from POS (still editable), caps quantity at Gò Vấp stock, and adds the SKU line to the quote. The old warehouse `POST /api/inventory/sync` endpoint was removed.
- Quote lines carry optional `sku` (replacing `product_link`); quantity is capped in the UI at the POS on-hand stock for inventory-added lines. Backend validates SKU characters/length; `max_quantity` is UI-only and ignored by the server.
- Headless E2E (Playwright + Chromium against the live Axum server and PostgreSQL): 3 product cards, add to quote, 4 generated documents with embedded PDF previews, one real download plus Download All of the 4 originals, zero console errors. `npm run build` passes.
- PDF font check: templates name Times New Roman; rendered PDFs use Liberation Serif (metric-compatible substitute) plus DejaVu Sans for a few glyphs. Expected, since Times New Roman is not installed and the image ships `fonts-liberation`.
- `POST /api/documents` errors return 400 (not 200 text); when LibreOffice/PDF conversion fails, originals are still returned with `pdf_url: null` and the reason is logged (verified on Windows without LibreOffice).
- Verified: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (53 passed), `npm --prefix frontend run build`, `git diff --check`. LibreOffice rendered the 3 `.docx` + generated `BG.xlsx` in Docker/verified earlier; BG output has correct lines/totals, filled validity date, 2 pages at 612x792.

## Not implemented
- Automated catalog import (M2): `data/products.json` is mapped from `data/win-office.xlsx` by a one-shot script; the sheet stays reference-only.
- Pricing, discount, bundle or bonus-free rules: none exist in `win-office.xlsx`, so none were derived. `MODEL_PROVIDER=jev` adapter needs a paid key. Quote schema; pricing engine; promotions/bundles/bonus lines.
- Import/upload screen for price lists and docs (M2/M5).

## Blockers
- Real price list + 2-3 sample quotes (VN/EN). Product catalog is now imported from `data/win-office.xlsx`.
- PostgreSQL host + TLS + backups; no cloud provider.

## Next
Deploy: build `frontend/dist`, run the Docker image with `DATABASE_URL` and optional `BIND_ADDR`/`MODEL_PROVIDER` (default `127.0.0.1:8080`/`lexical`), and provision PostgreSQL with TLS and backups. Product gaps: real price list; optional catalog import and Jev adapter.
