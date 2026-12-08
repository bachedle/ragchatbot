# State

## Milestone
M1 - Rust/Axum/SQLite skeleton. Code complete and verified; commit `feat: add Rust server skeleton` local, unpushed.

## Completed
- M0 pushed through `5e3f0c3`.
- Created `Cargo.toml`, `src/main.rs`, `static/index.html`, `.gitignore`; `Cargo.lock` generated.
- Deps: `axum 0.8.9`, `tokio 1.54.1` (macros, net, rt-multi-thread), `rusqlite 0.43.0` (bundled).
- `GET /health` returns `ok`; `GET /` returns embedded `static/index.html`. One SQLite connection opened at startup; no schema.
- One test: `tests::health_returns_ok`.
- Verification: `cargo fmt --check`, `cargo test` (1 passed), `cargo clippy --all-targets -- -D warnings` all pass.
- Live: server on `127.0.0.1:8080`; `/health` = `ok`, `/` = placeholder HTML, `ragchatbot.db` created; DB artifacts removed after check.
- Toolchain: rustc/cargo 1.100.1, clippy 0.1.100, rustfmt 1.11.0 at `$HOME/.cargo/bin`.

## Touched files / key interfaces
- New: `Cargo.toml`, `Cargo.lock`, `src/main.rs`, `static/index.html`, `.gitignore`.
- Interfaces: `Config { bind_addr, db_path }`, `AppError`, `AppResult<T>`, `app()`, `health()`, `index()`.
- Docs updated: `docs/DECISIONS.md`, `docs/PLAN.md`.

## Next step
- Commit app files + docs as `feat: add Rust server skeleton`. Then M2 catalog schema and import.

## Blockers / open questions
- Clean `.xlsx` template + verified field map; real product/price list; 2-3 sample quotes VN/EN.
- Phase 2 POS/website + permission details deferred. No verified TypeSafe free/trial credits.
