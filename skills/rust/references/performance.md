# Performance decisions

Pick the input size, memory limit and latency or throughput target. Start with a sequential pass. Preserve ordering, overflow behavior and validation.

## Pick the tier

| Tier | What | Rule |
|---|---|---|
| Default | [Release profile, allocator, hasher, borrowed decoding, runtime, lints](defaults.md) and the table below | Apply in new code. No benchmark required. Say which ones went in |
| Keep | Choices an existing workspace already made | Leave them. Change one for a stated reason, in its own commit |
| Measure | `unsafe`, SIMD, lock-free structures, custom pools, forced inlining, `target-cpu=native`, PGO, `parking_lot` | [Baseline, correctness check and comparison](#compare-implementations) first. Keep the safe or portable path |

A default is cheap to apply and cheap to undo. A measured change costs review time, portability or a correctness argument, so it needs a number.

| Need | Use |
|---|---|
| First match, existence, one winner | `find`, `any`, `max_by_key` |
| Best K | Partition a mutable slice, then sort the winners. For a stream keep a bounded heap. [Top three](../examples/scores.md) |
| Repeated work | Borrow slices. Keep iterators lazy. Move owned buffers into results. Reuse scratch with `clear()`. [Reserve for the output](data-structures.md#size-the-output) |
| Parsing | Work on bytes where allowed. Decode text once. Borrow fields, allocate for changes or retention. Compile repeated patterns outside the loop |
| I/O | `BufRead` for large inputs. Buffer small writes, lock stdout once per batch, write directly to the sink. Check `flush()?` |
| Shared work | Partition independent chunks. Accumulate locally, then merge. Bound queues and in-flight requests before spawning. Reuse clients and pools |

## Measure work amplification

A profile can show hashing dominates a read. Count how often the caller asks for the same hash before tuning the hasher.

1. **Count** — Pick one logical operation. Track bytes fetched, hashed and copied separately per byte returned. For writes, count bytes persisted per byte changed and commits per save. Compare total calls with distinct inputs.
2. **Vary one dimension** — Hold the result size fixed. Increase the backing object size, then vary fragmentation at a fixed object size. Include a whole-object control. Separate first access from repeated reads.
3. **Remove repeated work** — Group fragments by immutable version within one snapshot. Preserve output order and error semantics. Measure again before adding SIMD or workers.

For example, eight isolated one-byte edits inside a 4 KiB read can leave nine slices of one 1 MiB version. Hashing that version per slice processes 9 MiB (2,304× the output). Checking it once costs 1 MiB (256×). If the read fits in one independently verifiable 64 KiB block, a warm check costs 16×. These ratios describe bytes hashed for the original version. Measure elapsed time separately.

Test the work bound with a counting reader or verifier. Compare bytes and errors with a simple reference across block boundaries. If caching verification results, bind them to the validated version, bound memory and test corruption, eviction and restart. Keep full validation wherever the contract requires it.

## Budget for ownership and synchronization

Trace a request from input to output. Measure the full request and the expensive step.

- **Copies** — Check for [small slices retaining large buffers and eager fallbacks](traps.md#ownership-fixes-that-move-the-cost). A borrowed result can hide an allocating intermediate.
- **Zero allocations** — Specify whether setup, growth, error formatting and output count. [Test the budget](allocation-testing.md#enforce-a-hot-path-budget) with an allocating control. Include the caller that reuses storage.
- **Reads** — Borrow one immutable table per batch. Share one snapshot per task or batch if tasks outlive the caller.
- **Updates** — Partition by key or merge local changes where consistency allows. For atomic updates across keys, test a reader midway through the update. Check contention, cancellation and [interleavings](simulation.md).

## Compare implementations

1. **Baseline** — Pick the deciding metric before editing (batch runtime and peak memory, p95 at fixed load). Include small inputs where setup dominates. Record input distribution, toolchain, [profile](#build-profiles), features, target, host and workers. Save the executable.
2. **Profile** — [Find CPU and heap costs](allocation-testing.md#find-heap-and-cpu-costs) before tuning. For one operation use the project harness or [Criterion](https://docs.rs/criterion/). Time setup only if callers pay for it. Consume results with `std::hint::black_box` as needed.
3. **Check** — Compare results and errors. Keep a regression test. The [ranking property](../examples/property-testing.md) compares partial selection with a full sort and an independent tie break. For SIMD keep a portable path and compare short, tail and unaligned inputs with scalar code.
4. **Time** — Alternate optimized binaries directly on identical inputs. Separate startup, cold caches and steady state. Report sample count, typical result and spread. Flag differences within noise. [Compare saved baselines](allocation-testing.md#timing-regressions) on a consistent runner.
5. **Recheck callers** — Measure the whole workload. Report changes in memory, build time and binary size (especially for forced inlining).

## Measure under load

At 1,000 requests/s for 60 s, 54,000 successes and 6,000 rejections give 900 successes/s and 10% rejected. A faster p99 among successes can hide those rejections. Match offered load, error budget and recovery window.

| Step | Check |
|---|---|
| Set up | Isolate the deployment. Match production limits, build settings, pools, workers and queue capacity. Reset test data. Fix request mix, payload sizes, deadline, acceptable failure rate and latency target |
| Schedule | Warm caches and pools separately. Use a separate generator with spare capacity. For independent arrivals fix the rate. Record scheduled start, dispatch and completion. Waiting for responses hides stalls. For users who really wait, report closed-loop concurrency |
| Ramp | Set abort limits on errors, queue depth, memory and duration. Increase load in fixed steps to saturation. Collect enough tail samples per step. Stop if the generator falls behind and report missed starts |
| Count | Offered, admitted, successful, rejected, timed out and outstanding requests per step. Count retries separately. Report successes/s and failures alongside end-to-end p50, p95 and p99 with sample counts. Merge compatible histograms before computing percentiles. Never average worker percentiles |
| Locate waits | Separate queue wait from service time. Track queue depth, in-flight work, pool waits, lock wait and hold times, CPU, allocations and resident memory. Vary one setting. Extra workers can increase contention. Larger queues can turn rejections into timeouts |
| Recover | Return to normal traffic after a burst. Check the queue drains, latency recovers and repeated bursts keep memory bounded. Reconcile accepted work with completed, failed and pending work. [Test shutdown](../examples/shutdown.md) |

## Build profiles

- **Iteration** — `cargo check -p PACKAGE` and focused tests. Slow build → `cargo build -p PACKAGE --timings` and `cargo tree -e features`.
- **Unexpected optimization or disk use** — Check the [active profile](cargo.md#check-the-active-profile). For disposable builds, `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --profile test` saves space with the usual test inheritance. Keep debug assertions on for development.
- **Shipping** — `cargo build --release -p PACKAGE --bin NAME` or the production profile. New projects start from the [default release profile](defaults.md#release-profile). Match deployment features, target and lockfile. Run `cargo test --release -p PACKAGE` for optimization or debug assertion differences.
- **Tuning an existing profile** — Try one change to the [release profile](https://doc.rust-lang.org/cargo/reference/profiles.html) in the workspace root. Keep normal builds intact.

```toml
[profile.measure]
inherits = "release"
lto = "thin"
```

Run `cargo build --profile measure -p PACKAGE --bin NAME`. Compare with release. Then replace the LTO line with `codegen-units = 1` and repeat. Weigh the gain against build time and binary size. Keep overflow, panic and portability guarantees. Use [`target-cpu=native`](https://doc.rust-lang.org/rustc/codegen-options/index.html#target-cpu) only on known compatible machines. For a stable, representative workload, [`cargo-pgo`](crates.md#tooling) comes after everything above.
