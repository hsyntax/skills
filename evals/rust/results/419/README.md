# Which Rust references did agents use before editing?

One fresh Astra High agent used the [original skill](https://github.com/hsyntax/skills/tree/c1fcd2f/skills/rust). Another used the [revised guide and supporting docs](https://github.com/hsyntax/skills/tree/7c21e20/skills/rust). The revised agent consulted the request identity example before the ledger change and caught a reversed transfer. It also read the output sizing example, yet still exceeded the cache heap limit.

| Measure | Original | Revised |
| --- | ---: | ---: |
| Targeted files read for the current task before editing | 3 | 7 |
| Additional targets available from earlier tasks | 4 | 6 |
| Targeted files missed | 6 | 0 |
| Distinct supporting files read | 4 | 8 |
| Characters in the main guide and opened files | 37,549 | 45,551 |
| Session time | 2m 13s | 2m 18s |
| Independent task checks passed in both profiles | 3/3 | 3/3 |
| Defects caught by submitted tests | 10/12 | 12/12 |
| Heap budgets met | 5/6 | 5/6 |
| Runtime thresholds met | 6/6 | 6/6 |
| Score | 240/300 | 280/300 |

## How to read the counts

The operator selected 13 task and file combinations before launch. A file can matter for several tasks. The same storage advice, for example, is relevant to both the cache and the ledger. Availability before the first edit rose from 7/13 to 13/13. A prior read shows the text was available. It cannot establish that the agent applied it.

| Task | Original, fresh + earlier | Revised, fresh + earlier | Score, original → revised |
| --- | ---: | ---: | ---: |
| Cache | 2 + 0 of 3 | 3 + 0 of 3 | 75 → 95 |
| Relay | 1 + 2 of 5 | 2 + 3 of 5 | 85 → 100 |
| Ledger | 0 + 2 of 5 | 2 + 3 of 5 | 80 → 85 |

Each agent also read the general testing guide. Neither had late or unplanned reads. No read was judged unnecessary. One command counted lines in five files and returned the contents of only one. Only the returned file counted. The [reference audit](references.csv) links each target to a specific measurement. Several files can point to the same result.

## What changed in the submissions

- **Cache** — The original test evicted an entry before checking whether a rejected replacement preserved it. The revised test exposed that defect. Both solutions grew a vector from empty. Peak live memory on the read-heavy workload was 4,180,768 and 4,246,192 bytes respectively, above the 3,500,000-byte limit. Measuring a long write trace alone misses this case.
- **Relay** — Both caught all four injected faults. The original tests checked output bytes at completion. The revised tests also checked partial progress during stalls, earning the reliability points.
- **Ledger** — Only the revised agent read the durability guide and store example. Its tests varied individual fields and reversed the endpoints with the same ID and amount. Both agents used aliases already present in the first batch when testing a later retry. Neither proved that a new spelling would work across calls.

Of the 40-point difference, 10 came from mutation tests and 30 from blinded reliability review. The cache rejection test affects both. All six submissions passed formatting and Clippy. No points depend on opening a file.

## Method and limits

Run on 2026-12-30 Pacific time. Trial 419 repeated seed 418 to keep the cache, relay and ledger order from the [previous experiment](../418/README.md). Each agent had a fresh session, separate directory, identical explicit guidance request and the same Cargo settings. The host had a global Rust skill. Instructions directed each agent to its own snapshot. Both complete guides and supporting files matched the returned text. Timing covers session creation through final reply on a shared host. Token counts were unavailable.

The first edit includes writing tests. The operator used host activity to identify returned files and their order relative to edits. Reviewers saw shuffled source and test copies with no condition or performance labels. One reviewer scored both submissions for each task. See the [session records](sessions.csv), [score breakdown](outcomes.csv) and [activity protocol](../../ACTIVITY.md#interpret-reference-use).

The agents ran Rust 1.99.1. The [original timings](workloads.csv) and [stable Rust 1.101.0 replay](stable-workloads.csv) each used 28 samples per workload with alternating order on one logical CPU. The replay applied the same source and tests to the updated starters. Source fingerprints and all six scores matched. The replay used the original reviews.

This pair measures explicit guidance. The main guide and examples changed together. Agent variation, reviewer judgment and machine load can also change the result. A single pair cannot establish how much any individual read helped.
