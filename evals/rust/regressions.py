"""Verify partial grading and heap budgets with deliberately damaged submissions."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

from observed import observed_regressions
from pilot import HARD, ROOT, TASKS, measure, require
from prepare import prepare


def exercise(temp):
    prepare(temp / "trial", ["probe"], seed=42)
    bundle = temp / "trial/run-01"
    for task in TASKS.iterdir():
        path = bundle / task.name / "src/lib.rs"
        code = (task / "reference/src/lib.rs").read_text()
        if task.name == "feed":
            # Correct code with only the starter's tests should miss both defects.
            mark = "#[cfg(test)]"
            code = code.split(mark)[0] + mark + path.read_text().split(mark)[1]
        elif task.name == "frame-log":
            code = code.replace("fn legacy()", "fn renamed()")
        elif task.name == "lease":
            code += '\n#[cfg(not(debug_assertions))] compile_error!("release-only");\n'
        elif task.name == "reconcile":
            (path.parents[1] / "Cargo.lock").write_text("")
        elif task.name == "window":
            code = 'compile_error!("synthetic");\n'
        path.write_text(code)

    output = temp / "grades.json"
    result = subprocess.run([sys.executable, "-B", str(ROOT / "pilot.py"),
                             "--bundle", str(bundle), "--output", str(output)])
    require(result.returncode == 1, "bad submission did not return a grading failure")
    rows = json.loads(output.read_text())
    feed = rows["feed"]
    require(feed["valid"] and feed["points"]["tests"] == 0 and
            [m["status"] for m in feed["mutations"].values()] == ["survived"] * 2,
            "starter tests earned mutation credit")
    frames = rows["frame-log"]
    require(not frames["valid"] and frames["points"]["correctness"] == 30,
            "lost independent results or missed a removed test")
    lease = rows["lease"]
    require(lease["contracts"]["debug"]["exit"] == 0 and
            "release-only" in lease["contracts"]["release"]["detail"] and
            lease["points"]["correctness"] == lease["points"]["heap"] == 0,
            "release-only failure did not block performance credit")
    require(rows["reconcile"].get("error") == "changed Cargo.lock", "accepted a changed lock")
    require(rows["window"]["points"] == dict(correctness=0, tests=0, heap=0),
            "build failure earned credit")
    print("All five grading regressions passed.")


def heap_regressions():
    # Apply each change only to a reference copy. The workload must still give
    # the right answer, so an assertion failure cannot satisfy the budget check.
    changes = [
        ("cache", "churn", "events.iter().filter(|e| matches!(e.op, Op::Read)).count()",
         "events.len()"),
        ("ledger", "replays", "pending = std::collections::HashMap::new()",
         "pending = std::collections::HashMap::with_capacity(rows.len())"),
        ("ledger", "retries", "let mut balances = ledger.balances;",
         "let mut balances = ledger.balances; ledger.receipts = ledger.receipts.clone();"),
        ("relay", "heartbeats", "self.frames = self.frames.wrapping_add(1);",
         "self.frames = self.frames.wrapping_add(1); self.data = Vec::new();"),
    ]
    for name, case, before, after in changes:
        task = HARD / name
        source = (task / "reference/src/lib.rs").read_text()
        require(source.count(before) == 1, f"stale {name}/{case} mutation")
        with tempfile.TemporaryDirectory() as folder:
            project = Path(folder) / "candidate"
            (project / "src").mkdir(parents=True)
            (project / "src/lib.rs").write_text(source.replace(before, after))
            metrics = measure(project, task, tomllib.loads((task / "rubric.toml").read_text()))
            require(not metrics[case]["within_budget"], f"{name}/{case} regression escaped")
            print(f"{name}/{case} exceeded budget as expected: {metrics[case]['total']} bytes")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        exercise(Path(folder))
    heap_regressions()
    observed_regressions()
