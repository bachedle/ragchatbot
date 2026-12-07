---
name: handover
description: Verify build/test, sync STATE.md, PLAN.md, and DECISIONS.md, and prepare git commit before push or /new
---

# Handover

Run at task end, before `git push`, or before `/new`.

1. Verify & gather facts: run relevant verification commands (`cargo check` / `cargo test` / lint) if code changed (do not proceed if broken), then run `git status -s` and `git log -n 5 --oneline`.
2. Update `docs/PLAN.md`: mark completed tasks `[x]` and current task `[~]`.
3. If any architectural decision or rejected approach was made, append to `docs/DECISIONS.md` (max 3 lines per entry: `YYYY-MM-DD | decision | rationale`).
4. Rewrite `docs/STATE.md` (strictly <=50 lines, no history fluff) with:
   - Milestone
   - Completed tasks + commit hash (or "uncommitted")
   - Touched files / key interfaces
   - Next step
   - Blocker / open questions
5. Report updated files, show `git status -s`, and propose the exact `git add` + `git commit` command (or run it if explicitly requested).