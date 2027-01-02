use routes::{BadLine, BadTable, Batch, Router, replay};
use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

fn table(version: u32, keys: u32) -> String {
    (0..keys).map(|n| format!("t{n}/r {version} ")).collect()
}

#[test]
fn reload_replaces_the_whole_table() {
    let router = Router::new();
    assert_eq!(router.resolve("a"), None);
    assert_eq!(router.reload("a 1 b 2 c 4294967295"), Ok(3));
    assert_eq!(router.resolve("c"), Some(u32::MAX));
    assert_eq!(router.reload("b 20\n\td 40"), Ok(2));
    let seen = ["a", "b", "c", "d"].map(|key| router.resolve(key));
    assert_eq!(seen, [None, Some(20), None, Some(40)]);
    assert_eq!(router.reload("  "), Ok(0));
    assert_eq!(router.resolve("b"), None);
}

#[test]
fn rejected_reload_changes_nothing() {
    let router = Router::new();
    router.reload("a 1 b 2").unwrap();
    for bad in [
        "z 9 b",
        "z 9 y x",
        "z 9 y 4294967296",
        "z 9 y -1",
        "z 9 y 1.0",
        "z 9 z 9",
        "z 9 a 3 z 8",
    ] {
        assert_eq!(router.reload(bad), Err(BadTable), "{bad}");
        let seen = ["a", "b", "y", "z"].map(|key| router.resolve(key));
        assert_eq!(seen, [Some(1), Some(2), None, None], "{bad}");
    }
}

#[test]
fn lookups_never_see_a_half_built_table() {
    let router = Router::new();
    router.reload(&table(0, 300)).unwrap();
    let done = AtomicBool::new(false);
    thread::scope(|scope| {
        for reader in 0..4u32 {
            let (router, done) = (&router, &done);
            scope.spawn(move || {
                let mut last = 0;
                while !done.load(Ordering::Relaxed) {
                    for n in [reader, 299, 150 + reader, 0] {
                        let seen = router
                            .resolve(&format!("t{n}/r"))
                            .expect("routed in every table");
                        assert!(seen >= last, "a lookup saw table {seen} after table {last}");
                        last = seen;
                    }
                }
            });
        }
        for version in 1..=500 {
            assert_eq!(router.reload(&table(version, 300)), Ok(300));
            assert_eq!(router.reload("t0/r 1 t0/r 2"), Err(BadTable));
        }
        done.store(true, Ordering::Relaxed);
    });
}

/// A script with tables of 40 routes, batches of up to 9,000 lookups and blank lines.
fn script() -> (String, Vec<Batch>) {
    let mut state = 0x0123_4567_89AB_CDEFu64;
    let mut next = move |bound: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % bound
    };
    let mut text = String::new();
    let mut expected = Vec::new();
    let mut live = HashMap::new();
    for round in 0..24 {
        if round > 0 {
            live.clear();
            text.push('=');
            for _ in 0..40 {
                let key = format!("t{}/r", next(90));
                let backend = u32::MAX - next(1000) as u32;
                if !live.contains_key(&key) {
                    text += &format!(" {key} {backend}");
                    live.insert(key, backend);
                }
            }
            text.push('\n');
        }
        let lookups = [0, 1, 7, 300, 9_000][next(5) as usize];
        let mut batch = Batch::default();
        for _ in 0..lookups {
            let key = format!("t{}/r", next(120));
            if let Some(&backend) = live.get(&key) {
                batch.hits += 1;
                batch.sum += u64::from(backend);
            }
            text += &format!("? {key}\n");
            if next(50) == 0 {
                text.push('\n');
            }
        }
        if lookups > 0 {
            expected.push(batch);
        }
    }
    (text, expected)
}

#[test]
fn replay_matches_a_sequential_model() {
    let (text, expected) = script();
    assert!(expected.iter().any(|batch| batch.sum > u64::from(u32::MAX)));
    assert!(expected.iter().any(|batch| batch.hits == 0));
    for threads in [1, 2, 5, 16] {
        assert_eq!(
            replay(&Router::new(), &text, threads).unwrap(),
            expected,
            "{threads} threads"
        );
    }
    let trimmed = text.trim_end();
    assert_eq!(replay(&Router::new(), trimmed, 3).unwrap(), expected);
    assert_eq!(replay(&Router::new(), "", 4).unwrap(), []);
}

#[test]
fn replay_reports_the_first_bad_line() {
    for bad in ["?", "? a b", "lookup a", "= a", "= a 1 a 2", "= a x", "! a"] {
        let router = Router::new();
        let text = format!("= a 1 b 2\n\n? a\n{bad}\n? b\nnever reached\n");
        for threads in [1, 4] {
            assert_eq!(replay(&router, &text, threads), Err(BadLine(4)), "{bad}");
        }
        assert_eq!(router.resolve("b"), Some(2), "{bad}");
    }
}

#[test]
fn binary_replays_a_script() {
    let run = |args: &[&str], input: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_routes"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    let good = "? a\n= a 4000000000 b 4000000000\n? a\n? b\n? c\n= b 1\n? a\n? b\n";
    for args in [&[][..], &["3"]] {
        let output = run(args, good);
        assert!(output.status.success());
        assert_eq!(output.stdout, b"0 0\n2 8000000000\n1 1\n");
    }
    let failed = run(&["2"], "= a 1\n? a\n= a 1 a 2\n? a\n");
    assert_eq!(failed.status.code(), Some(1));
    assert!(failed.stdout.is_empty());
    assert!(!failed.stderr.is_empty());
}
