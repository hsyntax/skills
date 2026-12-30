"""Prepare implicit activation probes and score host-observed load events."""

import argparse
import json
from pathlib import Path
from random import SystemRandom
from tempfile import TemporaryDirectory
import tomllib

CASES = Path(__file__).with_name("cases.toml")
MANIFEST = '[package]\nname = "app"\nversion = "0.1.0"\nedition = "2021"\n'
STATES = ("loaded", "absent", "unknown")


def inventory():
    cases = {}
    for pair in tomllib.loads(CASES.read_text(encoding="utf-8"))["pair"]:
        for kind in ("positive", "negative"):
            prompt = pair[kind]
            files = dict(pair.get("shared") or pair[f"{kind}_files"])
            if any(path.startswith("src/") and path.endswith(".rs") for path in files):
                files.setdefault("Cargo.toml", MANIFEST)
            if not files or not prompt.strip() or prompt in cases:
                raise ValueError(f"Invalid probe: {prompt}")
            cases[prompt] = (kind == "positive", files)
    if len(cases) != 20:
        raise ValueError("Expected ten distinct positive/negative pairs")
    return cases


def prepare(root):
    cases = inventory()
    prompts = list(cases)
    SystemRandom().shuffle(prompts)
    root.mkdir()
    (root / "observations").mkdir()
    jobs = {f"{i:02}": prompt for i, prompt in enumerate(prompts, 1)}
    for key, prompt in jobs.items():
        directory = root / "work" / key
        for path, contents in cases[prompt][1].items():
            dest = directory / path
            if not dest.resolve().is_relative_to(directory.resolve()):
                raise ValueError(f"Unsafe fixture path: {path}")
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(contents.rstrip() + "\n", encoding="utf-8")
    (root / "prompts.json").write_text(json.dumps(jobs, indent=2) + "\n", encoding="utf-8")
    return jobs


def jobs_for(root, cases):
    jobs = json.loads((root / "prompts.json").read_text(encoding="utf-8"))
    if set(jobs) != {f"{i:02}" for i in range(1, 21)} or set(jobs.values()) != set(cases):
        raise ValueError("Run does not match the current prompt inventory")
    return jobs


def record(root, key, state, evidence):
    if key not in jobs_for(root, inventory()) or state not in STATES or not evidence.strip():
        raise ValueError("Expected a valid job ID, observation and nonempty evidence")
    with (root / "observations" / f"{key}.json").open("x", encoding="utf-8") as out:
        json.dump({"state": state, "evidence": evidence}, out)
        out.write("\n")


def score(root):
    cases = inventory()
    groups = {name: [] for name in ("tp", "tn", "fp", "fn", "unknown", "missing")}
    for key, prompt in jobs_for(root, cases).items():
        path = root / "observations" / f"{key}.json"
        if not path.exists():
            groups["missing"].append(key)
            continue
        row = json.loads(path.read_text(encoding="utf-8"))
        if row["state"] not in STATES or not row["evidence"].strip():
            raise ValueError(f"Invalid observation {key}")
        expected = cases[prompt][0]
        group = "unknown"
        if row["state"] == "loaded":
            group = "tp" if expected else "fp"
        elif row["state"] == "absent":
            group = "fn" if expected else "tn"
        groups[group].append(key)
    counts = {name: len(ids) for name, ids in groups.items()}
    tp = counts["tp"]
    return {
        "counts": counts,
        "precision": tp / (tp + counts["fp"]) if tp + counts["fp"] else None,
        "recall": tp / (tp + counts["fn"]) if tp + counts["fn"] else None,
        "ids": groups,
    }


def self_test():
    if not __debug__:
        raise RuntimeError("Self-test requires Python assertions enabled")
    cases = inventory()
    with TemporaryDirectory() as tmp:
        root = Path(tmp) / "run"
        jobs = prepare(root)
        empty = score(root)
        assert empty["counts"]["missing"] == 20
        assert empty["precision"] is None and empty["recall"] is None
        seen = {True: 0, False: 0}
        for key, prompt in jobs.items():
            positive, files = cases[prompt]
            directory = root / "work" / key
            paths = {p.relative_to(directory).as_posix() for p in directory.rglob("*") if p.is_file()}
            assert paths == set(files)
            seen[positive] += 1
            if seen[positive] == 1:
                state = "unknown"
            elif seen[positive] == 2 or (positive and seen[positive] == 3):
                state = "absent" if positive else "loaded"
            else:
                state = "loaded" if positive else "absent"
            record(root, key, state, "synthetic observation")
        result = score(root)
        assert result["counts"] == dict(tp=7, tn=8, fp=1, fn=2, unknown=2, missing=0)
        assert result["precision"] == 7 / 8 and result["recall"] == 7 / 9
    print("20 fixtures and synthetic scoring checks passed. No activation measured.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    actions.add_parser("self-test")
    for name in ("prepare", "score", "record"):
        command = actions.add_parser(name)
        command.add_argument("run", type=Path)
        if name == "record":
            command.add_argument("id")
            command.add_argument("state", choices=STATES)
            command.add_argument("evidence")
    args = parser.parse_args()
    if args.action == "self-test":
        self_test()
    elif args.action == "prepare":
        prepare(args.run)
        print(args.run / "prompts.json")
    elif args.action == "record":
        record(args.run, args.id, args.state, args.evidence)
    else:
        result = score(args.run)
        print(json.dumps(result, indent=2))
        if result["counts"]["missing"] or result["counts"]["unknown"]:
            raise SystemExit(2)


if __name__ == "__main__":
    main()
