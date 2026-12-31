# Rust skill comparison on Astra High and Neon High

Each verified session passed all three independent contracts in both profiles, all six runtime thresholds, formatting and Clippy. Each row compares one fresh session per version. These small samples show what happened in these runs. They cannot establish a model ranking or a repeatable gain.

| Verified pair | Original | Revised | Difference | Defects caught | Heap budgets met | Elapsed time |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Astra High | 260/300 | 295/300 | +35 | 11 → 11 of 12 | 5 → 6 of 6 | 122 → 143 s |
| Neon High | 275/300 | 285/300 | +10 | 11 → 12 of 12 | 5 → 6 of 6 | 356 → 412 s |

The [task scores](outcomes.csv) include 30 points per task for blind review. The revised Astra tests earned 15 additional points for checking intermediate progress during I/O stalls and 15 for distinguishing aliases across calls. Both Neon runs left input position during a blocked write unchecked. Each model gained five points on the cache heap budget. Neon also gained five for the reversed transfer.

The first Neon pair scored **265 → 255**. The host retained only the tail of each guide read, so this pair is reported separately. Its change in the opposite direction illustrates why a single pair is weak evidence.

The [follow-up replay](replay.md) checks all six saved submissions with an unscored relay probe and a matched ledger control. It also reports two fresh relay-only sessions.

## What the tests distinguish

- **Cache sizing** — With the revised guide, Astra counted reads before allocating the result vector. Peak live bytes on the read-heavy workload fell from 4,246,192 to 2,359,520, below the 3,500,000-byte limit. Neon also counted reads first in the verified revised run. Its peak fell from 3,588,128 to 1,572,896 bytes.
- **Transfer direction** — The revised Astra tests reversed a transfer in another call. The [injected defect](../../hard/ledger/mutations/undirected.rs) only affects two rows in the same call that use exactly reversed account spellings, the same receipt and the same amount. Both Astra suites passed against this defect. The verified revised Neon test used the same receipt for two opposite transfers in one batch. In isolation it failed with the defect and passed with the same wrapper and an unchanged transfer.
- **A false positive** — In the first Neon pair, the revised agent read the new standard library example and used `DropGuard` to roll back receipt inserts. Its tests failed against all 12 mutations. Only the allocation test failed against the reversed-transfer mutation. A control that kept the wrapper's batch copy and lookup table but left each transfer unchanged triggered the same failure, 16 allocations on a replay that expected zero. The recorded score includes the five points from the fixed rubric. This test provides no evidence that the suite detects the direction error.

## Method

The [original guide and supporting files](https://github.com/hsyntax/skills/tree/c1fcd2f/skills/rust) and the revised snapshot were explicitly assigned to separate fresh sessions. The host had a global skill installed. Every session was directed to its private copy. The [session records](sessions.csv) identify the snapshots by digest. The experiment measures explicit use. It cannot establish automatic activation.

The [paired run](../../README.md#compare-two-versions-of-the-skill) used seed 444. Each session worked through cache, relay and ledger in that order on stable Rust 1.101.0. The host trace clipped the start of both Neon guide reads. The first pair appears separately as `neon-first`. For the repeat, seed 439 reproduced the same order and assignments. Both fresh Neon sessions received the same extra instruction to read the guide in separate 30-line chunks.

The verified guide reads matched the complete main file before editing. The supporting file list counts confirmed reads. Timing covers session creation through the final reply on a shared host. Token and cost data were unavailable. Each session used a single context for all three tasks, so its results are correlated.

One Astra High reviewer per task applied the rubric to all six independently shuffled source and test copies without model, condition or performance labels. The grader verified source fingerprints. The [workload measurements](workloads.csv) used 28 optimized samples per workload and submission, alternating order on one logical CPU with the reference.

### Reproduce the evaluated snapshot

The revised snapshot predates the separate work amplification change and the follow-up edits from Gemini Carbon's review. Reconstruct it in an empty directory from the repository root and compare the digest with [sessions.csv](sessions.csv).

```sh
snapshot=$(mktemp -d)
git archive a186c45 skills/rust | tar -x -C "$snapshot"
git diff 2f18de7^ 2f18de7 -- skills/rust | (cd "$snapshot" && git apply -R -)
```
