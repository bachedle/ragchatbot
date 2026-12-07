---
name: recall
description: Restore session context from docs/STATE.md, docs/DECISIONS.md, and recent git state; summarize in 5 bullets and wait for confirmation.
---

# Recall

Use at session start or when resuming work.

1. Read `docs/STATE.md` and `docs/DECISIONS.md`.
2. Run `git status -s && git log -n 5 --oneline`.
3. Summarize in exactly 5 bullet points:
   - Current state (milestone, what is done).
   - Constraints/rejected paths to avoid.
   - Next task (from STATE/PLAN).
   - Minimal files to touch.
   - Blockers/open questions (or "none").
4. Stop and wait for user confirmation before making changes.
