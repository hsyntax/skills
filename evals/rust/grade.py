"""Grade the explicit telemetry exercise or run its positive and negative controls."""

import argparse
from pathlib import Path
import re
import shutil
import tempfile

from process import run

ROOT = Path(__file__).resolve().parent
STARTER = ROOT / "starter"
# Require specific starter failures. A build error or unrelated panic isn't evidence.
FAILURES = {
    "parser": "not yet implemented",
    "ranking": "ranking heap budget:",
    "retry": "not yet implemented",
    "storage": "inline allocation at",
    "routes": "devices/outdoor",
    "one_winner": "winner count",
}
CASES = set(FAILURES)


def prepare(project, solution, reference):
    source = solution or STARTER
    for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "TASK.md"):
        path = source / name
        if not path.is_file() or path.read_bytes() != (STARTER / name).read_bytes():
            raise SystemExit(f"Fixture changed or missing: {name}")
    for name in (".cargo", "build.rs", "rust-toolchain"):
        if (source / name).exists():
            raise SystemExit(f"Unexpected fixture override: {name}")
    shutil.copytree(
        source, project, ignore=shutil.ignore_patterns("target", ".git"),
        copy_function=shutil.copyfile,
    )
    if reference:
        shutil.copyfile(ROOT / "reference/src/lib.rs", project / "src/lib.rs")


def test(project, *flags, control=False):
    command = [
        "cargo", "test", "--locked", *flags, "--", "--format", "pretty",
        "--color", "never", "--test-threads=1", "--show-output",
    ]
    print("+", " ".join(command), flush=True)
    result = run(command, cwd=project)
    matches = re.findall(r"^test (\S+) \.\.\. (ok|FAILED)$", result.stdout, re.M)
    if not control:
        print(result.stdout, flush=True)
    return result, matches


def contracts(project, control):
    passed = CASES.copy()
    for flags, expected in [
        ([], CASES),
        (["--release"], CASES),
        (["--release", "--features", "model", "one_winner"], {"one_winner"}),
    ]:
        result, matches = test(project, "--test", "held_out", *flags, control=control)
        outcomes = dict(matches)
        if len(matches) != len(expected) or outcomes.keys() != expected:
            raise SystemExit(f"Incomplete contract inventory: {matches}\n{result.stdout}")
        failed = {name for name, outcome in matches if outcome == "FAILED"}
        if result.returncode != (101 if failed else 0):
            raise SystemExit(f"Unexpected test exit {result.returncode}\n{result.stdout}")
        if control:
            # A real-thread race can pass by chance. Loom must find it.
            required = expected if "--features" in flags else expected - {"one_winner"}
            for name in required:
                if name not in failed or FAILURES[name] not in result.stdout:
                    raise SystemExit(f"Wrong starter failure for {name}\n{result.stdout}")
            print("Expected defects detected:", ", ".join(sorted(failed)))
        passed -= failed
    return passed


def grade(args):
    with tempfile.TemporaryDirectory() as work:
        project = Path(work) / "telemetry"
        prepare(project, args.solution, args.check_reference)
        own_ok = True
        for flags in ([], ["--features", "model"]):
            result, matches = test(project, *flags)
            if result.returncode or ("tests::legacy_path", "ok") not in matches:
                print(f"Candidate tests failed or missing tests::legacy_path: {flags}")
                own_ok = False

        tests = project / "tests"
        # Replace only the disposable copy's tests to avoid target name collisions.
        if tests.is_dir():
            shutil.rmtree(tests)
        helpers = tests / "workloads"
        helpers.mkdir(parents=True)
        shutil.copyfile(ROOT / "reference/workloads.rs", helpers / "mod.rs")
        shutil.copyfile(ROOT / "contracts.rs", tests / "held_out.rs")
        passed = contracts(project, args.check_starter)
        if args.check_starter:
            print("All six controls failed as expected.")
        else:
            print(f"Contracts passed: {len(passed)}/{len(CASES)}. Failed: {sorted(CASES - passed)}")
        if args.timing and (args.check_starter or "ranking" in passed):
            shutil.copyfile(ROOT / "timing.rs", tests / "timing.rs")
            result, matches = test(project, "--release", "--test", "timing")
            if result.returncode or matches != [("timing", "ok")]:
                raise SystemExit("Incomplete timing run")
        if not own_ok or (not args.check_starter and passed != CASES):
            raise SystemExit(1)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--solution", type=Path)
    source.add_argument("--check-starter", action="store_true")
    source.add_argument("--check-reference", action="store_true")
    parser.add_argument("--timing", action="store_true")
    grade(parser.parse_args())
