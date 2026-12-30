use ledger::{Ledger, Transfer, post};

#[test]
fn settle_and_pay_fee_once() {
    let mut ledger = Ledger::default();
    let settlement = Transfer {
        receipt: 100,
        from: "E",
        to: "cash",
        amount: 1000,
    };
    let fee = Transfer {
        receipt: 101,
        from: "C",
        to: "fees",
        amount: 30,
    };
    let duplicate = Transfer {
        from: "escrow",
        to: "C",
        ..settlement
    };
    assert_eq!(post(&mut ledger, &[settlement, fee, duplicate]), Ok(2));
    assert_eq!(ledger.balance("cash"), Some(970));
    assert_eq!(ledger.balance("escrow"), Some(-1000));
    assert_eq!(ledger.balance("F"), Some(30));
}
