# State

## Milestone
M1.5 - Web + PostgreSQL pivot. Implemented + verified in working tree; commit pending. No schema or migration.

## Completed
- Historical `3babf73` original M1. Scope revision already recorded in `docs/DECISIONS.md`.
- Backend: `rusqlite` removed; `sqlx` PostgreSQL `PgPool`; `DATABASE_URL`; `BIND_ADDR`. No schema.
- `GET /health` returns `ok`. `GET /` + assets served from `frontend/dist` using `tower-http ServeDir`.
- Embedded `static/index.html` removed. Minimal Vite + React + TypeScript in `frontend/`.
- Minimal cloud-neutral `Dockerfile`. `.dockerignore`. SQLite `.gitignore` entries replaced. No provider.
- Historical `.xlsx`, product matching, pricing, promotions, optional Jev requirements unchanged.

## Verification
- `cargo fmt --check` → pass.
- `cargo test` → 1 passed, 0 failed.
- `cargo clippy -- -D warnings` → pass.
- `cargo clippy --all-targets -- -D warnings` → pass.
- `cd frontend && npm run build` → pass.
- Live `GET /health`, `GET /`, built `/assets/*.js` → pass; PostgreSQL connection succeeded.
- `docker build -t ragchatbot-m1p5-check .` → pass.
- `git diff --check` → pass.

## Touched files / key interfaces
- `Cargo.toml`, `Cargo.lock`, `src/main.rs`, `.gitignore`, `frontend/`, `Dockerfile`, `.dockerignore`.
- `static/index.html` deleted. `docs/PLAN.md`, `docs/STATE.md` updated.
- `Config { bind_addr, database_url }`; `app()`, `health()`. `Config.db_path`, `DATABASE_PATH`, SQLite artifacts removed.

## Next step
- Finish + commit M1.5. Then implement revised M3: shared insert fields; `<NGAYTAO>01`; HĐMB + DNTT + BBBG `.docx`; price table + totals; per-file preview + optional PDF. Keep `find_product`, `.xlsx`, pricing, promotions, lexical matching, optional Jev unchanged.

## Blockers / open questions
- Clean BG `.xlsx` + HĐMB + DNTT + BBBG `.docx`; verified field map + aliases + inserted fields; rendered sample. Original `.xls` + `.docx` are references only.
- Real product/price list; 2-3 sample quotes VN/EN; sample output verification.
- PostgreSQL host + TLS; backup details. No cloud provider.
