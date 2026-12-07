# State

## Milestone
M0 - Baseline docs/scaffolding. No application code (`99c8694` base).

## Completed
- `grill-me` (Q1-Q9), created `AGENTS.md`, `.opencode/skills/{recall,handover}/SKILL.md`, `docs/{DECISIONS,PLAN,STATE}.md`.
- Inspected `sample/201101.BG.AnhTHAILONG-20.HACOM.2026_LeHuuBach_20_7158.xls` (BIFF8 `.xls`, untracked).

## Touched files / key interfaces
- `AGENTS.md` | `.opencode/skills/{recall,handover}/SKILL.md` | `docs/{DECISIONS,PLAN,STATE}.md`. No app code yet.

## Next step
- Answer Q10-Q13, update `DECISIONS.md` & `PLAN.md`, commit M0 baseline, then `/new` -> `/recall` -> M1 (Rust/Axum/SQLite).

## Blockers / open questions
- Q10-Q13: `JEV` meaning (JSON assumed), free-text quote preview vs structured export split, `.xls` vs `.xlsx` output, free AI runtime.
- Inputs/repo: product/price list, 2-3 sample quotes (VN/EN), POS/auth/export details, whether to commit `sample/*.xls`.