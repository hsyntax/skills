---
name: council
description: Run a council review in T3 Code when requested. Fix verified issues until every selected reviewer is satisfied.
---

# Council

Use exactly the reviewers the user names for this run. If they ask to add or replace a reviewer, apply that change to the defaults. With no names, use these defaults.

| Provider | Model | Option |
| --- | --- | --- |
| `claudeAgent` | `claude-opus-5-5` | `effort=high` |
| `antigravity` | `gemini-4-neon` | `thought_level=high` |

Use `orchestrator_capabilities` once per thread to resolve names like Fable or Astra 6.3 and each provider’s effort setting. Default to High unless specified. Clarify ambiguous names. Keep the same selection across rounds.

1. Launch one fresh, read-only review per model in parallel on the shared checkout. Follow T3’s routing rules for native subagents and `delegate_task`. Give everyone the same goal, diff scope, original findings, and check results. Ask for actionable issues with locations and impact, or an explicit “satisfied.”
2. Wait for all reviews before editing. Verify findings against the code, fix confirmed issues within scope, and run relevant checks.
3. Repeat until every reviewer is satisfied with the same revision. Include prior findings, fixes, and reasons for rejecting suggestions in each new brief.

**Fight scope creep.** Never add tests or helpers just to chase nits or higher scores. If review changes start to increase the size of the PR meaningfully, stop immediately and check with the user.

If a reviewer is unavailable or a disagreement stalls, report the blocker without substituting reviewers.

Summarize fixes, checks, and each reviewer’s verdict in chat.
