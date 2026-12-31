# Testing a change

## Required for behavioral changes

- **Bug fix** — Find a caller. Run the regression on the old code and check why it fails. Keep it after the fix. If you can't reproduce the bug, say why and test the closest observable invariant.
- **Coverage** — Test success, failure and the boundary between them. Check the value or error the caller sees. Assert which effects occurred and which must never occur. Isolate each failure so another check can't mask it.
- **Location** — Private decisions in unit tests, public behavior in integration tests. For a CLI, check arguments, stdout, stderr and exit status on the executable. Use the smallest set that covers the change.
- **Inner loop** — Run the focused test and affected callers. Check names and counts. Avoid shared mutable fixtures, process-wide changes and sleeps.
- **Finish gate** — [Project checks](../SKILL.md#finish) on the final change. No retries to hide failures, weaker assertions or blind snapshot updates. If the contract changed, explain why and update its test.

## Pick a technique by the risk

| What could go wrong? | Test to add | How to reproduce |
|---|---|---|
| An optimization changes edge cases | [Property test](../examples/property-testing.md) with a simple independent result | Keep the minimized input, generator version and seed |
| A common operation allocates, or its owner grows | [Allocation and layout checks](allocation-testing.md) plus a [Criterion comparison](../examples/inline-storage.md#timing-comparison) | Keep input lengths, capacity threshold, target, profile and saved benchmark baseline |
| A write or commit fails after visible progress | [Failure injection](../examples/failure-injection.md) with an explicit failure point | Keep the input, operation number and observed side effects |
| Retries, deadlines or message order change the result | [Deterministic simulation](../examples/deterministic-simulation.md) with a controlled clock and script | Save the decisions and event trace with the seed |
| Input shapes are hard to enumerate | [Fuzzing](../examples/fuzzing.md) of a small deterministic function | Minimize the saved input and replay it in a regular test |
| A schedule violates shared state | [Loom](../examples/model-checking.md#one-ticket-two-threads) on a small instrumented operation | Rerun the same model with identical bounds |
| A protocol violates an invariant across transitions | [Stateright](../examples/model-checking.md#two-jobs-and-repeated-deliveries) on a finite model | Preserve the counterexample action sequence and replay it against the implementation |

## Make checks sensitive to the bug

- **Properties** should express a rule that can be false. Compare with a reference, check preservation of ordering or totals, or verify a round trip plus known examples. An encoder and decoder can share the same error. Generate relevant values directly, especially empty inputs, duplicates and limits. Bound sizes and keep explicit examples for rare boundaries.
- **Faults** should hit a specific operation. Exercise a failure before the first effect, after partial progress, or during completion as appropriate. Record attempts and resulting state. For retryable operations check the limit, backoff, cancellation and whether a repeated request duplicates a side effect.
- **Fuzz targets** should be deterministic and bounded. Use a meaningful assertion, keep valid and boundary inputs in the corpus, and treat expected invalid input as a normal outcome. Keep minimized failures in fast tests. Use a time or iteration limit for CI.
- **Simulation and models** need evidence the interesting state was reached. Assert the retry actually happened or that both clients could acquire the resource. State which events, schedules and bounds were explored. See [simulation and model checking](simulation.md).

When the test's sensitivity is unclear, try a small deliberate mistake in an isolated scratch copy. Confirm the intended assertion fails. Restore the correct code and rerun. Keep the counterexample and the explanation, never the deliberate defect.

## Keep the loop fast

Run small deterministic regressions on every relevant change. Place expensive searches and larger sweeps in the project's extended test jobs. Keep reproducible failures in the fast suite even when found by a long campaign. Report the exact commands, scope, skipped configurations and any remaining failures.
