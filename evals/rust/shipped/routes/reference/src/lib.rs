use arc_swap::ArcSwap;
use rustc_hash::FxHashMap;
use std::sync::Arc;
use std::thread;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadTable;

/// The 1-based number of the first script line that could not be applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadLine(pub usize);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Batch {
    pub hits: u64,
    pub sum: u64,
}

type Table = FxHashMap<Box<str>, u32>;

/// Below this many lookups a batch is cheaper to run on the calling thread.
const PARALLEL: usize = 2048;

#[derive(Default)]
pub struct Router {
    table: ArcSwap<Table>,
}

impl Router {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the whole table. Lookups see the old table until the new one is complete.
    ///
    /// # Errors
    ///
    /// `BadTable` for an odd number of fields, a backend that is not a `u32` or a
    /// repeated key. The previous table stays in effect.
    pub fn reload(&self, rows: &str) -> Result<usize, BadTable> {
        let mut table = Table::default();
        let mut fields = rows.split_whitespace();
        while let Some(key) = fields.next() {
            let backend = fields.next().and_then(|text| text.parse().ok());
            if table.insert(key.into(), backend.ok_or(BadTable)?).is_some() {
                return Err(BadTable);
            }
        }
        let routes = table.len();
        self.table.store(Arc::new(table));
        Ok(routes)
    }

    #[must_use]
    pub fn resolve(&self, key: &str) -> Option<u32> {
        self.table.load().get(key).copied()
    }
}

/// Runs a script of `= table` and `? key` lines and totals each run of lookups.
///
/// # Errors
///
/// `BadLine` for the first line that is neither command or whose table is rejected.
pub fn replay(router: &Router, script: &str, threads: usize) -> Result<Vec<Batch>, BadLine> {
    let mut batches = Vec::new();
    let mut keys = Vec::new();
    for (index, line) in script.lines().enumerate() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix('?') {
            let mut fields = rest.split_whitespace();
            match (fields.next(), fields.next()) {
                (Some(key), None) if rest.starts_with(char::is_whitespace) => keys.push(key),
                _ => return Err(BadLine(index + 1)),
            }
        } else if let Some(rows) = line.strip_prefix('=') {
            if !(rows.is_empty() || rows.starts_with(char::is_whitespace)) {
                return Err(BadLine(index + 1));
            }
            flush(router, &mut keys, threads, &mut batches);
            router.reload(rows).map_err(|BadTable| BadLine(index + 1))?;
        } else if !line.is_empty() {
            return Err(BadLine(index + 1));
        }
    }
    flush(router, &mut keys, threads, &mut batches);
    Ok(batches)
}

fn flush(router: &Router, keys: &mut Vec<&str>, threads: usize, batches: &mut Vec<Batch>) {
    if keys.is_empty() {
        return;
    }
    // One snapshot for the whole batch, shared by every worker.
    let table = router.table.load_full();
    let workers = threads.clamp(1, keys.len().div_ceil(PARALLEL));
    let batch = if workers == 1 {
        total(&table, keys)
    } else {
        let size = keys.len().div_ceil(workers);
        thread::scope(|scope| {
            let parts: Vec<_> = keys
                .chunks(size)
                .map(|part| scope.spawn(|| total(&table, part)))
                .collect();
            parts.into_iter().fold(Batch::default(), |all, part| {
                let part = part.join().expect("lookups do not panic");
                Batch {
                    hits: all.hits + part.hits,
                    sum: all.sum + part.sum,
                }
            })
        })
    };
    batches.push(batch);
    keys.clear();
}

fn total(table: &Table, keys: &[&str]) -> Batch {
    let mut batch = Batch::default();
    for backend in keys.iter().filter_map(|&key| table.get(key)) {
        batch.hits += 1;
        batch.sum += u64::from(*backend);
    }
    batch
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn batch(hits: u64, sum: u64) -> Batch {
        Batch { hits, sum }
    }

    #[test]
    fn legacy() {
        let router = Router::new();
        assert_eq!(router.reload("a/x 7 b/y 9"), Ok(2));
        assert_eq!(router.resolve("b/y"), Some(9));
        let script = "? a/x\n? b/y\n= c/z 1\n? c/z\n";
        let batches = replay(&router, script, 1).unwrap();
        assert_eq!(batches, [batch(2, 16), batch(1, 1)]);
    }

    #[test]
    fn reload_replaces_and_a_bad_table_changes_nothing() {
        let router = Router::new();
        assert_eq!(router.reload("a 1 b 2"), Ok(2));
        assert_eq!(router.reload(" b 3\n c 4 "), Ok(2));
        assert_eq!(router.resolve("a"), None);
        for bad in ["d 5 b", "d 5 e x", "d 5 d 6", "d 4294967296", "d -1"] {
            assert_eq!(router.reload(bad), Err(BadTable), "{bad}");
            let seen = ["a", "b", "c", "d"].map(|key| router.resolve(key));
            assert_eq!(seen, [None, Some(3), Some(4), None]);
        }
        assert_eq!(router.reload(""), Ok(0));
        assert_eq!(router.resolve("b"), None);
    }

    #[test]
    fn batches_split_at_tables_and_count_only_hits() {
        let router = Router::new();
        let max = u64::from(u32::MAX);
        let script = format!(
            "? early\n\n? early\n= a {max} b {max}\n=\n= a {max} b {max}\n? a\n\n? b\n? c\n? a\n"
        );
        let batches = replay(&router, &script, 3).unwrap();
        assert_eq!(batches, [batch(0, 0), batch(3, 3 * max)]);
    }

    #[test]
    fn large_batches_agree_at_every_thread_count() {
        let mut script = String::from("=");
        for n in 0..500 {
            script += &format!(" k{n} {}", u32::MAX - n);
        }
        script.push('\n');
        for n in 0..3 * PARALLEL + 7 {
            script += &format!("? k{}\n", n % 700);
        }
        let expected = replay(&Router::new(), &script, 1).unwrap();
        assert_eq!(expected.len(), 1);
        assert!(expected[0].hits < 3 * PARALLEL as u64 && expected[0].sum > u64::from(u32::MAX));
        for threads in [2, 3, 8, 64] {
            assert_eq!(replay(&Router::new(), &script, threads).unwrap(), expected);
        }
    }

    #[test]
    fn the_first_bad_line_is_reported_after_earlier_lines_apply() {
        let router = Router::new();
        for (bad, line) in [
            ("?", 3),
            ("? a b", 3),
            ("x", 3),
            ("= a", 3),
            ("?a", 3),
            ("=a 1", 3),
        ] {
            let script = format!("= a 1\n\n{bad}\n= a 2\n");
            assert_eq!(replay(&router, &script, 2), Err(BadLine(line)), "{bad}");
            assert_eq!(router.resolve("a"), Some(1));
        }
    }

    #[test]
    fn readers_see_whole_tables_in_order() {
        let router = Router::new();
        let table = |version: u32| {
            (0..200)
                .map(|n| format!("k{n} {version} "))
                .collect::<String>()
        };
        router.reload(&table(0)).unwrap();
        let done = AtomicBool::new(false);
        thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| {
                    let mut last = 0;
                    while !done.load(Ordering::Relaxed) {
                        for n in [0, 199, 57] {
                            let seen = router.resolve(&format!("k{n}")).expect("always routed");
                            assert!(seen >= last, "version went from {last} to {seen}");
                            last = seen;
                        }
                    }
                });
            }
            for version in 1..=400 {
                router.reload(&table(version)).unwrap();
                assert_eq!(router.reload("k0 9 k0 9"), Err(BadTable));
            }
            done.store(true, Ordering::Relaxed);
        });
    }
}
