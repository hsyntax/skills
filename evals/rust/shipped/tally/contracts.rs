use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::process::{Command, Stdio};
use tally::{BadLine, Row, tally};

fn row(user: &str, requests: u64, bytes: u64, tags: u64) -> Row {
    Row {
        user: user.into(),
        requests,
        bytes,
        tags,
    }
}

#[test]
fn distinct_tags_and_saturating_bytes() {
    let max = u64::MAX;
    let input = format!(
        r#"{{"user":"zed","bytes":{max},"tags":["a","a","b"]}}
{{"user":"amy","bytes":0,"tags":[]}}

{{"user":"zed","bytes":2,"tags":["b","c","a"]}}
{{"user":"Zed","bytes":18446744073709551614}}
{{"user":"zed","bytes":0,"tags":["c"]}}
{{"user":"Zed","bytes":1,"tags":["","",""]}}"#
    );
    let expected = vec![
        row("Zed", 2, max, 1),
        row("amy", 1, 0, 0),
        row("zed", 3, max, 3),
    ];
    for threads in [1, 2, 3, 4, 7, 40] {
        assert_eq!(
            tally(&input, threads),
            Ok(expected.clone()),
            "{threads} threads"
        );
    }
    assert_eq!(tally("", 4), Ok(vec![]));
    assert_eq!(tally("\n\n\n", 2), Ok(vec![]));
}

#[test]
fn escapes_name_the_same_user_and_tag() {
    let input = r#"{"user":"caf\u00e9","bytes":1,"tags":["a\/b","tab\there"]}
{ "bytes" : 2 , "tags" : [ "a/b" , "tab	here2" ] , "user" : "café" , "ip" : "::1" , "nested" : { "user" : 7 , "bytes" : "x" } }
{"user":"q\"uote\\","bytes":4,"tags":["\u0041","A","\ud83d\ude00","😀"]}
{"trace":[{"tags":3}],"user":"","bytes":8}"#
        .replace("tab\there2", "tab\\u0009here");
    let expected = vec![
        row("", 1, 8, 0),
        row("café", 2, 3, 2),
        row("q\"uote\\", 1, 4, 2),
    ];
    for threads in [1, 2, 5] {
        assert_eq!(
            tally(&input, threads),
            Ok(expected.clone()),
            "{threads} threads"
        );
    }
}

#[test]
fn first_bad_line_at_every_thread_count() {
    let good = r#"{"user":"u","bytes":1,"tags":["t"]}"#;
    let bad = [
        r#"{"user":"u"}"#,
        r#"{"bytes":1}"#,
        r#"{"user":"u","bytes":-1}"#,
        r#"{"user":"u","bytes":1.5}"#,
        r#"{"user":"u","bytes":"1"}"#,
        r#"{"user":"u","bytes":18446744073709551616}"#,
        r#"{"user":7,"bytes":1}"#,
        r#"{"user":"u","bytes":1,"tags":"t"}"#,
        r#"{"user":"u","bytes":1,"tags":[1]}"#,
        r#"{"user":"u","bytes":1} trailing"#,
        r#"{"user":"u","bytes":1"#,
        r#"["u",1]"#,
        r#"["u",1,["t"]]"#,
        r#"{"user":["u"],"bytes":1}"#,
        r#"{"user":"u","bytes":1,"tags":[["t"]]}"#,
        r#"{"user":"u","bytes":[1]}"#,
        "   ",
        "null",
    ];
    for line in bad {
        let mut lines = vec![good; 400];
        for blank in [0, 5, 6, 200] {
            lines[blank] = "";
        }
        lines[36] = line;
        lines[350] = "also bad";
        let input = lines.join("\n");
        for threads in 1..=9 {
            assert_eq!(
                tally(&input, threads),
                Err(BadLine(37)),
                "{line:?} with {threads} threads"
            );
        }
        let mut last = vec![good; 50];
        last[49] = line;
        assert_eq!(
            tally(&last.join("\n"), 4),
            Err(BadLine(50)),
            "{line:?} on the last line"
        );
    }
}

#[test]
fn thread_counts_agree_with_a_model() {
    let mut state = 0xD1B5_4A32_D192_ED03u64;
    let mut next = move |bound: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % bound
    };
    let mut model = BTreeMap::<String, (u64, u64, BTreeSet<String>)>::new();
    let mut input = String::new();
    for _ in 0..4_000 {
        let user = format!("user-{}", next(60));
        let bytes = next(1 << 40);
        let tags: Vec<String> = (0..next(5)).map(|_| format!("tag{}", next(30))).collect();
        let entry = model.entry(user.clone()).or_default();
        entry.0 += 1;
        entry.1 += bytes;
        entry.2.extend(tags.iter().cloned());
        // Spell some names with an escape. They must still be the same user.
        let spelled = if next(4) == 0 {
            user.replace('-', "\\u002d")
        } else {
            user
        };
        let list: Vec<String> = tags.iter().map(|tag| format!("\"{tag}\"")).collect();
        input += &format!(
            "{{\"user\":\"{spelled}\",\"bytes\":{bytes},\"tags\":[{}]}}\n",
            list.join(",")
        );
        if next(40) == 0 {
            input.push('\n');
        }
    }
    let expected: Vec<Row> = model
        .into_iter()
        .map(|(user, (requests, bytes, tags))| Row {
            user,
            requests,
            bytes,
            tags: tags.len() as u64,
        })
        .collect();
    for threads in [1, 2, 3, 8, 64, 10_000] {
        assert_eq!(
            tally(&input, threads).as_ref(),
            Ok(&expected),
            "{threads} threads"
        );
    }
    assert_eq!(tally(input.trim_end(), 3).as_ref(), Ok(&expected));
}

#[test]
fn binary_prints_rows_or_the_bad_line() {
    let run = |args: &[&str], input: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_tally"))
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
    let good = "{\"user\":\"bo\",\"bytes\":3,\"tags\":[\"x\",\"y\",\"x\"]}\n{\"user\":\"al\",\"bytes\":4}\n{\"user\":\"bo\",\"bytes\":5,\"tags\":[\"y\"]}\n";
    for args in [&[][..], &["3"]] {
        let output = run(args, good);
        assert!(output.status.success());
        assert_eq!(output.stdout, b"al\t1\t4\t0\nbo\t2\t8\t2\n");
    }
    let failed = run(&["2"], &format!("{good}\noops\n{good}"));
    assert_eq!(failed.status.code(), Some(1));
    assert!(failed.stdout.is_empty());
    assert!(String::from_utf8_lossy(&failed.stderr).contains('5'));
}
