"""Exercise the operator tools without an agent, network, or Rust compiler."""

import json
from pathlib import Path
from subprocess import CompletedProcess
from types import SimpleNamespace
import tempfile
import unittest
from unittest.mock import patch

from pilot import HARD, SHIPPED, TASKS, check_input, complete, fingerprint, matched_result, measure, outcome
from prepare import SKILL, prepare
from score import WEIGHTS, blind, read, report, score, write


class Fixtures(unittest.TestCase):
    def test_pair_and_mask(self):
        with tempfile.TemporaryDirectory() as temp:
            trial, hidden = Path(temp) / "trial", Path(temp) / "reviews"
            prepare(trial, ["test"], seed=7)
            a, b = read(trial / "assignments.json")["runs"]
            self.assertEqual(a["order"], b["order"])
            self.assertEqual({a["condition"], b["condition"]}, {"control", "skill"})
            self.assertEqual(len(a["order"]), 5)
            for run in (a, b):
                bundle = trial / run["run"]
                if run["condition"] == "skill":
                    guide = bundle / "guidance/rust"
                    self.assertIn("guidance/rust/SKILL.md", run["prompt"])
                    self.assertEqual((guide / "SKILL.md").read_bytes(), (SKILL / "SKILL.md").read_bytes())
                    self.assertTrue((guide / "references/testing.md").is_file())
                else:
                    self.assertIn("Do not use any skills", run["prompt"])
                    self.assertFalse((bundle / "guidance").exists())
                for name in run["order"]:
                    check_input(TASKS / name, bundle / name)
                    self.assertEqual({p.name for p in (bundle / name).iterdir()},
                                     {"prompt.md", "src", "Cargo.toml", "Cargo.lock",
                                      "rust-toolchain.toml"})
            blind(trial, hidden)
            key = read(hidden / "key.json")
            for name in a["order"]:
                self.assertEqual({key[r["run"]][name] for r in (a, b)}, {"01", "02"})
                folder = hidden / "work" / name
                self.assertEqual(read(folder / "01/review.json").keys(), WEIGHTS.keys())
                self.assertFalse((folder / "key.json").exists())
            task = TASKS / a["order"][0]
            src = trial / a["run"] / task.name
            (src / "Cargo.toml").write_text("")
            with self.assertRaises(ValueError):
                check_input(task, src)

    def test_hard_bundles_keep_grading_material_private(self):
        with tempfile.TemporaryDirectory() as temp:
            trial, hidden = Path(temp) / "trial", Path(temp) / "reviews"
            prepare(trial, ["test"], seed=416, suite="hard")
            plan = read(trial / "assignments.json")
            self.assertEqual(plan["suite"], "hard")
            a, b = plan["runs"]
            self.assertEqual(a["order"], b["order"])
            self.assertEqual(set(a["order"]), {"cache", "ledger", "relay"})
            blind(trial, hidden)
            for name in a["order"]:
                bundle = trial / a["run"] / name
                check_input(HARD / name, bundle)
                self.assertEqual({p.name for p in (bundle / "src").iterdir()}, {"lib.rs"})
                self.assertFalse((bundle / "tests").exists())
                self.assertEqual({p.name for p in (hidden / "work" / name).iterdir()},
                                 {"criteria.json", "prompt.md", "01", "02"})

    def test_shipped_bundles_own_their_manifest(self):
        with tempfile.TemporaryDirectory() as temp:
            trial, hidden = Path(temp) / "trial", Path(temp) / "reviews"
            prepare(trial, ["test"], seed=3, suite="shipped")
            a, b = read(trial / "assignments.json")["runs"]
            self.assertEqual(set(a["order"]), {"decode", "routes", "tally"})
            self.assertIn("crates.io dependencies", (trial / a["run"] / "REQUEST.md").read_text())
            blind(trial, hidden)
            self.assertTrue((hidden / "work/tally/01/Cargo.toml").is_file())
            source = trial / a["run"] / "tally"
            task = SHIPPED / "tally"
            self.assertEqual({p.name for p in (source / "src").iterdir()}, {"lib.rs", "main.rs"})
            manifest = source / "Cargo.toml"
            original = manifest.read_text()
            allowed = original + (
                '\n[profile.release]\nlto = "thin"\n\n[lints.rust]\nunsafe_code = "forbid"\n'
)
            allowed = allowed.replace('serde_json = "1"',
                                      'serde_json = "1"\nmimalloc = { version = "3", default-features = false }')
            manifest.write_text(allowed)
            check_input(task, source)
            for change in (
                original.replace('serde_json = "1"', 'serde_json = { path = "../vendored" }'),
                original.replace('serde_json = "1"', 'serde_json = { git = "https://example.test/x" }'),
                original.replace('name = "tally"', 'name = "other"'),
                original.replace("debug = 0", "debug = 1"),
                original + '\n[patch.crates-io]\nserde_json = { path = "x" }\n',
                original + '\n[build-dependencies]\ncc = "1"\n',
            ):
                manifest.write_text(change)
                with self.assertRaises(ValueError):
                    check_input(task, source)
            manifest.write_text(original)
            (source / "build.rs").write_text("fn main() {}")
            with self.assertRaises(ValueError):
                check_input(task, source)

    def test_measurement_inventory_with_diagnostics(self):
        spec = {"cases": ["fast", "slow"], "heap_limits": [[1, 1, 1], [1, 1, 1]]}
        times = "warning: unused variable\n\n" + "fast 1\nslow 2\n" * 7
        counts = "fast 1 1 1\nslow 2 2 2\n"
        for timing, heap, valid in [(times, counts, True), (times + "fast 1\n", counts, False),
                                    (times, counts + "slow 0 0 0\n", False)]:
            with tempfile.TemporaryDirectory() as tmp, patch("pilot.run") as runner:
                runner.side_effect = [CompletedProcess([], 0, text) for text in (timing, heap)]
                project = Path(tmp) / "crate"
                (project / "src").mkdir(parents=True)
                (project / "src/lib.rs").touch()
                if valid:
                    rows = measure(project, TASKS / "feed", spec)
                    self.assertTrue(rows["fast"]["within_budget"])
                    self.assertFalse(rows["slow"]["within_budget"])
                else:
                    with self.assertRaises(ValueError):
                        measure(project, TASKS / "feed", spec)

    def test_charge_only_failures_unique_to_the_defect(self):
        def result(*failures):
            tests = {name: "FAILED" if name in failures else "ok"
                     for name in ("tests::legacy", "allocation", "direction")}
            return {"exit": 101 if failures else 0, "tests": tests}

        names = result()["tests"].keys()
        overhead = result("allocation")
        self.assertEqual(matched_result(overhead, overhead, names), "survived")
        self.assertEqual(matched_result(result("allocation", "direction"), overhead, names), "killed")
        self.assertEqual(matched_result(result("direction"), result(), names), "killed")
        for invalid in [result("tests::legacy"), {"exit": 124, "tests": {}},
                        {"exit": 0, "tests": {"tests::legacy": "ok"}}]:
            self.assertEqual(matched_result(overhead, invalid, names), "inconclusive")
            self.assertEqual(matched_result(invalid, overhead, names), "inconclusive")

    def test_mutation_and_inventory(self):
        ok = {"exit": 0, "tests": {"a": "ok"}}
        self.assertTrue(complete(ok, ["a"]))
        self.assertFalse(complete(ok, ["a", "b"]))
        self.assertEqual(outcome(ok), "survived")
        for status, tests in [(124, {"a": "FAILED"}), (101, {}), (101, {"tests::legacy": "FAILED"})]:
            self.assertEqual(outcome({"exit": status, "tests": tests}), "inconclusive")
        self.assertEqual(outcome({"exit": 101, "tests": {"a": "FAILED"}}), "killed")


class Scoring(unittest.TestCase):
    def setUp(self):
        self.review = {k: {"met": True, "evidence": "example"} for k in WEIGHTS}
        self.row = {"valid": True, "points": {"correctness": 30, "tests": 20, "heap": 10},
                    "metrics": {"a": {"ns": [2] * 7}, "b": {"ns": [3] * 7}}}

    def test_all_dimensions(self):
        self.assertEqual(score(self.row, self.review, self.row)["total"], 100)
        ref = {"valid": True, "metrics": {k: {"ns": [1] * 7} for k in ("a", "b")}}
        self.review["reliability"]["met"] = False
        self.assertEqual(score(self.row, self.review, ref)["total"], 80)

    def test_report_is_bound_to_reviewed_sources(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            trial = root / "trial"
            prepare(trial, ["test"], seed=415)
            reviews = root / "reviews"
            blind(trial, reviews)
            args = SimpleNamespace(grades=root, reviews=reviews, output=root / "report.json",
                                   reference=None)
            for run, codes in read(reviews / "key.json").items():
                grades = {}
                for name, code in codes.items():
                    folder = reviews / "work" / name / code
                    (folder / "review.json").write_text(json.dumps(self.review))
                    grades[name] = dict(self.row, source=fingerprint(trial / run / name))
                write(root / f"{run}.json", grades)
            report(args)
            self.assertEqual(len(read(args.output)), 2)
            file = root / f"{run}.json"
            grades[name]["mutation_set"] = "edges"
            file.write_text(json.dumps(grades))
            with self.assertRaisesRegex(ValueError, "mutation sets"):
                report(args)
            del grades[name]["mutation_set"]
            file.write_text(json.dumps(grades))
            (folder / "src/lib.rs").write_text("changed")
            with self.assertRaisesRegex(ValueError, "changed review"):
                report(args)

    def test_shipped_tasks_use_their_own_time_limit(self):
        ref = {"valid": True, "metrics": {"a": {"ns": [10] * 7}, "b": {"ns": [2] * 7}}}
        self.row["metrics"] = {"a": {"ns": [13] * 7}, "b": {"ns": [2] * 7}}
        self.assertEqual(score(self.row, self.review, ref)["points"]["speed"], 10)
        self.row["time_limit"] = 1.25
        self.assertEqual(score(self.row, self.review, ref)["points"]["speed"], 5)

    def test_unmeasured_and_incorrect(self):
        self.assertIsNone(score(self.row, self.review, None)["total"])
        self.row["valid"] = False
        self.row["points"]["correctness"] = 0
        partial = score(self.row, self.review, self.row)
        self.assertIsNone(partial["total"])
        self.assertEqual((partial["points"]["speed"], partial["points"]["heap"]), (0, 0))
        self.review["architecture"]["evidence"] = " "
        with self.assertRaises(ValueError):
            score(self.row, self.review, None)
