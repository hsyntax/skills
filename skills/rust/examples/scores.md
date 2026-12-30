# Rank scores from JSON

For a small JSON array on stdin, sum repeated names and print the top three. Break ties by name. Reject invalid input or overflow before writing any rows. This example keeps the whole input in memory.

```sh
cargo new scores
cd scores
cargo add serde --features derive
cargo add serde_json thiserror
```

Replace `src/main.rs` with the following program.

```rust
use serde::Deserialize;
use std::collections::HashMap;
use std::io::{self, Read, Write};

#[derive(Deserialize)]
struct Score {
    name: String,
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

fn top_three(scores: &[Score]) -> Result<Vec<(&str, i64)>, Error> {
    let mut totals = HashMap::<&str, i64>::new();
    for Score { name, score } in scores {
        let total = totals.entry(name).or_default();
        *total = total
            .checked_add(*score)
            .ok_or_else(|| Error::Overflow(name.clone()))?;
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
    let scores: Vec<Score> = serde_json::from_slice(&data)?;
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

Expect `ann 9`. With more than three names, [`select_nth_unstable_by`](https://doc.rust-lang.org/std/primitive.slice.html#method.select_nth_unstable_by) puts the fourth row at index 3. The three rows before it are the winners, still unordered. Only those three need sorting. Use the same tie break in both steps so a tie at the cutoff cannot change the winners.

The ranked rows borrow the decoded names. Only an overflow error needs its own copy of a name. The tests pass a byte slice and a vector directly to the same function used by the CLI.
