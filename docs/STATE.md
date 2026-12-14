# State

## Milestone
Revised M3 partial, checkpoint committed locally (`feat: add clean templates and docx document rendering`). M1.5 was `dd4f242`. Clean templates + `.docx` rendering verified; `.xlsx` fill + pricing remain.

## Completed
- Clean templates in `sample/templates`: `BG.xlsx`, `HDMB.docx`, `DNTT.docx`, `BBBG.docx`. Derived from the committed `sample/` references; originals untouched.
- `201101`→`<NGAYTAO>01`; contract slug `<TENCONGTY_KHACH>`; `MST_khach`→`MST_KHACH`; signature dates `<NGAY>/<THANG>/<NAM>`; sample product/checklist rows, `(MẪU)`, `(ĐÂY LÀ VI DỤ)` removed.
- Renderer reads `sample/templates`. `TENCONGTY_KHACH` overrides `CUSTOMER_SLUG`; `NGAY`/`THANG` default from `NGAYTAO`; `NGAYTAO` validated as four digits (DDMM).
- BBBG delivery rows render from pricequote lines with fixed `Mới 100% hoạt động tốt`; no BBBG price table. HĐMB table + total unchanged.
- Blank template rows get a namespaced `<w:t>` on render (scrubbed rows kept run formatting but no text node).
- Verified: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` (6 passed), `git diff --check`. LibreOffice rendered the 3 rendered `.docx` + `BG.xlsx` to PDF; HĐMB/BBBG PDFs contain the rendered product line.

## Not implemented
- `.xlsx` pricequote fill/rendering; quote schema; pricing engine; promotions/bundles/bonus lines.
- `BG.xlsx` `Có giá trị đến` is blank: quote validity period rule not decided.
- Shared insert-field webpage, per-file preview/PDF/Download All UI (M5).

## Blockers
- Real product/price list + 2-3 sample quotes (VN/EN).
- PostgreSQL host + TLS + backups; no cloud provider.

## Next
Fill `BG.xlsx` (plus `TENNV_NV`/`SDT_NV` fields), then quote schema + deterministic pricing. Then M5 UI. Run checks; commit that next checkpoint when done.
