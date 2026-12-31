# Blocked writes and reversed transfers

## Saved submissions

We regraded the relay and ledger sources from [all six sessions](README.md) on Rust 1.101.0. The [source fingerprints and results](diagnostics.csv) match the submissions in [the original score breakdown](outcomes.csv). These are new checks on frozen tests. The published scores stay unchanged.

| Session | Relay read-ahead | Reversed transfer in one batch |
| --- | --- | --- |
| Astra, original | No byte available | Missed |
| Astra, revised | No byte available | Missed |
| Neon, first original | Read went undetected | Missed |
| Neon, first revised | Read went undetected | Allocation failure only |
| Neon, verified original | No byte available | Missed |
| Neon, verified revised | Read went undetected | Caught |

**Relay.** The [probe](../../hard/relay/read-ahead.rs) attempted an early read during a blocked write in every suite. Three suites let it consume a byte and replay it later without any failure. In the others the attempt yielded no byte. Those runs cannot tell us whether a cursor check would catch actual movement. Both the reference tests and independent contracts caught the probe. Removing just the cursor assertion from the reference let the same defect through.

**Ledger.** The first revised Neon suite failed the same allocation assertion with the reversed-transfer fault enabled and disabled. The [matched control](../../README.md#check-for-false-positives-and-missed-stalls) removes those five points on replay. The verified revised Neon suite also failed an allocation check both ways, but its separate same-batch conflict test failed only with the fault enabled. It keeps the credit. The other four suites missed the reversal.

## Fresh relay sessions

We gave one fresh Astra High agent and one fresh Neon High agent the unchanged [relay prompt](../../hard/relay/prompt.md) and an explicit local copy of the [revised skill](https://github.com/hsyntax/skills/tree/10c85d9/skills/rust). Both worked on relay alone. The original sessions handled three tasks. This follow-up measures the specific behavior and does not produce a new score out of 300.

Both agents read the entire main guide, the streaming example and the failure-injection example before editing. Their private skill snapshots matched the same digest. Both passed the independent contracts in debug and release, caught all four scored mutations, met both heap budgets and passed formatting and Clippy.

| Agent | Assertion that caught the unscored probe |
| --- | --- |
| Astra High | `resumes_at_every_byte_and_flush` counted 21 read attempts when only 20 were allowed. The premature attempt returned no byte. |
| Neon High | `stalled_write_and_flush_never_read_next_frame_early` observed 7 input bytes consumed where the first frame ended at 6. |

The [fresh run records](focused.csv) identify the submitted code and guide snapshots. After the runs, the guide was clarified to recommend leaving input ready and counting attempts when even a failed read is forbidden. One session per model cannot establish a repeatable improvement. The ledger checks above used saved submissions only.
