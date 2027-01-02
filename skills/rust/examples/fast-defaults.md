# Start a binary with the fast defaults

Total request bytes per shard and per page from JSON lines on stdin. The [defaults](../references/defaults.md) go in before the first benchmark: a release profile, an allocator, a hasher chosen by who controls the keys, decoding that borrows from the input and lints that fail the build.

```sh
cargo new ingest
cd ingest
cargo add serde@1 --features derive
cargo add serde_json@1 rustc-hash@2 mimalloc@3
```

Append to `Cargo.toml`. In a workspace, put the same tables under `[workspace.lints]` and the root `[profile.release]`, then add `[lints] workspace = true` to each member.

```toml
[profile.release]
lto = "thin"
codegen-units = 1
debug = "line-tables-only"

[lints.rust]
unsafe_code = "forbid"

[lints.clippy]
or_fun_call = "warn"
debug_assert_with_mut_call = "warn"
cast_possible_truncation = "warn"
cast_possible_wrap = "warn"
cast_sign_loss = "warn"
format_push_string = "warn"
redundant_clone = "warn"
needless_collect = "warn"
large_futures = "warn"
```

Replace `src/main.rs`. Only the binary names the allocator. Shard IDs come from our own config, so `FxHashMap` is safe. Page names come from clients, so they keep the randomized `HashMap`.

```rust
use rustc_hash::FxHashMap;
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{self, BufWriter, Read, Write};
use std::process::ExitCode;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Borrows inside a collection. A bare `Vec<Cow<str>>` always allocates.
/// `transparent` keeps it a string on the wire. Without it `["x"]` also decodes.
#[derive(Deserialize)]
#[serde(transparent)]
struct Text<'a>(#[serde(borrow)] Cow<'a, str>);

#[derive(Deserialize)]
struct Hit<'a> {
    shard: u32,
    #[serde(borrow)]
    page: Cow<'a, str>,
    #[serde(borrow, default)]
    tags: Vec<Text<'a>>,
    bytes: u64,
}

#[derive(Debug, Default)]
struct Totals<'a> {
    by_shard: FxHashMap<u32, u64>,
    by_page: HashMap<Cow<'a, str>, u64>,
    tags: usize,
}

fn totals(input: &str) -> serde_json::Result<Totals<'_>> {
    let mut totals = Totals::default();
    for line in input.lines() {
        let hit: Hit<'_> = serde_json::from_str(line)?;
        let shard = totals.by_shard.entry(hit.shard).or_default();
        *shard = shard.saturating_add(hit.bytes);
        let page = totals.by_page.entry(hit.page).or_default();
        *page = page.saturating_add(hit.bytes);
        totals.tags += hit.tags.iter().filter(|tag| !tag.0.is_empty()).count();
    }
    Ok(totals)
}

fn run(input: &str, out: impl Write) -> io::Result<()> {
    let totals = totals(input)?;
    let mut shards: Vec<_> = totals.by_shard.into_iter().collect();
    shards.sort_unstable();
    let mut out = BufWriter::new(out);
    for (shard, bytes) in shards {
        writeln!(out, "{shard} {bytes}")?;
    }
    out.flush()
}

fn main() -> ExitCode {
    let mut input = String::new();
    let result = io::stdin()
        .lock()
        .read_to_string(&mut input)
        .and_then(|_| run(&input, io::stdout().lock()));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INPUT: &str = r#"{"shard":2,"page":"/a","tags":["x","y\n"],"bytes":5}
{"shard":1,"page":"/caf\u00e9","bytes":7}
{"shard":2,"page":"/café","bytes":1}
"#;

    #[test]
    fn borrows_plain_text_and_unescapes_the_rest() {
        let mut lines = INPUT.lines();
        let plain: Hit<'_> = serde_json::from_str(lines.next().unwrap()).unwrap();
        assert!(matches!(plain.page, Cow::Borrowed("/a")));
        assert!(matches!(plain.tags[0].0, Cow::Borrowed("x")));
        assert!(matches!(&plain.tags[1].0, Cow::Owned(tag) if tag == "y\n"));
        let escaped: Hit<'_> = serde_json::from_str(lines.next().unwrap()).unwrap();
        assert!(matches!(&escaped.page, Cow::Owned(page) if page == "/café"));
    }

    #[test]
    fn a_str_field_rejects_an_escape() {
        #[derive(Deserialize)]
        struct Strict<'a> {
            #[allow(dead_code)]
            page: &'a str,
        }
        assert!(serde_json::from_str::<Strict<'_>>(r#"{"page":"/a"}"#).is_ok());
        assert!(serde_json::from_str::<Strict<'_>>(r#"{"page":"\/a"}"#).is_err());
    }

    #[test]
    fn derived_types_accept_arrays_unless_told_otherwise() {
        let as_array = r#"[2,"/a",["x"],5]"#;
        assert!(serde_json::from_str::<Hit<'_>>(as_array).is_ok());
        let nested = r#"{"shard":2,"page":"/a","tags":[["x"]],"bytes":5}"#;
        assert!(serde_json::from_str::<Hit<'_>>(nested).is_err());
    }

    #[test]
    fn totals_merge_escaped_and_literal_keys() {
        let totals = totals(INPUT).unwrap();
        assert_eq!(totals.by_shard, FxHashMap::from_iter([(1, 7), (2, 6)]));
        assert_eq!(totals.by_page.len(), 2);
        assert_eq!(totals.by_page["/café"], 8);
        assert_eq!(totals.tags, 2);
    }

    #[test]
    fn a_bad_line_writes_nothing() {
        let mut out = Vec::new();
        assert!(run("{\"shard\":1,\"page\":\"/a\",\"bytes\":1}\nnope\n", &mut out).is_err());
        assert!(out.is_empty());
        run(INPUT, &mut out).unwrap();
        assert_eq!(out, b"1 7\n2 6\n");
    }
}
```

Run `cargo test`, then `cargo clippy --all-targets -- -D warnings` and `cargo build --release`. An unknown lint name is itself a warning, so a typo in the table fails the Clippy run.

- **Borrowing** — Plain text stays a view of `input`. An escape allocates only that field. In a scratch copy, change `tags` to `Vec<Cow<'a, str>>`. The values still match but the first test fails on `Cow::Borrowed`.
- **Shape** — A derived struct decodes from a JSON array of its fields as well as from an object. If only objects are valid, check that the line starts with `{` before decoding. In a scratch copy, remove `transparent`. The nested tag `[["x"]]` is then accepted and the array test fails.
- **Hasher** — Swap the two map types in a scratch copy. Everything passes. The difference is exposure: a client could then choose colliding page names. Pick by who controls the keys.
- **Allocator** — The static in `main.rs` covers this binary only. Library crates, and their integration tests, keep whatever the final binary chooses. [Allocation counters](../references/allocation-testing.md#enforce-a-hot-path-budget) belong in a separate test binary.
- **Profile** — `cargo build --release` picks up the root profile. Check the `Finished` line says `release`.
