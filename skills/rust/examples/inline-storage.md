# Check a small collection's allocation budget

Collapse adjacent equal labels while preserving order. Suppose typical inputs contain at most four runs but longer results are valid. The example sets two budgets for that workload. A fresh result with at most four labels should avoid heap allocation, and two result headers including inline storage should fit in 64 bytes on the example's 64-bit target. These are example requirements. Choose real limits from the [data distribution and memory budget](../references/data-structures.md#choose-an-inline-capacity).

Use a fresh library. The example uses the array syntax of `smallvec` 1.x and a current stable Rust toolchain. Use the version already selected in an existing project.

```sh
cargo new --lib labels
cd labels
cargo add smallvec@1
cargo add --dev allocation-counter@0.8 criterion@0.8
mkdir -p tests benches
```

## Implementation

Replace `src/lib.rs`. Keep the inline capacity private. Callers only need a slice. Reserving space for the entire input would force an unnecessary allocation when many adjacent labels are equal.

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

Create `tests/storage.rs`. Only this test binary uses the counting allocator. A zero **total** catches temporary allocations even if the function returns an inline value. The five-run case checks that the counter observes a spill.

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

Run `cargo test --test storage` and `cargo test --release --test storage`. In a scratch copy replace `SmallVec::new()` with `SmallVec::with_capacity(input.len())`. Six inputs collapse to four runs, so the values still match while the allocation check should fail. Restore the constructor.

To check the size guard on a 64-bit target, temporarily raise the inline capacity from 4 to 16. The larger owner should exceed the record budget. Restore the original capacity and rerun the tests. A real capacity change calls for reviewing both the spill threshold and the owner size.

## Timing comparison

Append this target to `Cargo.toml`.

```toml
[[bench]]
name = "storage"
harness = false
```

Create `benches/storage.rs`. Both candidates receive the same borrowed input and produce fresh owned results. Include the first spill and a larger result. Compare reused buffers separately if the production caller can retain capacity.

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

Within one run, compare `vec` and `inline` at the same run count. Across revisions, Criterion compares each ID with its own saved measurement. Check the [regression criteria](../references/allocation-testing.md#timing-regressions) before drawing a conclusion. These cases isolate the cost of building and dropping a result. They do not establish the distribution of real inputs.
