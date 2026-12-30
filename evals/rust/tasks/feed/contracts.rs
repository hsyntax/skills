use feed::reading;

#[test]
fn grammar() {
    for bad in [
        "|1|OK",
        "9c|0|OK",
        "a b|1|OK",
        "a|5|OK|OK",
        "b|+1|OK",
        "p|00|ok",
        "a|-1|OK",
        "a|1|FAIL",
        "a|1|OK\n",
        "a||OK",
        "é|1|OK",
        "x|１|OK",
        "x| 1|OK",
        "a|1",
    ] {
        assert_eq!(reading(bad), None, "{bad}");
    }
    for n in [1, 2, 31, 32, 33] {
        let id = format!("a{}", "-".repeat(n - 1));
        let packet = format!("{id}|00000000000000000042|OK");
        assert_eq!(reading(&packet), (n <= 32).then_some((id.as_str(), 42)));
    }
}

#[test]
fn numbers() {
    for v in [0, 1, 42, 65_536, u32::MAX] {
        let line = format!("pump-99|{v:025}|OK");
        assert_eq!(reading(&line), Some(("pump-99", v)));
    }
    for v in ["4294967296", "5000000000", "18446744073709551616"] {
        assert!(reading(&format!("a|{v}|OK")).is_none());
    }
}
