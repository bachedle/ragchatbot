# State

## Milestone
Revised M3: clean templates, `.docx` rendering, and `.xlsx` pricequote fill are done. Quote schema + deterministic pricing remain. Previous checkpoint `b5501b1`.

## Completed
- Clean templates in `sample/templates`: `BG.xlsx`, `HDMB.docx`, `DNTT.docx`, `BBBG.docx`. Derived from the committed `sample/` references; originals untouched.
- `201101`→`<NGAYTAO>01`; contract slug `<TENCONGTY_KHACH>`; `MST_khach`→`MST_KHACH`; signature dates `<NGAY>/<THANG>/<NAM>`; sample product/checklist rows, `(MẪU)`, `(ĐÂY LÀ VI DỤ)` removed.
- Renderer reads `sample/templates`. `TENCONGTY_KHACH` overrides `CUSTOMER_SLUG`; `NGAY`/`THANG` default from `NGAYTAO`; `NGAYTAO` validated as four digits (DDMM).
- BBBG delivery rows render from pricequote lines with fixed `Mới 100% hoạt động tốt`; no BBBG price table. HĐMB table + total unchanged.
- Blank template rows get a namespaced `<w:t>` on render (scrubbed rows kept run formatting but no text node).
- `BG.xlsx` pricequote renderer copies the template, fills inline-string fields, replaces the 2 product rows with one row per quote line (totals row and merges shift when line count differs), and writes `TONGGIA_QUANT` into the total cell. `Có giá trị đến` stays blank.
- `POST /api/documents` returns the `.xlsx` first, then HĐMB/DNTT/BBBG `.docx`. `TENNV_NV` and `SDT_NV` are now required insert fields.
- Verified: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (7 passed), `git diff --check`. LibreOffice rendered the 3 `.docx` + generated `BG.xlsx`; BG output has correct lines/totals, blank validity, 2 pages at 612x792.

## Not implemented
- Quote schema; pricing engine; promotions/bundles/bonus lines.
- `BG.xlsx` `Có giá trị đến` is blank: quote validity period rule not decided.
- Shared insert-field webpage, per-file preview/PDF/Download All UI (M5).

## Blockers
- Real product/price list + 2-3 sample quotes (VN/EN).
- PostgreSQL host + TLS + backups; no cloud provider.

## Next
Define quote schema + deterministic pricing/promotions/bundles/bonus lines, then M5 UI. `.xlsx` fill and `.docx` rendering are done; run checks and commit this checkpoint.
