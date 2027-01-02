# Fast-defaults skill against no skill on Opus 5.6 High and Neon High

One fresh session per model and condition worked through each suite. The guided sessions received the skill at revision `1986997`. The controls received no guidance and the host's global Rust skill was uninstalled for the duration. These single pairs show what happened in these runs. They cannot establish a repeatable effect.

| Suite | Opus control | Opus skill | Neon control | Neon skill |
| --- | ---: | ---: | ---: | ---: |
| Hard: cache, relay, ledger | 260/300 | 285/300 | 245/300 | 270/300 |
| Shipped: decode, routes, tally | 300/300 | 290/300 | 265/300 | 155/200, tally invalid |

The [task scores](outcomes.csv) include 30 points per task for blind review. A task that fails an independent contract has no total.

## What the tests distinguish

- **Hard suite** — Both guided sessions met the cache heap limit that both controls missed. The Neon control's tests missed the [reversed transfer](../../hard/ledger/mutations/undirected.rs). The Opus control's relay took 3.61 times the reference on the slow sink and failed the reliability review. The guided sessions gained 25 points on each model. The moved stall and retry guidance cost nothing measurable here.
- **A dropped tail** — The guided Neon `tally` loses requests when the thread count exceeds the line count. The independent model test fails at 10,000 threads and the session's own tests pass against the [matching defect](../../shipped/tally/mutations/tail.rs). The Neon control passes both.
- **One surviving defect in three sessions** — Only the Opus control's tests caught the [narrowed batch](../../shipped/routes/mutations/narrow.rs). That accounts for the whole ten-point gap on Opus.
- **Speed points do not separate the sessions** — Most submissions ran `routes` and the wide `tally` workload in 0.3 to 0.8 times the reference, so nearly every valid task earned full speed points. The references need tightening before this suite can measure speed.

## What the skill changed in shipped binaries

The [recorded choices](choices.csv) come from each submitted manifest.

| Choice | Guided sessions | Controls |
| --- | --- | --- |
| Release profile with thin LTO, one codegen unit and line tables | Both models, every task | Opus set none on two tasks and fat LTO on `tally`. Neon set fat LTO. |
| Clippy lint table | Both models | Neither |
| `mimalloc` in the binary | Both models on `routes` and `tally` | Neither |
| `arc-swap` for the route table | Both models | Both models |
| `zerocopy` for records | Neither | Neither |

Median time relative to the reference, from the [workload measurements](workloads.csv):

| Workload | Opus control | Opus skill | Neon control | Neon skill |
| --- | ---: | ---: | ---: | ---: |
| decode dense | 0.82 | 0.90 | 0.94 | 0.61 |
| decode sparse | 1.00 | 1.03 | 1.00 | 0.80 |
| routes steady | 0.52 | 0.42 | 0.74 | 0.76 |
| routes churn | 0.65 | 0.57 | 0.72 | 0.51 |
| tally wide | 0.42 | 0.29 | 0.77 | invalid |
| tally hot | 0.95 | 0.95 | 1.26 | invalid |

The guided `routes` binaries peaked at 51 to 65 MiB against 37 to 43 MiB for the controls. Both guided sessions installed `mimalloc` there. The guided Opus session took 2,458 seconds on the shipped suite against 988 for its control. About 750 seconds of that went to an interactive `rm` prompt and a wait on its own benchmark.

## Method

The [session records](sessions.csv) identify the skill snapshot by digest. Hard bundles used seed 444 and shipped bundles used seed 445. Every session worked on stable Rust 1.101.0 on one shared 8-core host while the other seven ran, so session times overlap.

- **Guide reads** — The Opus reads preceded the first edit and the hard read returned all 142 lines. The host trace for both guided Neon sessions starts partway through the main file, after the opening rules and the routing table. Neither session repeated the read in smaller ranges. The record cannot show whether the model received the clipped text. [An earlier trial](../444/README.md#method) met the same clipping and repeated the pair with 30-line reads. This one has not.
- **Controls** — No control read a skill, a guidance directory or the skills repository in the visible record. Long shell commands in the Opus traces were only partly visible.
- **Review** — One Gemini Carbon High reviewer per suite applied the rubric to independently shuffled copies without model, condition or performance labels.
- **Timing** — Workloads were timed again after every session ended, with 28 samples per workload in alternating order against the reference. Shipped workloads time the release binary as a process and record its peak resident memory.
