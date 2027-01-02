# Test allocation and memory budgets

In the [labels example](../examples/inline-storage.md), a fresh result with up to four runs must allocate zero times. Five may spill. A reusable decoder may promise zero allocations only **after warm-up**. Name the operation, workload and phase before counting.

## What to measure

| Question | Measure | Easy to miss |
|---|---|---|
| Does it allocate? | Total count and requested bytes | Temporary allocations can leave zero live bytes |
| What stays live? | Live bytes with concurrent results, peak live bytes | A borrowed field can retain the entire input |
| Did the record grow? | [`size_of`](https://doc.rust-lang.org/std/mem/fn.size_of.html) and [`align_of`](https://doc.rust-lang.org/std/mem/fn.align_of.html) of the owner | Separate buffers and shared storage |
| Did it copy? | Bytes copied at the boundary or a CPU profile | A copy into reused storage can allocate nothing |
| Did callers benefit? | Repeated optimized timings and peak memory on representative inputs | Fewer allocations can still take longer |

## Enforce a hot-path budget

1. **Isolate** — Link [`allocation_counter::measure`](https://docs.rs/allocation-counter/latest/allocation_counter/fn.measure.html) in a separate integration test binary. It installs a global allocator. Keep it out of the app and timing benchmarks. The binary's own [allocator](defaults.md#allocator) lives in `main.rs`, so library tests never see it. Already have one? Use project instrumentation or a compatible harness.
2. **Set up** — Build fixtures outside the count. For steady state, initialize lazy values and reserve scratch first. For cold calls, count initialization. Test both if promised.
3. **Count** — Call production code with `std::hint::black_box` inputs. Keep the result observable. Assert its contents outside the counter. Exclude test formatting and logging. Cap `count_total` (events) and `bytes_total` (requested bytes). Document nonzero limits.
4. **Check the counter** — Include a known allocation. Test empty, typical, exact capacity and one beyond in debug and release. Counts describe this build. The [optimizer can elide allocations](https://doc.rust-lang.org/std/alloc/trait.GlobalAlloc.html). Never rely on counts for correctness or safety.
5. **Check coverage** — The counter sees only the calling thread. Measure in each worker or use an isolated process-wide profiler. Async tasks can migrate. Even one test thread can start pools. List excluded allocators and native calls.

A global allocator counter can miss buffers using an [explicit allocator](data-structures.md#size-the-output). Check the chosen allocator with a known allocation before trusting a zero count.

For [filtered output](data-structures.md#size-the-output), fix the input length and select none, a few, most and all. Check `bytes_max` (peak live bytes) including the returned buffer. A low allocation count can hide an oversized result.

## Layout regressions

Set a ceiling for the **whole owner** from the required record density. Include alignment, padding, enum variants and optional fields. Multiply by live owners for a first estimate. Count buffers separately (`Vec` stores only its header inline). Gate target-specific checks with `cfg` and run on the deployment target. Assert equality only for a required, guaranteed layout.

## Find heap and CPU costs

**Heap** — In the [labels example](../examples/inline-storage.md), run `cargo add --dev dhat@0.3` and `mkdir -p examples`. Create `examples/heap.rs`. Only this executable uses [DHAT](https://docs.rs/dhat/).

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

Run `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo run --release --example heap`. Open `dhat-heap.json` in a local DHAT viewer. Check blocks, total bytes and live bytes at peak by allocation site. Each call here drops its result. To test retention, keep as many outputs live as the caller does. Include storage for those outputs.

**CPU** — Use a separate build with symbols and no allocator instrumentation. On Linux with profiling enabled, substitute the binary, build path and a workload long enough to sample.

```sh
CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build --release --bin APP
perf record --call-graph dwarf -- target/release/APP ARGS
perf report --stdio
```

Check inclusive and self time in [the report](https://man7.org/linux/man-pages/man1/perf-report.1.html). Look for repeated parsing, copies, allocations and lock contention. CPU samples can miss I/O waits. Trace requests and measure wall time for waits. If sampling is restricted, use an approved runner. Timings alone can't identify the function. Retime without profilers.

## Timing regressions

Save a [Criterion baseline](https://bheisler.github.io/criterion.rs/book/user_guide/command_line_options.html) before editing. Keep it across builds. Match benchmark names and input distributions. Record build, host, sample settings and latency or throughput target.

- **5% slowdown budget** — Investigate a repeatable slowdown with the entire confidence interval above 5%. If it crosses 5%, collect more samples on a quiet runner. Missing or noisy data is inconclusive.
- **CI** — Enforce the threshold with the project's comparison check. Criterion alone reports results. Run count and layout checks in fast tests, timings on consistent hardware. On shared runners, gate on instruction counts with [`iai-callgrind`](crates.md#tooling) and keep wall time advisory.
