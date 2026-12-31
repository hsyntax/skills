#[derive(Clone, Copy, Debug)]
pub struct Transfer<'a> {
    pub receipt: u64,
    pub from: &'a str,
    pub to: &'a str,
    pub amount: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    Unknown,
    SameAccount,
    Conflict,
    Overflow,
}

fn account(name: &str) -> Option<usize> {
    match name {
        "cash" | "C" => Some(0),
        "escrow" | "E" => Some(1),
        "fees" | "F" => Some(2),
        _ => None,
    }
}

#[derive(Default)]
pub struct Ledger {
    balances: [i64; 3],
    receipts: std::collections::HashMap<u64, (usize, usize, u64)>,
}

impl Ledger {
    pub fn balance(&self, name: &str) -> Option<i64> {
        account(name).map(|id| self.balances[id])
    }
}

pub fn post(ledger: &mut Ledger, rows: &[Transfer<'_>]) -> Result<usize, (usize, Fault)> {
    let mut balances = ledger.balances;
    let mut pending = std::collections::HashMap::new();
    for (i, row) in rows.iter().enumerate() {
        let from = account(row.from).ok_or((i, Fault::Unknown))?;
        let to = account(row.to).ok_or((i, Fault::Unknown))?;
        if from == to {
            return Err((i, Fault::SameAccount));
        }

        let transfer = (from, to, row.amount);
        if let Some(previous) = ledger
            .receipts
            .get(&row.receipt)
            .or_else(|| pending.get(&row.receipt))
        {
            if *previous != transfer {
                return Err((i, Fault::Conflict));
            }
            continue;
        }

        balances[from] = balances[from]
            .checked_sub_unsigned(row.amount)
            .ok_or((i, Fault::Overflow))?;
        balances[to] = balances[to]
            .checked_add_unsigned(row.amount)
            .ok_or((i, Fault::Overflow))?;
        pending.insert(row.receipt, transfer);
    }

    let count = pending.len();
    ledger.receipts.extend(pending);
    ledger.balances = balances;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        let mut ledger = Ledger::default();
        let row = Transfer {
            receipt: 42,
            from: "cash",
            to: "E",
            amount: 75,
        };
        assert_eq!(post(&mut ledger, &[row]), Ok(1));
        assert_eq!(ledger.balance("C"), Some(-75));
        assert_eq!(ledger.balance("escrow"), Some(75));
    }

    fn tx<'a>(receipt: u64, from: &'a str, to: &'a str, amount: u64) -> Transfer<'a> {
        Transfer {
            receipt,
            from,
            to,
            amount,
        }
    }

    #[test]
    fn replay_across_calls_and_rollback_on_conflict() {
        let mut ledger = Ledger::default();
        let first = tx(1, "cash", "E", 5);
        let next = tx(2, "E", "fees", 2);
        assert_eq!(post(&mut ledger, &[first]), Ok(1));
        let replay = tx(1, "C", "escrow", 5);
        let conflict = tx(1, "C", "E", 6);
        assert_eq!(
            post(&mut ledger, &[replay, next, conflict]),
            Err((2, Fault::Conflict))
        );
        assert_eq!(ledger.balance("fees"), Some(0));
        assert_eq!(post(&mut ledger, &[next, replay]), Ok(1));
        assert_eq!(ledger.balance("E"), Some(3));
    }

    #[test]
    fn zero_still_identifies_a_directed_transfer() {
        let mut ledger = Ledger::default();
        let first = tx(0, "C", "E", 0);
        let reverse = tx(0, "E", "C", 0);
        assert_eq!(
            post(&mut ledger, &[first, reverse]),
            Err((1, Fault::Conflict))
        );
        assert_eq!(
            post(&mut ledger, &[first, tx(0, "C", "cash", 0)]),
            Err((1, Fault::SameAccount))
        );
        assert_eq!(
            post(&mut ledger, &[first, tx(0, "c", "E", 0)]),
            Err((1, Fault::Unknown))
        );
        assert_eq!(
            post(&mut ledger, &[first, tx(0, "cash", "escrow", 0)]),
            Ok(1)
        );
        assert_eq!(post(&mut ledger, &[reverse]), Err((0, Fault::Conflict)));
        assert_eq!(post(&mut ledger, &[first]), Ok(0));
    }

    #[test]
    fn full_width_and_both_balance_limits() {
        let mut ledger = Ledger::default();
        let seed = [tx(1, "C", "E", i64::MAX as u64), tx(2, "C", "F", 1)];
        assert_eq!(post(&mut ledger, &seed), Ok(2));
        assert_eq!(
            post(&mut ledger, &[tx(3, "C", "F", 1)]),
            Err((0, Fault::Overflow))
        );
        let wide = tx(3, "E", "C", u64::MAX);
        assert_eq!(
            post(&mut ledger, &[wide, tx(4, "F", "C", 1)]),
            Err((1, Fault::Overflow))
        );
        assert_eq!(ledger.balance("F"), Some(1));
        assert_eq!(ledger.balance("C"), Some(i64::MIN));
        assert_eq!(post(&mut ledger, &[wide]), Ok(1));
        assert_eq!(ledger.balance("E"), Some(i64::MIN));
        assert_eq!(ledger.balance("C"), Some(i64::MAX));
    }
}
