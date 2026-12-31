"""Replay specific blind spots reported in results/415, results/416 and results/444."""

from pathlib import Path
import shutil
import tempfile

from pilot import HARD, TASKS, complete, grade, integration, outcome, read_ahead, require, test

# Synthetic submissions derived from the references, never the original agents'
# code. Each weakened suite should miss exactly one fault from results/416
# (see README.md and pilot-mutations.csv), despite correct debug/release results.
CASES = [
    # Start near the maximum but never request more than isize::MAX at once.
    (TASKS / "lease", "signed", [
        ("assert_eq!(reserve(&used, usize::MAX, usize::MAX), Some(0));",
         "used.store(usize::MAX, Ordering::Relaxed);"),
    ]),
    # Check an invalid region and a conflict separately. Also reproduce the
    # results/415 replay-heavy allocation by reserving for every input row.
    (TASKS / "reconcile", "precedence", [
        ('(2, "", 0)', '(2, "W", 0)'),
        ("let mut receipts = HashMap::new();",
         "let mut receipts = HashMap::with_capacity(rows.len());"),
    ]),
    # Keep the rejection followed by eviction, losing the direct observation.
    (HARD / "cache", "rejected", [
        ("            put(2, 2, 21, 3, 8),\n", ""),
    ]),
    # Exercise direction after commit, but only a changed amount in one batch.
    (HARD / "ledger", "undirected", [
        ('&[first, reverse]', '&[first, tx(0, "C", "E", 1)]'),
    ]),
]


def replace(source, before, after):
    require(source.count(before) == 1, f"stale regression fixture: {before!r}")
    return source.replace(before, after)


def check(work, task, missed, changes):
    bundle = work / "bundle"
    project = bundle / task.name
    shutil.copytree(task / "starter", project, ignore=shutil.ignore_patterns("target"))
    shutil.copyfile(task / "prompt.md", project / "prompt.md")
    source = (task / "reference/src/lib.rs").read_text()
    for before, after in changes:
        source = replace(source, before, after)
    (project / "src/lib.rs").write_text(source)
    pilot = task.parent == TASKS
    row = grade(task, bundle, work, edges=pilot)
    require(row["valid"] and row["points"]["correctness"] == 30, f"{task.name}: {row}")
    survivors = [key for key, m in row["mutations"].items() if m["status"] == "survived"]
    require(survivors == [missed] and row["points"]["tests"] == (10 if pilot else 15),
            f"{task.name}: expected only {missed} to survive, got {survivors}")
    over = [case for case, m in row["metrics"].items() if not m["within_budget"]]
    require(over == (["replays"] if task.name == "reconcile" else []) and
            row["points"]["heap"] == (5 if over else 10),
            f"{task.name}: unexpected heap violations {over}")
    print(f"{task.name}: missed {missed}, heap violations {over}", flush=True)


def check_relay(work):
    # The 416 control caught all four faults but the reviewer found no proof
    # that a failed relay avoids further I/O. Keep the returned status correct
    # and consume one extra byte. This diagnostic does not change the score.
    task = HARD / "relay"
    project = work / "relay"
    shutil.copytree(task / "starter", project, ignore=shutil.ignore_patterns("target"))
    path = project / "src/lib.rs"
    source = (task / "reference/src/lib.rs").read_text()
    broken = replace(source, "Phase::Failed => return Ok(Status::Failed),",
                     "Phase::Failed => { let _ = input.read(&mut [0]); return Ok(Status::Failed); }")
    path.write_text(broken)
    strong = test(project, "--lib")
    require(outcome(strong) == "killed" and
            strong["tests"].get("tests::reject_before_writing_and_stop") == "FAILED",
            f"extra read escaped the reference: {strong}")
    hidden = integration(project, task / "contracts.rs")
    require(outcome(hidden) == "killed" and
            hidden["tests"].get("damage_stops_at_the_bad_frame") == "FAILED",
            f"extra read escaped the independent checks: {hidden}")
    path.write_text(replace(broken, "assert_eq!(more.len(), 3);", ""))
    weak = test(project, "--lib")
    require(complete(weak, strong["tests"]),
            f"expected status-only assertion to miss extra read: {weak}")
    print("relay: checking status alone missed the extra read")

    # A prefetched byte is returned later. Without the cursor assertion even
    # the exact final payload, flush count and intermediate prefixes pass.
    unchecked = replace(source, "assert_eq!(data, [0, 0, 0]);", "")
    path.write_text(unchecked)
    probe = read_ahead(project, unchecked, strong["tests"].keys())
    require(probe["status"] == "survived", f"read-ahead changed final output: {probe}")
    print("relay: checking output alone missed read-ahead on a blocked write")
    # The starter has a single unstalled test. Distinguish absence of a
    # triggering input from a fault that ran but escaped the assertions.
    starter = (task / "starter/src/lib.rs").read_text()
    path.write_text(starter)
    probe = read_ahead(project, starter, {"tests::legacy"})
    require(probe["status"] == "not_exercised", f"read-ahead incorrectly reported: {probe}")


def observed_regressions():
    for case in CASES:
        with tempfile.TemporaryDirectory() as folder:
            check(Path(folder), *case)
    with tempfile.TemporaryDirectory() as folder:
        check_relay(Path(folder))


if __name__ == "__main__":
    observed_regressions()
