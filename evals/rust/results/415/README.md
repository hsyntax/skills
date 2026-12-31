# Rust implementation pilot · 2026-12-30

**All 14 fully scored task pairs tied.** All 30 solutions passed the independent debug and release checks. The remaining pair has incomplete mutation evidence. The pilot found no consistent quality advantage for either condition. With only one paired run per model, it cannot establish equivalence or estimate the skill's average effect.

| High effort | Skill | Correct tasks | Mutations caught | Heap budgets met | Tasks passing fmt and Clippy | Agent time |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Carbon | Off | 5/5 | 9 + 1 inconclusive | 9/10 | 3/5 | 8m 07s |
| Carbon | On | 5/5 | 10/10 | 9/10 | 5/5 | 12m 04s |
| Fable | Off | 5/5 | 10/10 | 9/10 | 5/5 | 4m 08s |
| Fable | On | 5/5 | 10/10 | 9/10 | 5/5 | 7m 35s |
| Astra | Off | 5/5 | 10/10 | 10/10 | 5/5 | 1m 22s |
| Astra | On | 5/5 | 10/10 | 10/10 | 5/5 | 1m 54s |

See the [task scores](outcomes.csv) and [workload measurements](workloads.csv). Each score column contains points except the counts and pass flags. `own_tests` counts distinct debug test names excluding the starter test. An empty total marks incomplete evidence. Timing is in nanoseconds and heap sizes are in bytes.

## What the scores conceal

- **Short records.** On the in-memory stream of 32,768 five-byte payloads, Carbon took 90 µs without the skill and 193 µs with it. Its control duplicated the decoding logic and lost five maintainability points. Its skill solution lost five speed points. Both scored 95. Astra improved from 333 to 234 µs, yet both exceeded twice the reference time of 81 µs.
- **Replay-heavy billing.** With 16,384 events and 128 distinct receipts, both Carbon and both Fable solutions reserved space for the entire batch and peaked near 800 KiB. Both Astra solutions peaked at 9,744 bytes. The tradeoff reversed for distinct receipts, where Carbon and Fable finished in 170–213 µs and Astra took about 1,260 µs. No model changed its heap budget outcome between conditions.
- **One timeout.** Injecting rejection of an exact-fit reservation into Carbon's control caused a worker to panic before reaching a barrier. Other workers blocked until the grader stopped the run at 60 seconds. Running the boundary test alone exposed the defect. The original full-suite result remains inconclusive. The timeout occurred only in the deliberately broken copy.
- **Ceiling effects.** Agent tests detected 59 of 60 injected defects, with none known to survive. Reviewers awarded 89 of 90 criteria. Before scaling up, add subtler regressions involving interacting failures, such as interruption after partial progress or a conflicting replay after aliases have been resolved. Calibrate those mutations against both strong and weak tests. Preserve raw measurements alongside threshold scores.

## Method and limits

The [pilot protocol](../../README.md) used seed 415, [skill revision 9c5b9af](https://github.com/hsyntax/skills/tree/9c5b9af2f933bcb28d29fda43bf48b716003800c/skills/rust) and [grader revision aff686f](https://github.com/hsyntax/skills/tree/aff686f7feb7d98085b8d7ac78a921b3a360df31/evals/rust). Models were `gemini-4-carbon-high`, `claude-fable-5-2` and `gpt-6.3-astra`. Six fresh agents each solved five standard-library tasks in a single context. Within each pair the task order was identical. The agents used separate directories on a shared host with instructions limiting access. Skill use was explicit. Implicit activation remains unmeasured.

Three agent reviewers assessed shuffled copies of the code and tests without model or condition labels. A second reviewer independently scored ten of the submissions and agreed on all 30 repeated criteria. Formatting and Clippy results are reported separately from points.

Rust 1.99.1 ran on x86-64 Linux with an AMD EPYC Milan CPU. The final timing pass pinned execution to one logical CPU and alternated order over four passes of seven samples. The incomplete reservation submission retained its original seven samples and has no total. Wall times cover each agent session, including verification. All three skill sessions took longer in this run. Shared-host load and agent choices can affect these times. Token and cost data were unavailable.
