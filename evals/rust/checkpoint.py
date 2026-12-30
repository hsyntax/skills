"""Freeze a quiescent task for private contract replay after an agent run."""

import argparse
import json
import os
from pathlib import Path
import shutil
import tempfile
import tomllib

from pilot import FIXED, PROFILES, check_input, complete, contracts, fingerprint, require, suite_tasks


def validate(task, source, digest):
    require(not source.is_symlink(), "unexpected checkpoint link")
    check_input(task, source)
    require((source / "src/lib.rs").is_file() and fingerprint(source) == digest,
            f"checkpoint source mismatch: {source}")


def capture(trial, run, task_name, dest):
    plan = json.loads((trial / "assignments.json").read_text())
    require(any(r["run"] == run and task_name in r["order"] for r in plan["runs"]),
            "unknown run or task")
    task = {t.name: t for t in suite_tasks(plan["suite"])}[task_name]
    source = trial / run / task_name
    require(not (dest / run / task_name).resolve().is_relative_to(trial.resolve()),
            "keep checkpoints outside the trial")
    require(not source.is_symlink(), "unexpected task link")
    check_input(task, source)
    digest = fingerprint(source)
    folder = dest / run / task_name
    folder.mkdir(parents=True, exist_ok=True)
    snapshot = folder / digest
    if snapshot.exists():
        validate(task, snapshot, digest)
        return digest
    # Publish the directory only once the copy matches the observed source.
    with tempfile.TemporaryDirectory(dir=folder) as tmp:
        staged = Path(tmp) / "crate"
        staged.mkdir(mode=0o700)
        for name in (*FIXED, "prompt.md"):
            shutil.copyfile(source / name, staged / name)
        for name in ("src", "tests"):
            if (source / name).exists():
                shutil.copytree(source / name, staged / name, symlinks=True)
        validate(task, staged, digest)
        staged.rename(snapshot)
    return digest


def verify(task, snapshot, digest):
    """Return contract success. Missing evidence and runner faults abort measurement."""
    validate(task, snapshot, digest)
    names = tomllib.loads((task / "rubric.toml").read_text())["contracts"]
    require(len(set(names)) == len(names) > 0, "bad contract inventory")
    with tempfile.TemporaryDirectory() as tmp:
        project = Path(tmp)
        for name in FIXED:
            shutil.copyfile(snapshot / name, project / name)
        shutil.copytree(snapshot / "src", project / "src")
        # As in pilot.py, never reuse a previous candidate's build.
        previous = os.environ.pop("CARGO_TARGET_DIR", None)
        try:
            rows = contracts(project, task)
        finally:
            if previous is not None:
                os.environ["CARGO_TARGET_DIR"] = previous
    require(rows.keys() == PROFILES.keys(), "incomplete checkpoint profiles")
    for profile, row in rows.items():
        # Cargo uses 101 for both compilation and assertion failures.
        require(row["exit"] in (0, 101), f"{profile} checkpoint runner exit {row['exit']}")
        if row["exit"] == 101:
            require("FAILED" in row["tests"].values() or "could not compile" in row.get("detail", ""),
                    f"unexplained {profile} Cargo failure: {row.get('detail', '')}")
        else:
            require(complete(row, names), f"incomplete {profile} checkpoint contracts")
    return all(complete(row, names) for row in rows.values())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trial", type=Path)
    parser.add_argument("run")
    parser.add_argument("task")
    parser.add_argument("dest", type=Path)
    args = parser.parse_args()
    print(capture(args.trial, args.run, args.task, args.dest))
