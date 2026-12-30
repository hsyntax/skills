# Performance decisions

Choose the simplest algorithm that does only the work the caller needs. Establish the input size, memory limit, and whether latency or throughput matters before adding complexity. Choose [storage and ownership](data-structures.md) at design time and [test allocation budgets](allocation-testing.md) when they are part of the contract.

| Workload | Default implementation |
|---|---|
| Search or rank | Stop at the first match with `find` or `any`. Use `max_by_key` for one winner. For the best K items in a mutable slice, partition then sort just the winners. For a stream, keep a bounded heap. [Top-three example](../examples/scores.md) |
| Repeated data processing | Borrow slices, move owned buffers into the result, and reuse scratch space with `clear()`. Reserve when the size is known or bounded. Keep iterators lazy until a consumer needs storage |
| Parsing | Work on bytes when the format permits. Decode text once, borrow fields and allocate only for transformed or retained values. Compile repeated patterns once outside the loop |
| I/O | Buffer small reads and writes. Lock stdout once per batch. Stream large inputs through `BufRead` and write directly to a sink. Check `flush()` when delivery matters |
| Shared work | Partition independent chunks, accumulate locally and merge. Bound queues and in-flight requests before spawning. Avoid a shared lock per item. Reuse HTTP clients and database pools |

Preserve the required ordering, overflow behavior and input validation. Use a sequential implementation as a baseline. [Profile CPU and heap costs](allocation-testing.md#find-heap-and-cpu-costs) before tuning. For forced inlining, check binary size as well as throughput. For SIMD, preserve a portable path and compare short, tail and unaligned inputs against a scalar reference. For concurrency changes, check contention, cancellation and [interleavings](simulation.md).

## Budget for ownership and synchronization

Follow a typical request from input to output. Mark the points that allocate, copy, retain a larger owner or synchronize with another worker. Measure the full request as well as any isolated operation. [Common traps](traps.md#ownership-fixes-that-move-the-cost) include small slices pinning large buffers and eager fallback construction.

For a read-mostly table, first try borrowing immutable state for a whole batch. If tasks outlive the caller, share one snapshot per task or batch. For updates, partition by key or gather per-worker changes before merging when the consistency contract allows it. If the operation must be atomic across keys, keep that invariant explicit. Test concurrent readers against a partially completed update.

For an allocation-free operation, define whether it includes setup, growth, error formatting and output. A borrowed return value can still hide an allocating intermediate. Use [allocation checks](allocation-testing.md#enforce-a-hot-path-budget) with a known positive control and include the surrounding caller when checking steady-state reuse.

## Compare implementations

1. Name the workload and deciding metric before editing. A batch job might care about total runtime and peak memory. A service might care about p95 response time under a fixed offered load.
2. Capture the baseline on representative inputs, including small cases where setup dominates. Record input distribution, toolchain, profile, feature set, target, machine and worker count. Keep a copy of the baseline executable before rebuilding.
3. Verify the old and new implementations agree on results and errors. The [ranking property test](../examples/property-testing.md) compares partial selection with a full sort using different ways of breaking ties.
4. Build optimized binaries and time them directly. Separate process startup, cold caches and steady-state work when they have different costs. Alternate baseline and candidate runs. Report sample count, typical result and variability. If the difference is within noise, say so.
5. Use a profiler to locate the cost before tuning. For isolated operations use the project's benchmark harness or [Criterion](https://docs.rs/criterion/). Keep input preparation outside the timed region unless it is part of the workload. Consume results with `std::hint::black_box` when necessary.
6. Check the end-to-end workload again. Report costs shifted to other callers, memory, binary size or compilation. Keep a regression test for the behavior the optimization could change. [Compare saved baselines](allocation-testing.md#timing-regressions) on a consistent runner.

## Build profiles

- **Iteration** — Use `cargo check -p PACKAGE` and focused tests. For slow builds inspect `cargo build -p PACKAGE --timings` and `cargo tree -e features` before changing profiles or adding tooling.
- **Shipping** — Build with `cargo build --release -p PACKAGE --bin NAME` or the project's production profile. Match deployment features, target and lockfile. Run the resulting binary directly when timing it. Run `cargo test --release -p PACKAGE` for code whose behavior could depend on optimization or debug assertions.
- **Tuning** — Start with Cargo's [release profile](https://doc.rust-lang.org/cargo/reference/profiles.html). Try `lto = "thin"` and `codegen-units = 1` separately in the workspace root. Keep changes only when the measured gain justifies build time and binary size. Reserve [`target-cpu=native`](https://doc.rust-lang.org/rustc/codegen-options/index.html#target-cpu) for known compatible machines.

For a binary with an existing release profile, try a separate profile in the workspace manifest so normal builds keep their settings. Change one variable at a time.

```toml
[profile.measure]
inherits = "release"
lto = "thin"
```

Build with `cargo build --profile measure -p PACKAGE --bin NAME`. Compare with the release baseline using identical inputs. For a separate code generation experiment, replace the LTO setting with `codegen-units = 1`. Never silently change overflow, panic or portability semantics to win a benchmark.
