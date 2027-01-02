# Check the optimized ranking against a full sort

For every generated input, `top_three` must return the first three rows of a full ranking. In the [scores program](scores.md), run `cargo add --dev proptest@1`. Append this module to `src/main.rs` to reach the private function.

Use short lists, eight names and scores from −5 to 5 to generate duplicates, negative totals and ties. Sums fit `i64`. Keep the separate overflow regression.

```rust
#[cfg(test)]
mod properties {
    use super::{Score, top_three};
    use proptest::prelude::*;
    use std::cmp::Reverse;
    use std::collections::BTreeMap;

    proptest! {
        #[test]
        fn agrees_with_full_sort(
            entries in prop::collection::vec((0u8..8, -5i64..=5), 0..64)
        ) {
            let scores: Vec<_> = entries.into_iter()
                .map(|(id, score)| Score { name: id.to_string().into(), score })
                .collect();

            // Iterate names alphabetically. A stable sort retains that order on ties.
            let mut sums = BTreeMap::<&str, i64>::new();
            for row in &scores {
                *sums.entry(&*row.name).or_default() += row.score;
            }
            let mut expected: Vec<_> = sums.into_iter().collect();
            expected.sort_by_key(|&(_, total)| Reverse(total));
            expected.truncate(3);

            let actual = top_three(&scores).expect("bounded sums fit i64");
            prop_assert_eq!(actual, expected);
        }
    }
}
```

Run fresh inputs, then fix the [case count and seed](https://docs.rs/proptest/latest/proptest/test_runner/struct.Config.html) for replay.

```sh
cargo test agrees_with_full_sort
PROPTEST_CASES=1024 PROPTEST_RNG_SEED=494 cargo test agrees_with_full_sort
```

Let shrinking finish. Save the minimal input and any persisted regression entry. Rerun with the same lockfile and generator. A changed strategy can reinterpret a seed. Keep a named test with literal input and expected rows.

In a scratch copy, reverse the tie break in `top_three`. Rerun the seeded command and expect a mismatch. Restore the ordering.
