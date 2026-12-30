"""Grade a disposable agent solution, or check the six negative controls."""

import argparse
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent
CASES = {"parser", "ranking", "retry", "one_winner", "storage", "routes"}


def grade(source, control, timing):
    with tempfile.TemporaryDirectory() as work:
        project = Path(work) / "telemetry"
        shutil.copytree(
            source, project, ignore=shutil.ignore_patterns("target", ".git"),
            copy_function=shutil.copyfile,
        )
        if (project / "Cargo.toml").read_bytes() != (ROOT / "starter/Cargo.toml").read_bytes():
            raise ValueError("The fixture requires the original manifest")
        flags = [] if control else ["--locked"]
        command = ["cargo", "test", *flags]
        subprocess.run(command, cwd=project, check=True)
        if not control:
            subprocess.run(command + ["--features", "model"], cwd=project, check=True)
        (project / "tests").mkdir(exist_ok=True)
        shutil.copyfile(ROOT / "contracts.rs", project / "tests/held_out.rs")
        command.extend(["--features", "model", "--test", "held_out"])
        if not control:
            command.append("--release")
        command.extend(["--", "--format", "pretty", "--color", "never", "--test-threads=1"])
        result = subprocess.run(
            command + ["--show-output"], cwd=project, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT if control else None, text=True, timeout=300,
        )
        if not control:
            print(result.stdout, flush=True)
        outcomes = re.findall(r"^test (\w+) \.\.\. (ok|FAILED)$", result.stdout, re.M)
        if len(outcomes) != len(CASES) or {name for name, _ in outcomes} != CASES:
            if control:
                print(result.stdout, flush=True)
            raise SystemExit("Incomplete evaluation. Check the build and test inventory.")
        passed = {name for name, outcome in outcomes if outcome == "ok"}
        if control:
            if passed or result.returncode == 0:
                raise SystemExit(f"Broken starter unexpectedly passed {passed}")
            print("All six controls failed as expected.")
            return
        print(f"Contracts passed: {len(passed)}/{len(CASES)}. Failed: {sorted(CASES - passed)}")
        if result.returncode or passed != CASES:
            raise SystemExit(1)
        if timing:
            subprocess.run(
                command + ["--ignored", "--exact", "timing", "--nocapture"],
                cwd=project, check=True, timeout=300,
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--solution", type=Path)
    source.add_argument("--check-starter", action="store_true")
    parser.add_argument("--timing", action="store_true")
    args = parser.parse_args()
    grade(args.solution or ROOT / "starter", args.check_starter, args.timing)
