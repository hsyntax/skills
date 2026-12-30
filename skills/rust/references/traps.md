# Rust mistakes that survive a clean build

Start from the observed symptom. Reproduce it with the smallest input, schedule or build configuration that distinguishes the intended behavior from the current one. Keep the distinguishing check after the fix.

## Ownership fixes that move the cost

| Symptom | Inspect and change | Check |
|---|---|---|
| A borrow error led to a clone per item | Find the last read of the original owner. Borrow during lookup and move once at insertion. For `HashMap<String, V>` with frequent hits, try `get_mut(key)` using `&str` before allocating a missing key. Compare the extra probe on misses | Measure all hits, all misses and the real mix |
| Cache hits still do expensive work | `unwrap_or(build())` and `or_insert(build())` evaluate eagerly. Use `unwrap_or_else(build)` or `or_insert_with(build)`. Check captures too. A closure that moves a prebuilt value has already paid for it | Count calls on hits and misses |
| A queue of small messages holds a large heap | A slice or a shared `Bytes` view can keep the entire receive buffer alive. Compact the small part that outlives the batch | Measure live bytes while the queue is full |
| A reusable buffer keeps growing | `clear()` retains capacity. Keep steady-state reuse and set a retention policy for exceptional inputs. Apply it between batches | Replay one large input followed by many small ones and inspect retained capacity |
| Inline storage made a large table slower | Multiply the size of the enclosing record by its population. Check spill frequency, padding and the cost of moving records | Compare [layout, allocations](allocation-testing.md) and scan time against `Vec` |
| A generic helper inflated the binary | Check whether each call site instantiates a large body for a different reader, closure or conversion. Normalize once in a thin generic entry point and move shared work into a concrete function | Compare optimized size, build time and hot-path throughput |

## Accidental quadratic work

- **Draining a queue.** Repeated `Vec::remove(0)` shifts all remaining elements. Consume once with `into_iter`, use a cursor over a slice, or use `VecDeque::pop_front` for interleaved pushes and pops. Use `swap_remove` only when order is irrelevant.
- **Repeated scans.** A `find` or `contains` inside a loop may revisit the entire input for each row. Index once when lookups dominate, or merge already sorted inputs. Preserve first-match behavior and duplicate handling. A map built by collecting pairs can silently keep the last value.
- **Text traversal.** Repeated `s.chars().nth(i)` restarts decoding. Walk `char_indices` once and retain byte offsets where needed. Scalar values, user-visible graphemes and bytes have different boundaries.
- **Growing output.** Rebuilding a full prefix with `format!` on each iteration copies earlier work. Append with `push_str`, use `write!` on one buffer, or stream directly to a buffered writer.

Check scaling across several input sizes, including duplicate-heavy and worst-order inputs. Keep a small independent oracle for correctness and use a benchmark for timing.

## Silent changes to results

| Tempting shortcut | Failure mode | Better contract |
|---|---|---|
| `filter_map(Result::ok)` on input lines | A failed read disappears and partial output looks complete | Propagate each error with `?`. If skipping malformed records is allowed, count and report them separately |
| `zip` two inputs | Unequal lengths silently truncate | Check lengths for slices or explicitly match both iterators reaching the end |
| `n as usize` then `start + n` | Narrowing, sign changes or release overflow can produce a valid but wrong range | Use `try_from`, `checked_add` and `get`. Test zero, the limit, one beyond it and the target's width |
| `debug_assert!(seen.insert(id))` | The insertion vanishes when debug assertions are off | Evaluate mutations first and assert on the result. Run a release regression |
| First maximum from unordered input | Equal scores can produce unstable results | Specify a total tie break and test permutations, as in [ranking](../examples/property-testing.md) |
| `read_to_end` on a persistent stream | Waiting for EOF can hang or exhaust memory | Apply protocol framing and a size limit before allocation. Distinguish clean EOF from [truncation](../examples/streaming.md) |

## Async and shared state

**A handler stalls under load.** Inspect guards and borrowed resources across each `.await`. Copy out the required data or move an owned batch out of the critical section, end the block, then perform I/O. If another writer can change the decision in between, revalidate a version before committing or use a transaction. Swapping in an async mutex can still serialize the whole service.

**Memory rises despite a semaphore.** A permit acquired inside every spawned task can leave millions of pending tasks holding inputs. Bound admission before creating work. Use [bounded polling](../examples/bounded-work.md) when the parent can own the futures. Also bound queued bytes and completed results waiting behind a slow earlier request.

**A timeout produced two writes.** A dropped request can leave the remote side committed. Dropping a Tokio task handle detaches the task. Define who owns cancellation, which partial progress survives, and how the caller recognizes a committed request. Inject failure after commit and before acknowledgement. Test retries against the same idempotency key.

**A parallel version is slower.** Check for a lock or `Arc::clone` in the innermost loop, tiny jobs, blocking calls on executor threads and per-request worker pools. Share once per worker, batch local accumulation and merge. Verify that changing the reduction order preserves the result, especially for floating-point data.

## Diagnose the cause before broadening the API

- **A spawned future requires `'static`.** `async move` moves captures, including any references. Decide whether the caller can await borrowed work directly. Otherwise transfer an owner into the task. Avoid leaking memory or adding `'static` to unrelated callers.
- **A future fails a `Send` bound.** Read the compiler note identifying a value live across suspension. Check captures and the returned value too. End a non-`Send` guard's scope or keep thread-affine state with a local owner. Never add an unsafe marker implementation to satisfy an executor.
- **A trait appears implemented but the bound fails.** Compare the fully qualified types, including references and wrapper types. Use `cargo tree -d` and `cargo tree -i CRATE@VERSION` to identify two versions providing distinct traits. Align the actual consumers or adapt at the boundary.
- **A method exists in docs but fails in the build.** Check the trait import, resolved crate version, target and enabled features. Reproduce with the [failing member alone](cargo.md#debug-a-feature-mismatch) before changing defaults for the workspace.
