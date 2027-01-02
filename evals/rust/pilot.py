"""Grade independent Rust tasks or validate the controls on a Linux runner."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import tempfile
import tomllib

from process import run
import shipped

ROOT = Path(__file__).resolve().parent
TASKS = ROOT / "tasks"
HARD = ROOT / "hard"
SHIPPED = ROOT / "shipped"
SUITES = {
    "pilot": (TASKS, {"feed", "frame-log", "lease", "reconcile", "window"}),
    "hard": (HARD, {"cache", "ledger", "relay"}),
    "shipped": (SHIPPED, {"decode", "routes", "tally"}),
}
FIXED = ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml")
PROFILES = {"debug": [], "release": ["--release"]}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def suite_tasks(suite):
    root, names = SUITES[suite]
    require({p.name for p in root.iterdir() if p.is_dir()} == names,
            f"unexpected {suite} task inventory")
    return [root / name for name in sorted(names)]


def fingerprint(source, folders=("src", "tests")):
    """Hash relative paths and contents, ignoring generated build files by default."""
    digest = hashlib.sha256()
    for folder in folders:
        for path in sorted((source / folder).rglob("*")):
            if path.is_file():
                digest.update(str(path.relative_to(source)).encode() + b"\0")
                digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def check_input(task, source):
    for name in (*FIXED, "prompt.md"):
        require(not (source / name).is_symlink(), f"unexpected link {name}")
    owned = task.parent == SHIPPED
    if owned:
        # The candidate owns its dependencies, lockfile, build settings and binary.
        shipped.check_input(task, source, "rust-toolchain.toml")
    for name in () if owned else FIXED:
        require((source / name).read_bytes() == (task / "starter" / name).read_bytes(),
                f"changed {name}")
    require((source / "prompt.md").read_bytes() == (task / "prompt.md").read_bytes(),
            "changed prompt")
    for path in source.iterdir():
        require(path.name in (*FIXED, "src", "tests", "prompt.md", "target", ".git"),
                f"unexpected input {path.name}")
    require(owned or {p.name for p in (source / "src").iterdir()} == {"lib.rs"}, "unexpected source")
    for folder in ["src", "tests"]:
        directory = source / folder
        require(not directory.is_symlink() and not any(p.is_symlink() for p in directory.rglob("*")),
                f"symlink in {folder}")


def test(project, *flags, markers=None):
    args = ["cargo", "test", "--locked", "--no-fail-fast", *flags, "--",
            "--format", "pretty", "--color", "never", "--test-threads=1"]
    if markers:
        args.append("--show-output")
    result = run(args, project, 60)
    matches = re.findall(r"^test (\S+) \.\.\. (ok|FAILED|ignored)", result.stdout, re.M)
    row = {"exit": result.returncode, "tests": dict(matches)}
    if markers:
        lines = set(result.stdout.splitlines())
        row.update({name: text in lines for name, text in markers.items()})
    if result.returncode:
        row["detail"] = result.stdout[-1800:]
    return row


def complete(row, names):
    return row["exit"] == 0 and row["tests"] == dict.fromkeys(names, "ok")


def contracts(project, task):
    tests = project / "tests"
    if tests.exists():
        shutil.rmtree(tests)
    tests.mkdir()
    shutil.copyfile(task / "contracts.rs", tests / "external.rs")
    return {key: test(project, "--test", "external", *flags)
            for key, flags in PROFILES.items()}


def outcome(row):
    failed = [name for name, state in row["tests"].items() if state == "FAILED"]
    if row["exit"] == 101 and failed and "tests::legacy" not in failed:
        return "killed"
    if row["exit"] == 0:
        return "survived"
    return "inconclusive"


def integration(project, path):
    target = project / "tests" / "external.rs"
    target.parent.mkdir(exist_ok=True)
    shutil.copyfile(path, target)
    try:
        return test(project, "--test", "external")
    finally:
        target.unlink()


def matched_result(fault, control, expected):
    """Discount tests that also fail when the wrapper preserves semantics."""
    for row in (fault, control):
        if (outcome(row) == "inconclusive" or row["tests"].keys() != expected
                or row["tests"].get("tests::legacy") != "ok"):
            return "inconclusive"
        if "ignored" in row["tests"].values():
            return "inconclusive"
    if any(status == "FAILED" and control["tests"][name] == "ok"
           for name, status in fault["tests"].items()):
        return "killed"
    return "survived"


def read_ahead(project, source, expected, *, control=False):
    """Probe blocked writes independently of the four scored mutations."""
    renamed, entries = re.subn(r"(?m)^pub\s+fn\s+pump\b", "pub fn original_pump", source)
    # Keep the prefetched result on its stream, including EOF or an I/O error.
    modified, structs = re.subn(r"\bpub\s+struct\s+Relay\s*\{",
                                r"\g<0> probe_saved: Option<std::io::Result<Option<u8>>>,", renamed)
    if entries != 1 or structs != 1:
        return {"status": "inconclusive", "reason": "unsupported pump or Relay declaration"}
    task = HARD / "relay"
    path = project / "src/lib.rs"
    try:
        path.write_text(modified + "\n" + (task / "read-ahead.rs").read_text())
        own = test(project, "--lib", "--tests", markers={
            "attempted": "relay probe attempted a read",
            "consumed": "relay probe consumed a byte",
        })
        status = outcome(own) if own["tests"].keys() == expected else "inconclusive"
        if status == "killed" and not own["attempted"]:
            status = "inconclusive"
        if status == "survived" and not own["consumed"]:
            status = "not_exercised"
        if control:
            hidden = integration(project, task / "contracts.rs")
            for row, name in [(own, "tests::resume_short_write_then_flush"),
                              (hidden, "partial_writes_and_flush_barriers")]:
                require(outcome(row) == "killed" and row["tests"].get(name) == "FAILED",
                        f"read-ahead escaped {name}: {row}")
        return {"status": status, "result": own}
    finally:
        path.write_text(source)


def mutate(project, task, spec, source, expected, *, control, defects):
    # Wrap the public operation. No dependence on candidate variable names,
    # line numbers or a particular algorithm.
    entry = spec["entry"]
    renamed, count = re.subn(rf"(?m)^pub\s+fn\s+{entry}\b", f"pub fn original_{entry}", source)
    files = sorted(defects.glob("*.rs"))
    hard = task.resolve().parent == HARD
    require(len(files) == (4 if hard else 2), f"unexpected mutation count for {task.name}")
    if control and hard:
        # The weak test suite should demonstrate a real blind spot for each fault.
        weak = integration(project, task / "weak.rs")
        require(weak["tests"] and complete(weak, weak["tests"]), f"invalid weak control: {weak}")
    results = {}
    for file in files:
        if count != 1:
            results[file.stem] = {"status": "inconclusive", "reason": "entry not found"}
            continue
        path = project / "src/lib.rs"
        wrapper = file.read_text()
        path.write_text(renamed + "\n" + wrapper)
        own = test(project, "--lib", "--tests")
        status = outcome(own)
        if own["tests"].get("tests::legacy") != "ok" or own["tests"].keys() != expected:
            status = "inconclusive"
        results[file.stem] = {"status": status, "result": own}
        if task == HARD / "ledger" and file.stem == "undirected":
            # Preserve the copy, lookup table and comparisons. Only the rewrite
            # differs, so allocation assertions alone cannot earn credit.
            require(wrapper.count("*row = *old;") == 1, "stale ledger control")
            neutral = wrapper.replace("*row = *old;", "std::hint::black_box(old);")
            path.write_text(renamed + "\n" + neutral)
            matched = test(project, "--lib", "--tests")
            status = matched_result(own, matched, expected)
            results[file.stem].update(status=status, control=matched)
            if control:
                require(complete(matched, expected), f"ledger control failed: {matched}")
            path.write_text(renamed + "\n" + wrapper)
        if control:
            # Prove each defect is real independently of the reference tests.
            external = integration(project, task / "contracts.rs")
            require(outcome(external) == "killed" and set(external["tests"]) == set(spec["contracts"]),
                    f"{file.name} escaped hidden checks: {external}")
            if hard:
                basic = integration(project, task / "weak.rs")
                require(complete(basic, weak["tests"]), f"{file.name} caught by weak control: {basic}")
                results[file.stem]["weak"] = "survived"
    (project / "src/lib.rs").write_text(source)
    return results


def setup_meter(project, task, meter):
    # Build the candidate with a fixed measurement manifest. The timed binary
    # uses only std. Counting is opt-in and runs in a second process.
    meter.mkdir()
    (meter / "src").mkdir()
    shutil.copyfile(ROOT / "meter/Cargo.toml.in", meter / "Cargo.toml")
    shutil.copyfile(ROOT / "meter/Cargo.lock", meter / "Cargo.lock")
    shutil.copyfile(ROOT / "meter/main.rs.in", meter / "src/main.rs")
    shutil.copyfile(task / "starter/rust-toolchain.toml", meter / "rust-toolchain.toml")
    shutil.copyfile(project / "src/lib.rs", meter / "src/lib.rs")
    alias = task.name.replace("-", "_")
    (meter / "src/workload.rs").write_text(
        f"use subject as {alias};\n" + (task / "workload.rs").read_text()
    )


def measure(project, task, spec):
    meter = project.parent / "meter"
    setup_meter(project, task, meter)
    rows = {case: {"ns": []} for case in spec["cases"]}
    for flags in ([], ["--features", "count"]):
        result = run(["cargo", "run", "--locked", "--release", "--quiet", *flags,
                      "--", *rows], meter, 90)
        require(result.returncode == 0, "workload failed: " + result.stdout[-1200:])
        for line in result.stdout.splitlines():
            tokens = line.split()
            # Cargo can emit compiler diagnostics even with --quiet. Only
            # workload records count towards the required sample inventory.
            if not tokens or tokens[0] not in rows:
                continue
            case, *numbers = tokens
            if flags:
                require("count" not in rows[case], f"duplicate heap result for {case}")
                count, total, peak = map(int, numbers)
                rows[case].update(count=count, total=total, peak=peak)
            else:
                ns, = numbers
                rows[case]["ns"].append(int(ns))
    for row, limits in zip(rows.values(), spec["heap_limits"], strict=True):
        require(len(row["ns"]) == 7 and len(limits) == 3, "incomplete measurements")
        row["within_budget"] = all(row[k] <= limit for k, limit in
                                   zip(("count", "total", "peak"), limits))
    return rows


def materialize(task, candidate, project):
    """Overlay a candidate on the starter. Shipped tasks also bring their manifest and lockfile."""
    if not project.exists():
        shutil.copytree(task / "starter", project, ignore=shutil.ignore_patterns("target", ".git"))
    if task.parent == SHIPPED:
        for name in ("Cargo.toml", "Cargo.lock"):
            shutil.copyfile(candidate / name, project / name)
        shutil.rmtree(project / "src")
        shutil.copytree(candidate / "src", project / "src")
    else:
        shutil.copyfile(candidate / "src/lib.rs", project / "src/lib.rs")
    if (candidate / "tests").exists():
        shutil.copytree(candidate / "tests", project / "tests")


def grade(task, bundle, work, *, edges=False):
    spec = tomllib.loads((task / "rubric.toml").read_text())
    names = spec["contracts"]
    require(len(set(names)) == len(names) > 0 and len(set(spec["cases"])) == 2, "bad inventory")
    owned = task.parent == SHIPPED
    project = work / "candidate"
    shutil.copytree(task / "starter", project, ignore=shutil.ignore_patterns("target", ".git"))
    if bundle is None:
        if owned:
            require(shipped.prebuild(project) is None, "starter does not build")
        starter = contracts(project, task)
        for key, row in starter.items():
            require(outcome(row) == "killed" and set(row["tests"]) == set(names),
                    f"expected starter assertion failure in {key}: {row}")
        shutil.rmtree(project / "tests")
        candidate = task / "reference"
    else:
        candidate = bundle / task.name
        check_input(task, candidate)
    materialize(task, candidate, project)
    source = (project / "src/lib.rs").read_text()
    mutation_set = "edges" if edges else "default"
    if task.parent == HARD:
        mutation_set = "hard-v2"
    result = {"source": fingerprint(project), "mutation_set": mutation_set}
    if owned:
        result["mutation_set"] = "shipped-v1"
        # One dependency or allocator choice moves these workloads by 1.3x or more.
        result["time_limit"] = spec["time_limit"]
        result["choices"] = shipped.choices(project)
        failure = shipped.prebuild(project)
        if failure:
            result["build_error"] = failure
    own = {p: test(project, *flags) for p, flags in PROFILES.items()}
    result["own"] = own
    result["quality"] = {}
    for check in (["fmt", "--all", "--", "--check"],
                  ["clippy", "--locked", "--all-targets", "--", "-D", "warnings"]):
        job = run(["cargo", *check], project, 60)
        result["quality"][check[0]] = {"exit": job.returncode}
        if job.returncode:
            result["quality"][check[0]]["detail"] = job.stdout[-1000:]
    own_ok = all(row["exit"] == 0 and row["tests"].get("tests::legacy") == "ok"
                 for row in own.values())
    mutations = {}
    if own_ok:
        baseline = test(project, "--lib", "--tests")
        require(baseline["exit"] == 0 and baseline["tests"].get("tests::legacy") == "ok",
                "test inventory changed before mutation")
        defects = ROOT / "edges" / task.name if edges else task / "mutations"
        mutations = mutate(project, task, spec, source, baseline["tests"].keys(),
                           control=bundle is None, defects=defects)
        if task == HARD / "relay":
            probe = read_ahead(project, source, baseline["tests"].keys(), control=bundle is None)
            result["diagnostics"] = {"read-ahead": probe}
            if bundle is None:
                require(probe["status"] == "killed", f"invalid read-ahead control: {probe}")
    result["mutations"] = mutations
    external = contracts(project, task)
    result["contracts"] = external
    correct = all(complete(row, names) for row in external.values())
    if correct:
        try:
            result["metrics"] = (shipped.measure if owned else measure)(project, task, spec)
        except (ValueError, KeyError, IndexError) as e:
            result["measurement_error"] = str(e)
    result["valid"] = (own_ok and correct and "metrics" in result and
                       all(m["status"] != "inconclusive" for m in mutations.values()))
    killed = sum(m["status"] == "killed" for m in mutations.values())
    result["points"] = {
        "correctness": 30 if correct else 0,
        "tests": 20 * killed // len(mutations) if mutations else 0,
        "heap": sum(5 for r in result.get("metrics", {}).values() if r["within_budget"]),
    }
    if bundle is None:
        require(result["valid"] and sum(result["points"].values()) == 60 and
                all(q["exit"] == 0 for q in result["quality"].values()),
                f"bad positive control: {result}")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--controls", action="store_true")
    mode.add_argument("--bundle", type=Path)
    parser.add_argument("--suite", choices=SUITES, default="pilot")
    parser.add_argument("--edge-mutations", action="store_true",
                        help="use the alternate pilot faults on the same source copies")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    if args.edge_mutations and args.suite != "pilot":
        parser.error("--edge-mutations requires the pilot suite")
    results = {}
    for task in suite_tasks(args.suite):
        print(task.name, flush=True)
        with tempfile.TemporaryDirectory() as tmp:
            try:
                row = grade(task, args.bundle, Path(tmp), edges=args.edge_mutations)
            except (OSError, ValueError) as exc:
                row = {"valid": False, "error": str(exc)}
            results[task.name] = row
            print(row.get("points", row.get("error")))
            if not row["valid"]:
                print("Review failed or incomplete checks in", args.output)
    args.output.write_text(json.dumps(results, indent=2) + "\n")
    if not all(row["valid"] for row in results.values()):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
