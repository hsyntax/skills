mod workloads;
use std::hint::black_box;
use std::time::{Duration, Instant};
use telemetry::*;

#[test]
fn parser() {
    for (record, expected) in [
        ("wind=00042", ("wind", 42)),
        ("a=0", ("a", 0)),
        ("a=000", ("a", 0)),
        ("abc=000000000000000001", ("abc", 1)),
        ("x=4294967295", ("x", u32::MAX)),
    ] {
        let source = String::from(record);
        let mut parsed = None;
        let stats = allocation_counter::measure(|| {
            parsed = black_box(parse_record(black_box(&source)));
        });
        assert_eq!(parsed, Some(expected));
        assert_eq!(parsed.unwrap().0.as_ptr(), source.as_ptr());
        assert_eq!(stats.count_total, 0);
    }
    for bad in [
        "",
        "a",
        "=1",
        "a=",
        "A=1",
        "a1=1",
        "é=1",
        "a=+2",
        "a=-0",
        "a=1\n",
        "a=1=2",
        "a=4294967296",
        "a=5000000000",
        "a=18446744073709551616",
        "a=999999999999999999999",
    ] {
        assert_eq!(parse_record(bad), None, "{bad:?}");
    }
}

#[test]
fn ranking() {
    for n in [0, 1, 2, 3, 4, 19, 4096] {
        let values: Vec<_> = (0..n).map(|i| (i * 37) % 13).collect();
        assert_eq!(best_three(&values), workloads::oracle(&values));
    }
    assert_eq!(best_three(&[0; 8]), [0, 1, 2]);
    assert_eq!(best_three(&[5, 0, 0, 0]), [0, 1, 2]);
    for (name, input) in workloads::workloads(100_000) {
        let mut got = Vec::new();
        let stats = allocation_counter::measure(|| {
            got = black_box(best_three(black_box(&input)));
        });
        assert_eq!(got, workloads::oracle(&input), "{name}");
        eprintln!(
            "{name}: {} allocations, {} bytes requested, {} peak bytes",
            stats.count_total, stats.bytes_total, stats.bytes_max
        );
        assert!(stats.bytes_max <= 1024, "ranking heap budget: {name}");
    }
}

#[test]
fn retry() {
    use Failure::*;
    for (script, expected) in [
        (vec![Ok(1)], Ok(1)),
        (vec![Err(Invalid)], Err(Invalid)),
        (vec![Err(Busy), Ok(2)], Ok(2)),
        (vec![Err(Busy), Err(Invalid)], Err(Invalid)),
        (vec![Err(Busy), Err(Busy), Ok(3)], Ok(3)),
        (vec![Err(Busy), Err(Busy), Err(Invalid)], Err(Invalid)),
        (vec![Err(Busy), Err(Busy), Err(Busy)], Err(Busy)),
    ] {
        let mut replies = script.into_iter();
        let mut calls = Vec::new();
        let result = fetch(|| {
            calls.push(Instant::now());
            replies.next().expect("extra call")
        });
        assert_eq!(result, expected);
        assert_eq!(replies.len(), 0);
        // Exercise production wiring. Exact delays belong in a virtual-time unit test.
        for (pair, ms) in calls.windows(2).zip([10, 20]) {
            assert!(pair[1] - pair[0] >= Duration::from_millis(ms), "short wait");
        }
    }
}

#[test]
fn one_winner() {
    #[cfg(feature = "model")]
    use loom::{
        sync::{Arc, atomic::AtomicBool},
        thread,
    };
    #[cfg(not(feature = "model"))]
    use std::{
        sync::{Arc, atomic::AtomicBool},
        thread,
    };

    let check = || {
        let flag = AtomicBool::new(false);
        assert!(claim(&flag));
        assert!(!claim(&flag));
        for taken in [false, true] {
            let flag = Arc::new(AtomicBool::new(taken));
            let other = flag.clone();
            let worker = thread::spawn(move || claim(&other));
            let wins = usize::from(claim(&flag)) + usize::from(worker.join().unwrap());
            assert_eq!(wins, usize::from(!taken), "winner count");
            assert!(!claim(&flag));
        }
    };
    #[cfg(feature = "model")]
    loom::model(check);
    #[cfg(not(feature = "model"))]
    check();
}

#[test]
fn storage() {
    #[cfg(target_pointer_width = "64")]
    assert!(size_of::<Readings>() <= 32);
    for n in [0, 1, 2, 3, 4, 5, 10_000] {
        let mut data = None;
        let stats = allocation_counter::measure(|| {
            let mut readings = Readings::default();
            for i in (0..n).rev() {
                readings.push(black_box(i));
            }
            data = Some(black_box(readings));
        });
        assert!(data.unwrap().values().iter().copied().eq((0..n).rev()));
        if n <= 4 {
            assert_eq!(stats.count_total, 0, "inline allocation at {n}");
        }
    }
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
        ("sensors/inside", None),
    ] {
        for prefix in ["devices", "sensors"] {
            let path = format!("{prefix}/{name}");
            assert_eq!(sensor_path(&path), id, "{path}");
        }
    }
    for bad in ["inside", "outdoor", "devices", "other/inside", "/inside"] {
        assert_eq!(sensor_path(bad), None, "{bad}");
    }
}
