# Rank scores from JSON

Read a small JSON array from stdin into memory. Decode names as [views of that buffer](../references/defaults.md#decode-without-copying). Sum scores by name. Print the top three, breaking ties by name. Reject malformed input and overflow before writing any rows.

```sh
cargo new scores
cd scores
cargo add serde --features derive
cargo add serde_json thiserror
```

Replace `src/main.rs`.

```rust
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{self, Read, Write};

#[derive(Deserialize)]
struct Score<'a> {
    #[serde(borrow)]
    name: Cow<'a, str>,
    score: i64,
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("invalid scores: {0}")]
    Input(#[from] serde_json::Error),
    #[error("total overflow for {0}")]
    Overflow(String),
    #[error("I/O: {0}")]
    Io(#[from] io::Error),
}

fn top_three<'a>(scores: &'a [Score<'_>]) -> Result<Vec<(&'a str, i64)>, Error> {
    let mut totals = HashMap::<&str, i64>::new();
    for Score { name, score } in scores {
        let total = totals.entry(name.as_ref()).or_default();
        *total = total
            .checked_add(*score)
            .ok_or_else(|| Error::Overflow(name.to_string()))?;
    }
    let mut rows: Vec<_> = totals.into_iter().collect();
    let by_rank = |(a, x): &(&str, i64), (b, y): &(&str, i64)| y.cmp(x).then_with(|| a.cmp(b));
    if rows.len() > 3 {
        rows.select_nth_unstable_by(3, by_rank);
        rows.truncate(3);
    }
    rows.sort_unstable_by(by_rank);
    Ok(rows)
}

fn run(mut input: impl Read, mut out: impl Write) -> Result<(), Error> {
    let mut data = Vec::new();
    input.read_to_end(&mut data)?;
    let scores: Vec<Score<'_>> = serde_json::from_slice(&data)?;
    for (name, total) in top_three(&scores)? {
        writeln!(out, "{name} {total}")?;
    }
    out.flush()?;
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run(io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_before_ranking_and_breaks_ties_by_name() -> Result<(), Error> {
        let input = br#"[{"name":"bob","score":9},{"name":"ann","score":5},
                        {"name":"cy","score":10},{"name":"ann","score":4},
                        {"name":"dee","score":1}]"#;
        let mut out = Vec::new();
        run(&input[..], &mut out)?;
        assert_eq!(out, b"cy 10\nann 9\nbob 9\n");
        Ok(())
    }

    #[test]
    fn breaks_ties_at_the_cutoff() -> Result<(), Error> {
        let input = br#"[{"name":"d","score":1},{"name":"c","score":1},
                        {"name":"b","score":1},{"name":"a","score":1}]"#;
        let mut out = Vec::new();
        run(&input[..], &mut out)?;
        assert_eq!(out, b"a 1\nb 1\nc 1\n");
        Ok(())
    }

    #[test]
    fn handles_fewer_than_three_names() -> Result<(), Error> {
        let mut out = Vec::new();
        run(&br#"[{"name":"ann","score":9}]"#[..], &mut out)?;
        assert_eq!(out, b"ann 9\n");
        Ok(())
    }

    #[test]
    fn rejects_a_missing_score() {
        let input = br#"[{"name":"x"}]"#;
        assert!(matches!(run(&input[..], Vec::new()), Err(Error::Input(_))));
    }

    #[test]
    fn overflow_writes_nothing() {
        let input = br#"[{"name":"x","score":9223372036854775807},{"name":"x","score":1}]"#;
        let mut out = Vec::new();
        assert!(matches!(run(&input[..], &mut out), Err(Error::Overflow(name)) if name == "x"));
        assert!(out.is_empty());
    }
}
```

```sh
cargo test
printf '%s\n' '[{"name":"ann","score":4},{"name":"ann","score":5}]' | cargo run --quiet
```

Expect `ann 9`. For four or more names, [`select_nth_unstable_by`](https://doc.rust-lang.org/std/primitive.slice.html#method.select_nth_unstable_by) puts fourth place at index 3. Sort only the three winners before it. Use the same tie break for selection and sorting to keep the cutoff deterministic.

A name without escapes stays a slice of `data`. An escaped name allocates once. Ranking borrows either kind, and only the overflow error copies a name. Names here come from the input, so the map keeps `std`'s randomized hasher. Test the CLI's `run` with a byte slice and a vector.
