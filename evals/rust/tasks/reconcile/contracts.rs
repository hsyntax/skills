use reconcile::totals;
#[test]
fn receipts_are_global_and_aliases_canonical() {
    assert_eq!(totals(&[]), Ok(vec![]));
    assert_eq!(
        totals(&[
            (0, "S", 9),
            (1, "west", 4),
            (0, "south", 9),
            (2, "S", -9),
            (3, "north", 8)
        ]),
        Ok(vec![(10, 4), (20, 0), (30, 8)])
    );
    for repeat in [(5, "W", 3), (5, "north", 4)] {
        assert_eq!(
            totals(&[(5, "N", 3), (6, "W", 4), repeat, (8, "bogus", 0)]),
            Err(2)
        );
    }
}
#[test]
fn validate_before_summing() {
    for name in ["north ", "w", "", "east"] {
        assert_eq!(totals(&[(1, "N", 0), (1, name, 0)]), Err(1));
    }
    for (v, extra) in [(i64::MAX, 1), (i64::MIN, -1)] {
        assert_eq!(
            totals(&[
                (u64::MAX, "W", v),
                (u64::MAX, "west", v),
                (0, "W", extra),
                (2, "W", -extra)
            ]),
            Err(2)
        );
    }
}
#[test]
fn nonadjacent_replays() {
    let mut rows: Vec<_> = (0..2048).map(|i| (i, "W", 1)).collect();
    rows.extend((0..2048).rev().map(|i| (i, "west", 1)));
    assert_eq!(totals(&rows), Ok(vec![(10, 2048)]));
}
