---
name: prod-release
disable-model-invocation: true
description:
  Summarise changes between origin/main and origin/dev as short, user-focused
  release notes for Slack
---

# Prod Release

1. Run `git fetch origin -q && git log origin/main..origin/dev --oneline`.
2. Where a commit subject doesn't make the user impact clear, check which files
   it touched with `git show --stat <sha>`.
3. Leave out any commit that a later commit in the range reverts, and the revert
   itself.
4. Output the release notes in the exact format below.

## Format

Output *only* the message, inside a single fenced code block so it can be copied
as is. Use Slack mrkdwn, not GitHub markdown:

- Bold is `*text*`, never `**text**`.
- Bullets use `•`, never `-` or `*`.
- No `#` headings and no `[text](url)` links.
- Use the section emoji and titles exactly as they are in the template.

```
:rocket: *Prod release*

:mega: *What's new*
• *<Feature name>:* <one-sentence description of what users can now do>

:computer: *Web*
• <user-facing change>

:keyboard: *CLI / Agent skill*
• <user-facing change>

:gear: *Workflows & enrichment*
• <change in how workflow nodes or providers behave>

:wrench: *Backend / internal*
• <short, high-level summary>
```

## Rules

- *What's new* lists only the headline new features: new capabilities,
  integrations, nodes, or something that used to be behind a flag and is now
  on for everyone. Each one gets a bold name and one sentence.
- Don't repeat a feature from *What's new* in the sections below it.
- Group the remaining changes by where users notice them: `Web`, `CLI / Agent
  skill` (including MCP), or `Workflows & enrichment`.
- *Backend / internal* covers changes users don't see (persistence, scheduling,
  performance, tests, CI). Merge related commits into one bullet, and use 4
  bullets at most.
- Leave out any section that would be empty.
- Write each bullet as one short line about what changed for the user. Don't
  include PR numbers or commit hashes.
- After the code block, add one line only if there is something to flag, such
  as commits you left out or impact you couldn't confirm.
