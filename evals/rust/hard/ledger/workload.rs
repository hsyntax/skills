use ledger::{Fault, Ledger, Transfer, post};
use std::hint::black_box;

fn row(receipt: u64) -> Transfer<'static> {
    Transfer {
        receipt,
        from: "C",
        to: "E",
        amount: 1,
    }
}

pub fn workload(case: &str) -> (u64, Box<dyn FnMut() -> u64>) {
    match case {
        "retries" => {
            let mut ledger = Ledger::default();
            let seed: Vec<_> = (0..16384).map(row).collect();
            assert_eq!(post(&mut ledger, &seed), Ok(16384));
            let mut next = 16384;
            (
                512,
                Box::new(move || {
                    let mut count = 0;
                    for _ in 0..32 {
                        let mut batch = [row(0); 17];
                        for t in &mut batch[..16] {
                            t.receipt = next;
                            next += 1;
                        }
                        batch[16].amount = 2;
                        assert_eq!(
                            post(&mut ledger, black_box(&batch)),
                            Err((16, Fault::Conflict))
                        );
                        batch[16].amount = 1;
                        count += post(&mut ledger, black_box(&batch)).unwrap();
                    }
                    assert_eq!(ledger.balance("E"), Some(next as i64));
                    count as u64
                }),
            )
        }
        "replays" => {
            let mut rows: Vec<_> = (0..65536).map(|i| row(i % 128)).collect();
            for t in &mut rows[128..] {
                t.from = "cash";
                t.to = "escrow";
            }
            (
                128,
                Box::new(move || {
                    let mut ledger = Ledger::default();
                    assert_eq!(post(&mut ledger, black_box(&rows[..64])), Ok(64));
                    assert_eq!(post(&mut ledger, black_box(&rows)), Ok(64));
                    ledger.balance("E").unwrap() as u64
                }),
            )
        }
        _ => panic!(),
    }
}
