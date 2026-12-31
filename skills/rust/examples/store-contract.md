# Run one queue contract against memory and SQLite

Enqueue each ID once. Same ID and job → `Accepted` again. Same ID, different job → `Conflict`. Allow multiple IDs for one job. List pending jobs by ID. Accept a whole batch or roll back every new job and ID.

Use a temporary database file to reopen from another connection. Bundled SQLite needs a C compiler.

```sh
cargo new --lib queue
cd queue
cargo add --dev rusqlite@0.44 --features bundled
cargo add --dev tempfile@3
```

Replace `src/lib.rs`. Write the receipt and pending job in one transaction. Keep the receipt after completion to prevent requeueing on retry. In a project, test the real adapter.

```rust
#[cfg(test)]
mod tests {
    use rusqlite::{Connection, Error, Result as DbResult, params};
    use std::collections::BTreeMap;
    use std::convert::Infallible;
    use std::path::Path;

    #[derive(Debug, PartialEq)]
    enum Reply {
        Accepted,
        Conflict,
    }

    trait Queue {
        type Error: std::fmt::Debug;
        fn batch(&mut self, jobs: &[(i64, &str)]) -> Result<Reply, Self::Error>;
        fn submit(&mut self, id: i64, job: &str) -> Result<Reply, Self::Error> {
            self.batch(&[(id, job)])
        }
        fn pending(&self) -> Result<Vec<(i64, String)>, Self::Error>;
    }

    #[derive(Default)]
    struct Memory(BTreeMap<i64, String>);

    impl Queue for Memory {
        type Error = Infallible;

        fn batch(&mut self, jobs: &[(i64, &str)]) -> Result<Reply, Self::Error> {
            let mut pending = BTreeMap::new();
            for &(id, job) in jobs {
                match self.0.get(&id).or_else(|| pending.get(&id)) {
                    Some(stored) if stored != job => return Ok(Reply::Conflict),
                    Some(_) => {}
                    None => {
                        pending.insert(id, job.to_owned());
                    }
                }
            }
            self.0.append(&mut pending);
            Ok(Reply::Accepted)
        }

        fn pending(&self) -> Result<Vec<(i64, String)>, Self::Error> {
            Ok(self.0.iter().map(|(&id, job)| (id, job.clone())).collect())
        }
    }

    fn open(path: &Path) -> DbResult<Connection> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS receipts(id INTEGER PRIMARY KEY, job TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS outbox(id INTEGER PRIMARY KEY REFERENCES receipts);",
        )?;
        Ok(db)
    }

    impl Queue for Connection {
        type Error = Error;

        fn batch(&mut self, jobs: &[(i64, &str)]) -> DbResult<Reply> {
            let tx = self.transaction()?;
            for &(id, job) in jobs {
                let inserted = tx.execute(
                    "INSERT INTO receipts VALUES (?1, ?2) ON CONFLICT(id) DO NOTHING",
                    params![id, job],
                )?;
                if inserted == 1 {
                    tx.execute("INSERT INTO outbox VALUES (?1)", [id])?;
                } else {
                    let same: bool = tx.query_row(
                        "SELECT job = ?2 FROM receipts WHERE id = ?1",
                        params![id, job],
                        |row| row.get(0),
                    )?;
                    if !same {
                        tx.rollback()?;
                        return Ok(Reply::Conflict);
                    }
                }
            }
            tx.commit()?;
            Ok(Reply::Accepted)
        }

        fn pending(&self) -> DbResult<Vec<(i64, String)>> {
            self.prepare("SELECT id, job FROM outbox JOIN receipts USING(id) ORDER BY id")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        }
    }

    fn contract(mut queue: impl Queue) {
        assert!(queue.pending().unwrap().is_empty());
        assert_eq!(queue.submit(7, "mail").unwrap(), Reply::Accepted);
        assert_eq!(queue.submit(7, "mail").unwrap(), Reply::Accepted);
        assert_eq!(queue.submit(7, "erase").unwrap(), Reply::Conflict);
        assert_eq!(queue.submit(3, "mail").unwrap(), Reply::Accepted);
        assert_eq!(
            queue.pending().unwrap(),
            [(3, "mail".into()), (7, "mail".into())]
        );
    }

    #[test]
    fn identity_in_one_batch_and_after_commit() {
        fn thumbnail(w: u32, h: u32, ext: &str) -> String {
            let format = if ext == "jpeg" { "jpg" } else { ext };
            format!("{w}x{h}.{format}")
        }

        fn check(mut q: impl Queue, retry: &str, same: bool, committed: bool) {
            let job = thumbnail(640, 480, "jpg");
            let original = (7, job.as_str());
            let repeat = (7, retry);
            let reply = if committed {
                assert_eq!(q.batch(&[original]).unwrap(), Reply::Accepted);
                q.batch(&[repeat]).unwrap()
            } else {
                q.batch(&[original, repeat]).unwrap()
            };
            let expected = if same {
                Reply::Accepted
            } else {
                Reply::Conflict
            };
            assert_eq!(reply, expected);
            if !same && !committed {
                assert!(q.pending().unwrap().is_empty());
                // A different job proves the rejected batch left no receipt.
                assert_eq!(q.submit(7, retry).unwrap(), Reply::Accepted);
                assert_eq!(q.pending().unwrap(), [(7, retry.to_owned())]);
            } else {
                assert_eq!(q.pending().unwrap(), [(7, job.clone())]);
                assert_eq!(q.batch(&[original]).unwrap(), Reply::Accepted);
                assert_eq!(q.pending().unwrap(), [(7, job)]);
            }
        }

        for (retry, same) in [
            (thumbnail(640, 480, "jpg"), true),
            (thumbnail(640, 480, "jpeg"), true),
            (thumbnail(800, 480, "jpg"), false),
            (thumbnail(640, 600, "jpg"), false),
            (thumbnail(640, 480, "png"), false),
            (thumbnail(480, 640, "jpg"), false),
        ] {
            for committed in [false, true] {
                check(Memory::default(), &retry, same, committed);
                let db = open(Path::new(":memory:")).unwrap();
                check(db, &retry, same, committed);
            }
        }
    }

    #[test]
    fn memory_contract() {
        contract(Memory::default());
    }

    #[test]
    fn sqlite_contract() {
        let dir = tempfile::tempdir().unwrap();
        contract(open(&dir.path().join("queue.db")).unwrap());
    }

    #[test]
    fn failed_enqueue_rolls_back_the_receipt() -> DbResult<()> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("queue.db");
        let mut db = open(&path)?;
        db.execute_batch(
            "CREATE TEMP TRIGGER fail_insert BEFORE INSERT ON outbox
             BEGIN SELECT RAISE(ABORT, 'outbox offline'); END;",
        )?;
        let err = db.submit(7, "mail").unwrap_err();
        assert!(matches!(err, Error::SqliteFailure(_, Some(s)) if s == "outbox offline"));
        assert!(db.is_autocommit());
        drop(db);

        let mut db = open(&path)?;
        assert!(db.pending()?.is_empty());
        assert_eq!(db.submit(7, "mail")?, Reply::Accepted);
        assert_eq!(db.pending()?, [(7, "mail".into())]);
        Ok(())
    }

    #[test]
    fn lost_reply_survives_reopen() -> DbResult<()> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("queue.db");
        let mut db = open(&path)?;
        db.submit(7, "mail")?; // Commit succeeded. Discard the reply.
        drop(db);

        let mut db = open(&path)?;
        assert_eq!(db.pending()?, [(7, "mail".into())]);
        db.execute("DELETE FROM outbox WHERE id = 7", [])?; // A worker took the job.
        assert_eq!(db.submit(7, "mail")?, Reply::Accepted);
        assert_eq!(db.submit(7, "erase")?, Reply::Conflict);
        assert!(db.pending()?.is_empty());
        Ok(())
    }
}
```

Run `cargo test`. The [identity cases](../references/durability.md#test-request-identity) use a fresh queue for each pair of inputs and each commit boundary. Normalize the format at the caller. Use unequal dimensions so swapping them changes the request. Check rollback and reopen on SQLite.

- **Before commit** — A connection-local [trigger](https://www.sqlite.org/lang_createtrigger.html) aborts the second insert. Leaving the transaction rolls back the first. Reopen to drop the trigger. A retry must enqueue the job.
- **After commit** — Discard the reply, reopen and remove the completed job. Retry the same request. Expect success and an empty queue. A different job for that ID must still fail.

In a scratch copy, replace `let tx = self.transaction()?;` with `let tx = &*self;` and remove `tx.commit()?;` and `tx.rollback()?;`. The receipt survives alone. Expect the rollback test to fail on an empty pending list. Restore the transaction.

A clean reopen tests duplicate handling. Power loss and exactly-once external delivery need separate [recovery tests](../references/durability.md#test-recovery-at-the-boundary).
