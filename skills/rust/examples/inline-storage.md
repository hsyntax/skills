# Check a small collection's allocation budget

Collapse adjacent equal labels in order. Keep up to four runs inline with zero heap allocations. Allow longer results to spill. On this 64-bit target, two `Labels` values including inline storage must fit in 64 bytes. Set real limits from the [data distribution and memory budget](../references/data-structures.md#choose-an-inline-capacity).

Use current stable Rust and `smallvec` 1.x array syntax for this new library. In a workspace, keep its chosen version.

```sh
cargo new --lib labels
cd labels
cargo add smallvec@1
cargo add --dev allocation-counter@0.8 criterion@0.8
mkdir -p tests benches
```

## Implementation

Replace `src/lib.rs`. Expose a slice and keep capacity private. Reserving the input length can force a spill even when all labels match.

```rust
use smallvec::SmallVec;

pub struct Labels(SmallVec<[u32; 4]>);

impl Labels {
    pub fn as_slice(&self) -> &[u32] {
        &self.0
    }
}

pub fn collapse(input: &[u32]) -> Labels {
    let mut labels = SmallVec::new();
    for &id in input {
        if labels.last() != Some(&id) {
            labels.push(id);
        }
    }
    Labels(labels)
}
```

## Correctness, allocation and size tests

Create `tests/storage.rs`. Count allocations only in this test binary. Check the **total** to catch temporary buffers. Five runs must spill so the counter sees an allocation.

```rust
use labels::collapse;
use std::hint::black_box;

#[test]
fn collapse_preserves_order_and_nonadjacent_repeats() {
    for input in [
        &[][..],
        &[9, 9],
        &[1, 2, 1],
        &[1, 1, 2, 3, 4],
        &[1, 2, 3, 4, 5],
    ] {
        let mut expected = input.to_vec();
        expected.dedup();
        assert_eq!(collapse(input).as_slice(), expected);
    }
}

#[test]
fn four_runs_stay_inline_and_five_spill() {
    for (input, runs) in [
        (&[][..], 0),
        (&[1, 1][..], 1),
        (&[1, 1, 2][..], 2),
        (&[1, 2, 1][..], 3),
        (&[1, 1, 2, 2, 3, 4][..], 4),
        (&[1, 2, 3, 4, 5][..], 5),
    ] {
        let mut result = None;
        let counts = allocation_counter::measure(|| {
            result = Some(black_box(collapse(black_box(input))));
        });
        assert_eq!(result.unwrap().as_slice().len(), runs);
        if runs <= 4 {
            assert_eq!(counts.count_total, 0, "input={input:?}");
        } else {
            assert!(counts.count_total > 0, "check the spill and counter");
        }
    }
}

#[test]
#[cfg(target_pointer_width = "64")]
fn two_labels_fit_the_record_budget() {
    assert!(size_of::<[labels::Labels; 2]>() <= 64);
    assert!(align_of::<labels::Labels>() <= 8);
}
```

Run `cargo test --test storage` and `cargo test --release --test storage`. Check both guards in a scratch copy.

- **Allocations** — Replace `SmallVec::new()` with `SmallVec::with_capacity(input.len())`. Six labels collapse to four runs. The values still match but the allocation check fails. Restore the constructor.
- **Size** — Raise capacity from 4 to 16 on a 64-bit target. Expect the two owners to exceed 64 bytes. Restore capacity and rerun. Review both size and spill threshold whenever capacity changes.

## Timing comparison

Append this target to `Cargo.toml`.

```toml
[[bench]]
name = "storage"
harness = false
```

Create `benches/storage.rs`. Borrow the same input and build fresh results. Include the first spill and a larger case. Benchmark buffer reuse separately if the caller retains capacity.

```rust
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use labels::collapse;
use std::hint::black_box;

fn with_vec(input: &[u32]) -> Vec<u32> {
    let mut labels = Vec::new();
    for &id in input {
        if labels.last() != Some(&id) {
            labels.push(id);
        }
    }
    labels
}

fn compare(c: &mut Criterion) {
    let mut group = c.benchmark_group("collapse");
    for runs in [1u32, 4, 5, 32] {
        let input: Vec<_> = (0..runs).flat_map(|id| [id, id]).collect();
        assert_eq!(collapse(&input).as_slice(), with_vec(&input));
        group.bench_function(BenchmarkId::new("vec", runs), |b| {
            b.iter(|| with_vec(black_box(&input)));
        });
        group.bench_function(BenchmarkId::new("inline", runs), |b| {
            b.iter(|| collapse(black_box(&input)));
        });
    }
    group.finish();
}

criterion_group!(benches, compare);
criterion_main!(benches);
```

```sh
cargo bench --bench storage -- --save-baseline before
# After a change, keep the same target directory and benchmark IDs.
cargo bench --bench storage -- --baseline before
```

Compare `vec` and `inline` at equal run counts. Across revisions, compare each Criterion ID against its own baseline. Apply the [regression criteria](../references/allocation-testing.md#timing-regressions). This measures building and dropping results. Measure the real input distribution separately.
