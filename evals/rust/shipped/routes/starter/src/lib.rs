use std::collections::HashMap;
use std::sync::Mutex;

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

#[derive(Default)]
pub struct Router {
    table: Mutex<HashMap<String, u32>>,
}

impl Router {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reload(&self, rows: &str) -> Result<usize, BadTable> {
        let fields: Vec<&str> = rows.split_whitespace().collect();
        for pair in fields.chunks(2) {
            let backend = pair.get(1).and_then(|text| text.parse().ok());
            let backend = backend.ok_or(BadTable)?;
            self.table
                .lock()
                .unwrap()
                .insert(pair[0].to_string(), backend);
        }
        Ok(fields.len() / 2)
    }

    pub fn resolve(&self, key: &str) -> Option<u32> {
        self.table.lock().unwrap().get(&key.to_string()).copied()
    }
}

pub fn replay(router: &Router, script: &str, threads: usize) -> Result<Vec<Batch>, BadLine> {
    let _ = threads;
    let mut batches = Vec::new();
    let mut open: Option<Batch> = None;
    for (index, line) in script.lines().enumerate() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields[..] {
            [] => {}
            ["?", key] => {
                let batch = open.get_or_insert_with(Batch::default);
                if let Some(backend) = router.resolve(key) {
                    batch.hits += 1;
                    batch.sum += u64::from(backend);
                }
            }
            ["=", ..] => {
                batches.extend(open.take());
                let rows = line.trim_start().strip_prefix('=').unwrap();
                router.reload(rows).map_err(|_| BadLine(index + 1))?;
            }
            _ => return Err(BadLine(index + 1)),
        }
    }
    batches.extend(open);
    Ok(batches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        let router = Router::new();
        assert_eq!(router.reload("a/x 7 b/y 9"), Ok(2));
        assert_eq!(router.resolve("b/y"), Some(9));
        let script = "? a/x\n? b/y\n= c/z 1\n? c/z\n";
        let batches = replay(&router, script, 1).unwrap();
        assert_eq!(
            batches,
            [Batch { hits: 2, sum: 16 }, Batch { hits: 1, sum: 1 }]
        );
    }
}
