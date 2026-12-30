"""Exercise the operator tools without an agent, network, or Rust compiler."""

import json
from pathlib import Path
from types import SimpleNamespace
import tempfile
import unittest

from pilot import TASKS, check_input, complete, fingerprint, outcome
from prepare import prepare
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
            (folder / "src/lib.rs").write_text("changed")
            with self.assertRaisesRegex(ValueError, "changed review"):
                report(args)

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
