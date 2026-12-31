use ledger::{Fault, Ledger, Transfer, post};

const NAMES: [[&str; 2]; 3] = [["cash", "C"], ["escrow", "E"], ["fees", "F"]];
type Record = (u64, usize, usize, u64);

fn tx(receipt: u64, from: &'static str, to: &'static str, amount: u64) -> Transfer<'static> {
    Transfer {
        receipt,
        from,
        to,
        amount,
    }
}

// Recompute from the journal in wide arithmetic after every tentative append.
fn totals(journal: &[Record]) -> [i128; 3] {
    let mut sums = [0; 3];
    for &(_, from, to, amount) in journal {
        sums[from] -= i128::from(amount);
        sums[to] += i128::from(amount);
    }
    sums
}

fn append(journal: &mut Vec<Record>, rows: &[Transfer<'_>]) -> Result<usize, (usize, Fault)> {
    let start = journal.len();
    for (i, row) in rows.iter().enumerate() {
        let id = |name| {
            NAMES
                .iter()
                .position(|pair| pair.contains(&name))
                .ok_or((i, Fault::Unknown))
        };
        let (a, b) = (id(row.from)?, id(row.to)?);
        if a == b {
            return Err((i, Fault::SameAccount));
        }
        let entry = (row.receipt, a, b, row.amount);
        if journal.contains(&entry) {
            continue;
        }
        if journal.iter().any(|r| r.0 == row.receipt) {
            return Err((i, Fault::Conflict));
        }
        journal.push(entry);
        if totals(journal).iter().any(|&n| i64::try_from(n).is_err()) {
            return Err((i, Fault::Overflow));
        }
    }
    Ok(journal.len() - start)
}

fn trace(batches: &[&[Transfer<'_>]]) {
    let mut ledger = Ledger::default();
    let mut journal = Vec::new();
    assert_eq!(ledger.balance("cash "), None);
    for &rows in batches {
        let start = journal.len();
        let expected = append(&mut journal, rows);
        if expected.is_err() {
            journal.truncate(start);
        }
        assert_eq!(post(&mut ledger, rows), expected, "{batches:?}");
        for (names, balance) in NAMES.iter().zip(totals(&journal)) {
            for name in names {
                assert_eq!(ledger.balance(name), Some(balance as i64), "{batches:?}");
            }
        }
    }
}

#[test]
fn paired_rows_and_individual_retries() {
    let seed = tx(0, "cash", "E", 1);
    // Run each identity change against a pending receipt and a committed one.
    // After an aborted batch the rejected input can claim the ID on retry.
    for retry in [
        seed,
        tx(0, "C", "escrow", 1),
        tx(0, "fees", "E", 1),
        tx(0, "cash", "F", 1),
        tx(0, "cash", "E", 2),
        tx(0, "E", "cash", 1),
    ] {
        trace(&[&[seed, retry], &[retry], &[seed]]);
        trace(&[&[seed], &[retry], &[seed]]);
    }
    let choices = [
        tx(0, "C", "escrow", 1),
        tx(0, "C", "escrow", 0),
        tx(0, "F", "E", 1),
        tx(0, "C", "fees", 1),
        tx(0, "cash", "C", 1),
        tx(0, "c", "E", 1),
        tx(1, "E", "F", 0),
        tx(1, "F", "E", 0),
        tx(1, "escrow", "fees", 0),
        tx(2, "E", "C", 3),
        tx(2, "C", "cash ", 3),
        tx(2, "E", "C", 4),
        tx(3, "F", "E", i64::MAX as u64),
    ];
    for x in choices {
        for y in choices {
            trace(&[&[], &[seed], &[x, y], &[y], &[x], &[seed]]);
        }
    }
}

#[test]
fn debit_credit_limits_and_replays_at_extremes() {
    let max = tx(0, "C", "E", i64::MAX as u64);
    let one = tx(1, "C", "F", 1);
    let swing = tx(u64::MAX, "E", "C", u64::MAX);
    let credit = tx(2, "F", "C", 1);
    let debit = tx(3, "E", "F", 1);
    trace(&[
        &[max, one],
        &[swing, credit, debit],
        &[swing, debit, credit],
        &[swing, swing],
        &[swing, tx(0, "E", "C", 1)],
        &[credit, tx(4, "C", "F", 1)],
        &[tx(4, "C", "F", 1), credit],
    ]);
}

#[test]
fn late_rejection_and_corrected_resubmission() {
    let mut ledger = Ledger::default();
    let original = tx(0, "C", "F", 2);
    assert_eq!(post(&mut ledger, &[original]), Ok(1));
    let mut batch: Vec<_> = (1..=1024).map(|i| tx(i, "C", "E", 1)).collect();
    batch.push(tx(0, "cash", "fees", 1));
    batch.push(tx(5, "F", "", 1));
    assert_eq!(post(&mut ledger, &batch), Err((1024, Fault::Conflict)));
    assert_eq!(ledger.balance("E"), Some(0));
    batch.truncate(1024);
    batch[0].amount = 2;
    assert_eq!(post(&mut ledger, &batch), Ok(1024));
    assert_eq!(post(&mut ledger, &[original]), Ok(0));
    assert_eq!(ledger.balance("cash"), Some(-1027));
}
