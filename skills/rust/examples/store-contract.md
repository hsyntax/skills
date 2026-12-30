# Run one queue contract against memory and SQLite

Submitting an ID and job accepts a new request once. Repeating the request returns the same acceptance. Reusing the ID for a different job is a conflict. Two IDs can carry the same job. Pending work is listed by ID.

Use a real temporary database file so a second connection can recover the first connection's state. The bundled SQLite build needs a C compiler.

```sh
cargo new --lib queue
cd queue
cargo add --dev rusqlite@0.44 --features bundled
cargo add --dev tempfile@3
```

Replace `src/lib.rs` with this test fixture. In an existing project, use the actual adapter in the contract test. Here the SQL transaction records both the receipt and the pending job. The receipt outlives the job so a late retry cannot enqueue it again.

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
        fn submit(&mut self, id: i64, job: &str) -> Result<Reply, Self::Error>;
        fn pending(&self) -> Result<Vec<(i64, String)>, Self::Error>;
    }

    #[derive(Default)]
    struct Memory(BTreeMap<i64, String>);

    impl Queue for Memory {
        type Error = Infallible;

        fn submit(&mut self, id: i64, job: &str) -> Result<Reply, Self::Error> {
            let stored = self.0.entry(id).or_insert_with(|| job.to_owned());
            Ok(if stored == job {
                Reply::Accepted
            } else {
                Reply::Conflict
            })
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

        fn submit(&mut self, id: i64, job: &str) -> DbResult<Reply> {
            let tx = self.transaction()?;
            let inserted = tx.execute(
                "INSERT INTO receipts VALUES (?1, ?2) ON CONFLICT(id) DO NOTHING",
                params![id, job],
            )?;
            let reply = if inserted == 1 {
                tx.execute("INSERT INTO outbox VALUES (?1)", [id])?;
                Reply::Accepted
            } else {
                let same: bool = tx.query_row(
                    "SELECT job = ?2 FROM receipts WHERE id = ?1",
                    params![id, job],
                    |row| row.get(0),
                )?;
                if same {
                    Reply::Accepted
                } else {
                    Reply::Conflict
                }
            };
            tx.commit()?;
            Ok(reply)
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

Run `cargo test`. The same `contract` function checks both implementations. The two SQLite-only tests exercise guarantees the in-memory replacement cannot establish.

- **Failure before commit.** A connection-local [trigger](https://www.sqlite.org/lang_createtrigger.html) aborts the second insert. The error leaves the transaction scope and rolls back the first insert. Reopening removes the temporary trigger. Retrying must actually enqueue the job. To check sensitivity in a scratch copy, replace `let tx = self.transaction()?;` with `let tx = &*self;` and remove `tx.commit()?;`. The receipt survives on its own and the final pending list is empty. Restore the transaction.
- **Failure after commit.** Discard the reply, reopen, then remove the pending row to simulate completed work. Retrying the original request must succeed without recreating the job. A conflicting payload must still fail.

This tests a clean reopen and duplicate submission. It does not simulate power loss or ensure that an external worker delivers exactly once. See [recovery tests](../references/durability.md#test-recovery-at-the-boundary) for stronger failure models.
