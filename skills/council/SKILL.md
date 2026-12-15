---
name: council
description: Run a council review in T3 Code when requested. Fix verified issues until Opus and Neon are both satisfied.
---

# Council

Confirm these defaults with `orchestrator_capabilities` once per thread.

| Provider | Model | Option |
| --- | --- | --- |
| `claudeAgent` | `claude-opus-5-5` | `effort=high` |
| `antigravity` | `gemini-4-neon` | `thought_level=high` |

1. Launch fresh `delegate_task` reviews in parallel on the shared checkout. Give both the same read-only brief with the goal, diff scope, original findings, and check results. Ask each for actionable issues with locations and impact, or an explicit “satisfied.”
2. Wait for both before editing. Verify findings against the code, fix confirmed issues within scope, and run relevant checks.
3. Repeat until both are satisfied with the same revision. Include prior findings, fixes, and reasons for rejecting suggestions in each new brief.

If a reviewer is unavailable or a disagreement stalls, report the blocker without substituting reviewers.

Summarize fixes, checks, and both verdicts in chat.
