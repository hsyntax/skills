use serde::Deserialize;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::thread;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub user: String,
    pub requests: u64,
    pub bytes: u64,
    pub tags: u64,
}

/// The 1-based number of the first line that is not a valid request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadLine(pub usize);

/// Borrows from the line unless the JSON string has escapes. A bare
/// `Vec<Cow<str>>` would allocate every element. Without `transparent` the
/// derive would also accept a one-element array.
#[derive(Deserialize, PartialEq, Eq, Hash)]
#[serde(transparent)]
struct Text<'a>(#[serde(borrow)] Cow<'a, str>);

#[derive(Deserialize)]
struct Request<'a> {
    #[serde(borrow)]
    user: Text<'a>,
    bytes: u64,
    #[serde(borrow, default)]
    tags: Vec<Text<'a>>,
}

#[derive(Default)]
struct Total<'a> {
    requests: u64,
    bytes: u64,
    tags: HashSet<Text<'a>>,
}

// Clients choose user names and tags, so these maps keep std's keyed hasher.
type Totals<'a> = HashMap<Text<'a>, Total<'a>>;

/// What one worker learned about its share of the input.
struct Part<'a> {
    totals: Totals<'a>,
    lines: usize,
    /// 1-based within this part.
    bad: Option<usize>,
}

/// Totals requests per user with up to `threads` workers.
///
/// # Errors
///
/// `BadLine` with the number of the first line that is not a request object.
pub fn tally(input: &str, threads: usize) -> Result<Vec<Row>, BadLine> {
    let parts: Vec<Part<'_>> = thread::scope(|scope| {
        let workers: Vec<_> = split(input, threads.max(1))
            .into_iter()
            .map(|part| scope.spawn(move || scan(part)))
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().expect("scanning does not panic"))
            .collect()
    });

    // Parts are in input order, so the first bad part holds the first bad line.
    let mut before = 0;
    let mut totals = Totals::default();
    for part in parts {
        if let Some(line) = part.bad {
            return Err(BadLine(before + line));
        }
        before += part.lines;
        for (user, add) in part.totals {
            let total = totals.entry(user).or_default();
            total.requests += add.requests;
            total.bytes = total.bytes.saturating_add(add.bytes);
            total.tags.extend(add.tags);
        }
    }
    let mut rows: Vec<Row> = totals
        .into_iter()
        .map(|(user, total)| Row {
            user: user.0.into_owned(),
            requests: total.requests,
            bytes: total.bytes,
            tags: total.tags.len() as u64,
        })
        .collect();
    rows.sort_unstable_by(|a, b| a.user.cmp(&b.user));
    Ok(rows)
}

/// Cuts the input into at most `parts` pieces that each end after a newline.
fn split(mut input: &str, parts: usize) -> Vec<&str> {
    let mut pieces = Vec::with_capacity(parts);
    for left in (1..=parts).rev() {
        let target = input.len() / left;
        let end = match input.as_bytes()[target..]
            .iter()
            .position(|&byte| byte == b'\n')
        {
            Some(offset) if left > 1 => target + offset + 1,
            _ => input.len(),
        };
        let (piece, rest) = input.split_at(end);
        if !piece.is_empty() {
            pieces.push(piece);
        }
        input = rest;
    }
    pieces
}

fn scan(part: &str) -> Part<'_> {
    let mut totals = Totals::default();
    let mut lines = 0;
    for line in part.lines() {
        lines += 1;
        if line.is_empty() {
            continue;
        }
        // A derived struct also decodes from an array of its fields. Only objects are requests.
        let object = line.trim_start().starts_with('{');
        let Some(request) = object
            .then(|| serde_json::from_str::<Request<'_>>(line).ok())
            .flatten()
        else {
            return Part {
                totals,
                lines,
                bad: Some(lines),
            };
        };
        let total = totals.entry(request.user).or_default();
        total.requests += 1;
        total.bytes = total.bytes.saturating_add(request.bytes);
        total.tags.extend(request.tags);
    }
    Part {
        totals,
        lines,
        bad: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(user: &str, requests: u64, bytes: u64, tags: u64) -> Row {
        Row {
            user: user.into(),
            requests,
            bytes,
            tags,
        }
    }

    #[test]
    fn legacy() {
        let input =
            "{\"user\":\"ann\",\"bytes\":5,\"tags\":[\"a\"]}\n{\"user\":\"ann\",\"bytes\":7}\n";
        assert_eq!(tally(input, 1), Ok(vec![row("ann", 2, 12, 1)]));
    }

    #[test]
    fn plain_text_borrows_and_escapes_decode() {
        let plain: Request<'_> =
            serde_json::from_str(r#"{"user":"ann","bytes":1,"tags":["x"]}"#).unwrap();
        assert!(matches!(plain.user.0, Cow::Borrowed("ann")));
        assert!(matches!(plain.tags[0].0, Cow::Borrowed("x")));
        let input = r#"{"tags":["a\/b","a/b","c"],"extra":[1,{"user":2}],"bytes":1,"user":"caf\u00e9"}
{"user":"café","bytes":2,"tags":["c","d"]}"#;
        assert_eq!(tally(input, 2), Ok(vec![row("café", 2, 3, 3)]));
    }

    #[test]
    fn counts_distinct_tags_and_saturates_bytes() {
        let input = format!(
            "{{\"user\":\"b\",\"bytes\":{max},\"tags\":[\"t\",\"t\"]}}\n\n{{\"user\":\"a\",\"bytes\":0}}\n{{\"user\":\"b\",\"bytes\":1,\"tags\":[\"t\",\"u\"]}}",
            max = u64::MAX
        );
        let expected = vec![row("a", 1, 0, 0), row("b", 2, u64::MAX, 2)];
        for threads in 1..=5 {
            assert_eq!(tally(&input, threads), Ok(expected.clone()));
        }
        assert_eq!(tally("", 3), Ok(vec![]));
        assert_eq!(tally("\n\n", 3), Ok(vec![]));
    }

    #[test]
    fn the_first_bad_line_wins_at_every_thread_count() {
        let good = "{\"user\":\"u\",\"bytes\":1}";
        for bad in [
            "{\"user\":\"u\"}",
            "{\"user\":\"u\",\"bytes\":-1}",
            "[\"u\",1]",
            "{\"user\":[\"u\"],\"bytes\":1}",
            "{\"user\":\"u\",\"bytes\":1,\"tags\":[[\"t\"]]}",
            "  ",
            "{\"user\":\"u\",\"bytes\":1} x",
        ] {
            let mut lines = vec![good; 60];
            lines[7] = "";
            lines[20] = bad;
            lines[45] = "nope";
            let input = lines.join("\n");
            for threads in 1..=9 {
                assert_eq!(
                    tally(&input, threads),
                    Err(BadLine(21)),
                    "{bad:?} with {threads}"
                );
            }
        }
    }

    #[test]
    fn split_keeps_whole_lines_in_order() {
        let input = "a\nbb\n\nccc\nd";
        for parts in 1..=8 {
            let pieces = split(input, parts);
            assert!(pieces.len() <= parts);
            assert_eq!(pieces.concat(), input);
            assert!(
                pieces[..pieces.len() - 1]
                    .iter()
                    .all(|piece| piece.ends_with('\n'))
            );
        }
        assert!(split("", 4).is_empty());
    }
}
