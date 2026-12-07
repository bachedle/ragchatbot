# AGENTS.md

## Session Start & Context Guard
- Read ONLY `docs/STATE.md` and run `git log -n 5 --oneline`. Do not scan the repo unless the task requires it. Use `recall` skill for the 5-bullet handoff.
- If context grows heavy, a task spans multiple modules, or a session drifts: stop after the current step, run `handover`, commit, and suggest `/new` + `/recall`.

## Session End / Handover
- Use `handover` skill: update `docs/STATE.md` (<=50 lines: milestone, done+commit, touched files/interfaces, next step/blocker).
- Append new decisions/rejections to `docs/DECISIONS.md` (max 3 lines per entry, dated).

## Anti-Hallucination & Grounding
- Never guess file paths, symbol names, APIs, config keys, or test results—inspect actual files or command output first.
- State uncertainty explicitly when something is unverified; never invent requirements not in `docs/` or the prompt.

## Working Rules (`ponytail`)
- Smallest working diff, no over-engineering or speculative abstraction, strictly lock file edit scope.
- Prefer existing patterns; delete before adding. No new dependencies without recording the reason in `docs/DECISIONS.md`.
- Read before editing; never overwrite uncommitted user changes.

## Verification
- Run real verification commands (typecheck/lint/test/build) relevant to touched files before reporting done.
- Report exact commands and outcomes. If no tests exist yet, state so and run the closest real check.

## Pointers
- Plan: `docs/PLAN.md` | State: `docs/STATE.md` | Decisions: `docs/DECISIONS.md`
- Skills: `.opencode/skills/recall/`, `.opencode/skills/handover/`