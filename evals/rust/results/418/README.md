# Does shorter Rust guidance change the result?

The original Rust skill and the Blood-style rewrite both scored **290/300**. The full rewrite delivered 39% fewer characters of guidance in this trial. Its agent took 11 seconds longer. With one fresh Astra High session per version, these results give no evidence of a time saving.

| Version | Cache | Relay | Ledger | Total | Session time | Guidance read |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 95 | 100 | 95 | 290 | 2m 33s | 35,479 characters |
| Blood-style main guide and docs | 95 | 100 | 95 | 290 | 2m 44s | 21,646 characters |

## What changed

The [main guide](../../../../skills/rust/SKILL.md) fell from 14,761 to 7,908 characters. The 11 references and 15 examples went from 13,090 to 9,861 whitespace-separated words outside fenced code blocks. All supporting code blocks stayed identical. The guides now lead with the operation, symptom or failing case.

Each agent opened four supporting files. Both read the testing guide, the storage guide and the failure injection example. The original run opened the allocation guide and the revised run opened the streaming example. The [session records](sessions.csv) count each complete file once, including the main guide. They exclude shell output, line numbers and repeated reads. The difference reflects both wording and file selection. Token counts were unavailable.

## Where the points went

- All six submissions passed independent checks in debug and release, formatting and Clippy. Each agent demonstrated a failing regression on each starter before fixing it. All submissions met the three blind review criteria.
- Each agent's tests caught 11 of 12 injected defects. Both missed the same [ledger defect](../../hard/ledger/mutations/undirected.rs). In one batch, reverse the endpoints of a transfer and reuse the receipt and amount. The second row must conflict. Testing a different amount alone can't distinguish the two directions.
- Each cache exceeded the read-heavy workload's 3,500,000-byte peak heap limit at 4,246,192 bytes. Both grew the answer vector from empty. The reference reserved for the number of reads and peaked at 2,359,520 bytes. The measured peak includes the returned answers.
- Both implementations met all six runtime thresholds. The slow-sink medians were 214 µs for the original and 215 µs for the rewrite. These are workload times, separate from the time the agents spent working.

See [scores by task](outcomes.csv) and [timing and heap measurements](workloads.csv). The same two misses across versions suggest testing output sizing and direction-sensitive retries on fresh problems.

## Method and limits

Run on 2026-12-30 Pacific time with seed 418 and Rust 1.99.1. Follow the [paired revision procedure](../../README.md#compare-two-versions-of-the-skill). The original used [c1fcd2f](https://github.com/hsyntax/skills/tree/c1fcd2f/skills/rust). The rewrite used [1a020a4](https://github.com/hsyntax/skills/tree/1a020a4/skills/rust). Both used identical agent metadata.

The two fresh GPT-6.3 Astra High sessions ran concurrently on one host. Each received a separate directory and the same explicit skill request, Cargo settings and task order. Host activity showed the assigned guide in full before the first edit. File access records and returned text confirmed the linked reads. The full snapshot hashes matched at blind review. Isolation relied on instructions on a host with a global skill installed. This trial measures explicit use. It has no unguided condition.

Session time runs from creation through the final reply, rounded to seconds. Builds overlapped with example verification. Task outcomes in one session are correlated. The runs cannot isolate timing effects from agent variation or machine load.

One reviewer per task scored shuffled sources without version or performance labels. The grader checked the reviewed source fingerprints. The original session's first grading attempt lacked a cached measurement dependency. Grading repeated on the unchanged submission after fetching it. Final timings used 28 samples per workload in alternating orders on one logical CPU. Small timing differences on a shared host are uncertain.
