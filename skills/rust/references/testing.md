# Testing a change

## Required for behavioral changes

- **Bug fix** — Trace a caller. Run the regression on the old code. Check why it fails. Keep it after the fix. If you can't reproduce the bug, say why and test the closest observable invariant.
- **Coverage** — Check the caller's result, error and side effects on success, failure and at the boundary. Assert what stayed untouched. Isolate each failure. A length check can mask a bad checksum.
- **Location** — Unit tests for private decisions, integration tests for public behavior. For a CLI, run the executable. Check arguments, stdout, stderr and exit status.
- **Inner loop** — Run the focused test and affected callers. Check names and counts. Avoid shared mutable fixtures, process-wide changes and sleeps.
- **Finish gate** — Run the [project checks](../SKILL.md#finish). Never hide a failure with retries, weaker assertions or blind snapshot updates. If the contract changed, explain why and update its test.

## Pick a technique by the risk

| Risk | Test | Keep for replay |
|---|---|---|
| An optimization changes results | [Property test](../examples/property-testing.md) against a simple independent implementation | Minimized input, generator version and seed |
| Heap traffic or a larger record | [Allocation and layout checks](allocation-testing.md), [Criterion](../examples/inline-storage.md#timing-comparison) | Input lengths, capacity, target, profile and baseline |
| A write fails after partial progress | [Inject a failure](../examples/failure-injection.md) at a specific operation | Input, operation number and visible effects |
| A retry changes the request | [Vary each identity field and swap ordered arguments](durability.md#test-request-identity) | Original, retry, result and side effects |
| A retry races a deadline or a duplicate | [Simulate the event order](simulation.md#drive-the-real-policy-with-a-test-environment) | Seed, decisions and trace |
| Too many input shapes to list | [Fuzz](../examples/fuzzing.md) a bounded, deterministic function | Minimized input in a regular test |
| Two threads claim the same resource | [Loom](../examples/model-checking.md#one-ticket-two-threads) with instrumented synchronization | Model and search bounds |
| A protocol breaks an invariant | [Stateright](../examples/model-checking.md#two-jobs-and-repeated-deliveries) on a finite model | Counterexample actions to replay through the real API |

## Make checks sensitive to the bug

- **Properties** — Generate empty inputs, duplicates and limits directly. Bound sizes. Keep explicit cases for rare boundaries. Check ordering, totals or a round trip with known answers. An encoder and decoder can share a bug.
- **Faults** — Fail before the first effect, after partial progress and at completion where applicable. Check attempts and final state. On retry, check the limit, backoff, cancellation and duplicate effects.
- **Stalls** — At **each** [blocked write and flush](../examples/failure-injection.md#resume-after-a-stall), assert the input position, exact output prefix and completed flushes before resuming. Repeat the stall with fresh input ready. Count attempts if even a failed read is forbidden.
- **Retried requests** — For [request identity](durability.md#test-request-identity), run each replay, alias, changed field and swap of ordered fields within one batch and across committed calls. Check rollback and retry.
- **Fuzzing** — Seed the corpus with valid and boundary inputs. Accept expected errors. Assert a property on success. Set a time or iteration limit in CI.
- **Simulation** — Assert the retry ran or each client could acquire the resource. Record [which events and schedules the model covers](simulation.md#check-a-model-against-reality).

Unsure a check works? Break one operation in a scratch copy. Verify the intended assertion fails. Restore the code and rerun. Keep the counterexample and explain the failure. Where it is installed, [`cargo-mutants`](crates.md#tooling) runs the same experiment across a crate.

## Keep the loop fast

Run small deterministic regressions on each relevant change. Put larger searches, [feature powersets and mutation runs](crates.md#tooling) in extended jobs. Move minimized failures into the fast suite. Report commands, scope, skipped configurations and failures.
