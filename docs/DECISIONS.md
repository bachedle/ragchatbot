# Decisions

Format: `YYYY-MM-DD | decision | rationale`. Max 3 lines per entry.

- 2026-12-07 | Memory & workflow: file-backed state (`AGENTS.md`, `docs/STATE.md`, `docs/DECISIONS.md`, `docs/PLAN.md`) + `/recall` & `/handover` skills + `ponytail` discipline.
  Rationale: keeps OpenCode sessions lightweight, survives `/new` and Codespace resets, and prevents context bloat. Rejected: relying on long chat history or full-repo scans.

- 2026-12-07 | Product: quote-first tool; chat is lookup-only and terse (top 3 viable products, product-name-first, minimal prose). Quote preview may be free text; exported quote must follow the Excel template.
  Rationale: user wants fast quoting, not a chatty bot. RAG decides "which product fits need"; pricing/promo/bonus/free items are deterministic rules applied automatically (e.g. bonus item = free line), never LLM-invented.

- 2026-12-07 | Scope: MVP recommends Windows/Office by need (English UI; Vietnamese input accepted). Long-run catalog = everything sold; design data model/import to extend beyond 2 categories.
  Rationale: confirmed now vs later. RAG covers product-fit/policy lookup with citations; no promo explanation in RAG output.

- 2026-12-07 | Stack/deploy: Rust (Axum) backend + web UI + SQLite, packaged as local Windows exe/installer; same code deployable to server later. Single-user local now; auth/team/multi-tenant deferred.
  Rationale: local-first, simple ops, portable. No login in MVP; plan seam for future sharing/sale.

- 2026-12-07 | Ingestion: phase 1 = manual entry, product-link fetch, Excel/CSV/PDF/Word import. Phase 2 = crawler/POS sync (needs URL/auth/permission). Build ingestion behind a common interface.
  Rationale: crawler/POS is risky/unknown; import/link delivers value now.

- 2026-12-07 | AI: prefer free/cheap setup; model must return structured product picks (product name/SKU/reason) not long text. Provider behind a swappable trait; local embeddings/Python-finetune path kept open. (OPEN: "JEV" baseline = JSON? which free provider/model?)
  Rationale: user needs product names; cost/free priority; future self-host/fine-tune.

- 2026-12-07 | Excel: use sample `sample/201101.BG.AnhTHAILONG-20.HACOM.2026_LeHuuBach_20_7158.xls` as reference. Filename pattern `201101.BG.<CUSTOMER_NAME>-20.HACOM.<YEAR>_<SELLER>_20_<ID>` (seller LeHuuBach, id 7158). (OPEN: keep legacy .xls vs produce .xlsx; confirm template fields.)
  Rationale: user-provided template is source of truth; .xls is BIFF8 (legacy) so write strategy needs confirmation.

- 2026-12-07 | Rejected for MVP: chatbot-computed prices/promotions, crawler/POS-first, mandatory auth/multi-tenant, strong/paid-only model, Tauri-first, full RAG over every sales topic.
  Rationale: smallest working diff; defer risky/unspecified pieces.