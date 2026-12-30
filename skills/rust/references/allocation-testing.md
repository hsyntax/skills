# Test allocation and memory budgets

Choose a specific operation, workload and phase. For example, a fresh result with up to four label runs must allocate zero times, while larger results may spill. For a reusable decoder, the contract might instead cover repeated calls after warm-up. State which promise the caller relies on.

See the [complete storage example](../examples/inline-storage.md) for a library, integration tests, a deliberate regression and a Criterion benchmark.

## What to measure

| Question | Measurement | What can escape it |
|---|---|---|
| Does the hot path allocate? | Total allocation count and requested bytes during the operation | Net live bytes can return to zero after temporary allocations |
| Does a result retain too much memory? | Live bytes while results coexist and peak live bytes during the workload | Allocation traffic alone does not show lifetimes. A borrowed field can retain its whole input |
| Has a frequently stored value grown? | [`size_of`](https://doc.rust-lang.org/std/mem/fn.size_of.html) and [`align_of`](https://doc.rust-lang.org/std/mem/fn.align_of.html) of the enclosing type | Out-of-line buffers and memory shared across owners |
| Did a copy appear? | Count bytes copied at the relevant boundary or inspect a CPU profile | A copy into a reused buffer can allocate nothing |
| Did the change help callers? | Repeated optimized timings and peak memory on representative inputs | A smaller allocation count can coincide with slower execution |

## Enforce a hot-path budget

1. Place the check in a separate integration test binary. [`allocation_counter::measure`](https://docs.rs/allocation-counter/latest/allocation_counter/fn.measure.html) installs a global allocator when linked and observes the calling thread. Keep it out of the application and timing benchmark. If the binary already declares a global allocator, use the project's instrumentation or a separate compatible harness.
2. Build fixtures, initialize lazy state and reserve scratch space **outside** the measurement for a steady-state promise. For a cold-call promise, include initialization. Test both if both matter. Do not warm away work the contract includes.
3. Measure the production operation. Feed inputs through `std::hint::black_box`, keep the result observable and check its contents outside the counter. Exclude formatting, logging and assertions introduced by the test. Use `count_total` for events and `bytes_total` for requested bytes. If a nonzero budget is justified, cap it with a documented upper bound.
4. Include empty input, a typical case, the exact capacity and one beyond it. Verify a known allocating control so a missing counter cannot silently pass. Run in release as well as debug. Allocation counts are observations of a particular compiled program. The [optimizer can elide allocations](https://doc.rust-lang.org/std/alloc/trait.GlobalAlloc.html), so correctness and safety must never depend on those counts.
5. For parallel work, measure inside each worker or use an isolated process-wide profiler. A caller-thread counter misses work on other threads, including async tasks that migrate. A single test thread does not turn off worker pools. State whether native allocations or other allocators are outside the instrumented path.

## Layout regressions

Set a size ceiling for the **whole owner** that represents a real constraint, such as a record density target. Account for alignment, padding, enum variants and optional fields. Gate target-specific checks with the applicable `cfg` and run them on the deployment target. Use equality only where an exact layout is required and guaranteed. The size of a `Vec` header excludes its buffer. Multiplying an inline size by the number of live owners gives a first estimate of the storage cost.

## Find heap and CPU costs

To identify allocation sites, extend the [labels example](../examples/inline-storage.md) with a separate [DHAT](https://docs.rs/dhat/) executable. Run `cargo add --dev dhat@0.3` and `mkdir -p examples`. Create `examples/heap.rs`. Only this executable uses DHAT's allocator.

```rust
use std::hint::black_box;

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn main() {
    let _profiler = dhat::Profiler::new_heap();
    for _ in 0..1_000 {
        black_box(labels::collapse(black_box(&[1, 1, 2, 2, 3, 4])));
        black_box(labels::collapse(black_box(&[1, 2, 3, 4, 5])));
    }
}
```

Run `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo run --release --example heap`. Open the resulting `dhat-heap.json` in a local DHAT viewer. Inspect allocation sites by total blocks, total bytes and bytes live at the peak. Here each result is dropped after one call. To investigate retention, hold the same number of outputs concurrently as the real workload. Account for the storage used to keep them alive.

For CPU sampling, use a **separate uninstrumented build** with symbols and a workload long enough to sample. On Linux hosts with profiling enabled, replace `APP` and the arguments with the actual binary and workload. Adjust the path for custom targets or build directories.

```sh
CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build --release --bin APP
perf record --call-graph dwarf -- target/release/APP ARGS
perf report --stdio
```

Check inclusive and self time in [the report](https://man7.org/linux/man-pages/man1/perf-report.1.html). Look for repeated parsing, copying, allocator calls, or lock contention. CPU samples can miss time spent waiting for I/O. Use request traces and wall-clock latency for waits. If the host restricts sampling, profile on an approved runner. Timings alone cannot tell you which function is responsible. Remeasure the original workload without profilers.

## Timing regressions

Use [Criterion baselines](https://bheisler.github.io/criterion.rs/book/user_guide/command_line_options.html) with stable benchmark names and identical input distributions. Save the baseline before editing, then compare without overwriting it. Keep the baseline artifacts available across builds. Record the build, host, sample settings and throughput or latency objective.

Agree on a practically meaningful slowdown for the workload. For example, with a 5% time budget, a repeated slowdown whose confidence interval lies wholly above 5% warrants investigation. If the interval straddles the budget, collect more samples on a quiet runner. Treat noisy or missing data as inconclusive. A Criterion report by itself does not enforce a CI threshold. Use the project's comparison check for that. Keep deterministic count and layout assertions in fast tests, and time-sensitive comparisons on consistent hardware.
