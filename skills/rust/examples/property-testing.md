# Check the optimized ranking against a full sort

Start with the [scores program](scores.md). In its project run `cargo add --dev proptest@1`. Append this module to `src/main.rs` so the test can call the private ranking function.

The property is that the selected rows equal the first three rows of a full ranking for every generated input. Use short lists and a small name and score range to exercise duplicates, negative totals and ties. These bounds keep sums inside `i64`. The separate overflow regression still matters.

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
                .map(|(id, score)| Score { name: id.to_string(), score })
                .collect();

            // Iterate names alphabetically. A stable sort retains that order on ties.
            let mut sums = BTreeMap::<&str, i64>::new();
            for row in &scores {
                *sums.entry(&row.name).or_default() += row.score;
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

Run once with fresh inputs. For a repeatable sweep, set the [case count and seed](https://docs.rs/proptest/latest/proptest/test_runner/struct.Config.html).

```sh
cargo test agrees_with_full_sort
PROPTEST_CASES=1024 PROPTEST_RNG_SEED=494 cargo test agrees_with_full_sort
```

On failure, let shrinking finish. Save the minimal input and the generated regression entry if the project uses file persistence. Rerun with the same lockfile and generator, then add a named test with literal input and expected rows. A seed can change meaning when a strategy changes.

To check sensitivity in a scratch copy, reverse the tie break in `top_three` and rerun the seeded command. The reference calculation should catch it. Restore the original ordering before finishing.
