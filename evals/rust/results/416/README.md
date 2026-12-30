# Hard task calibration · 2026-12-30

The [first pilot](../415/README.md) had 14 ties across the 14 fully scored pairs. We tried two ways of making mistakes easier to detect while keeping the original results intact.

## New tasks

Two fresh Astra agents each completed the same three requests in the same order, with explicit Rust guidance for one agent. All six submissions passed the independent checks in debug and release. Their tests and performance differed.

| Task | Without skill | With skill | What changed the score |
| --- | ---: | ---: | --- |
| Cache | 75 | 95 | The control's rejection test evicted the entry before checking its value. The defect that deletes an old value on a rejected replacement survived. Both solutions exceeded the peak heap budget on the hit-heavy trace. |
| Ledger | 95 | 100 | The control missed a replay that reversed the transfer's direction. |
| Relay | 80 | 100 | The control left further I/O after a fatal error unverified. On the slow sink it took 789 µs versus 236 µs with guidance and 208 µs for the reference. |
| **Total** | **250/300** | **295/300** | The control detected 10 of 12 injected faults. The guided tests detected all 12. |

The [point breakdown](outcomes.csv) separates correctness, tests, heap, speed and three blinded review criteria. Some dimensions overlap. For example the cache omission affected both mutation and reliability points. A reviewer saw shuffled source copies without assignment labels. [Workload measurements](workloads.csv) use 28 samples per case on one logical CPU, with alternating execution order, Rust 1.99.1 and a separate allocation-counting build. These are simulated workloads on a shared machine.

This is one pair, with three correlated tasks per context. It shows that the grader can distinguish some solutions that pass the same functional checks. It cannot establish the average effect of the skill. The task order was relay, cache, ledger (seed 416).

## Saved pilot submissions

We verified source fingerprints against the original grades and replaced only the mutation set for this comparison. The same 30 submissions caught 54 of 60 alternate faults. Five missed rejection of a valid reservation larger than a signed machine word. One missed a later invalid region masking an earlier receipt conflict. All six agents’ tests caught each of the other eight mutations. The [per-defect results](pilot-mutations.csv) are a retrospective diagnostic. We selected the faults after inspecting the first pilot.

## Did the agents read the Rust skill?

The guided launches supplied the skill's absolute path and permitted its linked resources. The controls were told to avoid skills. We checked the tool activity in each implementation session for a body read before editing. The paired agents used separate directories on a shared host. Their access restrictions were instructions.

| Experiment | Guided read evidence | Control read evidence |
| --- | --- | --- |
| Earlier telemetry | The returned instructions matched the Rust guide, with an earlier description in the metadata. | No Rust skill read observed |
| Pilot 415 · Carbon | A read returned the end of the guide, followed by linked resource reads. The retained output is truncated, so full delivery is uncertain. | No Rust skill read observed |
| Pilot 415 · Fable | Full matching guide before edits | No Rust skill read observed |
| Pilot 415 · Astra | Full matching guide before edits | No Rust skill read observed |
| Hard 416 · Astra | Full matching guide before edits, followed by the failure injection and data structures guides | No Rust skill read observed |

The pilot and hard suite used the [Rust guide at 9c5b9af](https://github.com/hsyntax/skills/blob/9c5b9af2f933bcb28d29fda43bf48b716003800c/skills/rust/SKILL.md). The [current preparation step](../../prepare.py) now snapshots the skill inside guided bundles and generates the two launch prompts. It keeps the grading checkout out of the agent's search path.

Explicit reads do not demonstrate automatic selection. The host catalog for this chat lacked Rust. Two separate unprompted Rust tasks, a pricing ownership diagnostic and a concurrent seat reservation review, showed no skill read. They are spot checks of that unregistered environment. Use the [activation probes](../../activation/README.md) on a host with Rust installed to measure selection.
