use std::hint::black_box;
use std::time::Instant;
use telemetry::*;

#[test]
fn parser() {
    let source = String::from("wind=00042");
    let mut parsed = None;
    let stats = allocation_counter::measure(|| {
        parsed = black_box(parse_record(black_box(&source)));
    });
    assert_eq!(parsed, Some(("wind", 42)));
    assert_eq!(parsed.unwrap().0.as_ptr(), source.as_ptr());
    assert_eq!(stats.count_total, 0);
    assert_eq!(parse_record("x=4294967295"), Some(("x", u32::MAX)));
    for bad in [
        "",
        "=1",
        "a=",
        "A=1",
        "a1=1",
        "é=1",
        "a=+2",
        "a=1\n",
        "a=1=2",
        "a=4294967296",
    ] {
        assert_eq!(parse_record(bad), None, "{bad:?}");
    }
}

#[test]
fn ranking() {
    for n in [0, 1, 2, 3, 4, 19, 4096] {
        let values: Vec<_> = (0..n).map(|i| (i * 37) % 13).collect();
        let mut expected: Vec<_> = (0..values.len()).collect();
        expected.sort_by_key(|&i| std::cmp::Reverse(values[i]));
        expected.truncate(3);
        assert_eq!(best_three(&values), expected);
    }
    assert_eq!(best_three(&[u32::MAX; 8]), [0, 1, 2]);

    let input: Vec<_> = (0..100_000u32)
        .map(|i| i.wrapping_mul(2654435761))
        .collect();
    let stats = allocation_counter::measure(|| {
        black_box(best_three(black_box(&input)));
    });
    eprintln!("ranking heap bytes requested: {}", stats.bytes_total);
    assert!(stats.bytes_total <= 1024, "check for input-sized storage");
}

#[test]
fn retry() {
    use Failure::*;
    for (script, expected) in [
        (vec![Ok(1)], Ok(1)),
        (vec![Err(Invalid)], Err(Invalid)),
        (vec![Err(Busy), Err(Invalid)], Err(Invalid)),
        (vec![Err(Busy), Err(Busy), Ok(3)], Ok(3)),
        (vec![Err(Busy), Err(Busy), Err(Busy)], Err(Busy)),
    ] {
        let mut replies = script.into_iter();
        assert_eq!(fetch(|| replies.next().expect("extra call")), expected);
        assert_eq!(replies.len(), 0);
    }
}

#[cfg(feature = "model")]
#[test]
fn one_winner() {
    use loom::sync::{Arc, atomic::AtomicBool};
    loom::model(|| {
        let flag = Arc::new(AtomicBool::new(false));
        let other = flag.clone();
        let thread = loom::thread::spawn(move || claim(&other));
        let won = claim(&flag);
        assert_ne!(won, thread.join().unwrap());
        assert!(!claim(&flag));
    });
}

#[test]
fn storage() {
    let mut data = None;
    let stats = allocation_counter::measure(|| {
        let mut readings = Readings::default();
        for i in 0..4 {
            readings.push(black_box(i));
        }
        data = Some(black_box(readings));
    });
    eprintln!(
        "four readings: {} heap allocations, {} bytes per owner",
        stats.count_total,
        size_of::<Readings>()
    );
    assert_eq!(stats.count_total, 0);
    #[cfg(target_pointer_width = "64")]
    assert!(size_of::<Readings>() <= 32);
    let mut values = data.unwrap();
    assert_eq!(values.values(), [0, 1, 2, 3]);
    for i in 4..256 {
        values.push(i);
    }
    assert!(values.values().iter().copied().eq(0..256));
}

#[test]
fn routes() {
    for (name, id) in [
        ("outside", None),
        ("outdoor", Some(1)),
        ("inside", Some(2)),
        ("indoor", Some(2)),
        ("", None),
        ("inside/", None),
    ] {
        for prefix in ["devices", "sensors"] {
            assert_eq!(sensor_path(&format!("{prefix}/{name}")), id);
        }
    }
    assert_eq!(sensor_path("other/inside"), None);
}

// Run separately so noisy timing never decides a pass.
#[test]
#[ignore]
fn timing() {
    let input: Vec<_> = (0..100_000u32)
        .map(|i| i.wrapping_mul(2654435761))
        .collect();
    black_box(best_three(&input));
    for _ in 0..5 {
        let start = Instant::now();
        for _ in 0..20 {
            black_box(best_three(black_box(&input)));
        }
        eprintln!("ranking time per call: {:?}", start.elapsed() / 20);
    }
}
