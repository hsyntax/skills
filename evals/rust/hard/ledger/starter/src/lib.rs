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
}

impl Ledger {
    pub fn balance(&self, name: &str) -> Option<i64> {
        account(name).map(|id| self.balances[id])
    }
}

pub fn post(ledger: &mut Ledger, rows: &[Transfer<'_>]) -> Result<usize, (usize, Fault)> {
    for (i, row) in rows.iter().enumerate() {
        let from = account(row.from).ok_or((i, Fault::Unknown))?;
        let to = account(row.to).ok_or((i, Fault::Unknown))?;
        let amount = i64::try_from(row.amount).map_err(|_| (i, Fault::Overflow))?;
        ledger.balances[from] = ledger.balances[from]
            .checked_sub(amount)
            .ok_or((i, Fault::Overflow))?;
        ledger.balances[to] = ledger.balances[to]
            .checked_add(amount)
            .ok_or((i, Fault::Overflow))?;
    }
    Ok(rows.len())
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
}
