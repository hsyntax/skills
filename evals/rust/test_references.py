"""Check task-level reference evidence without running agents."""

import tomllib
import unittest

from activity import GENERAL, audit, compare_references, observed_outcome, reference_usage
from pilot import SUITES, suite_tasks
from prepare import SKILL


class References(unittest.TestCase):
    def test_targets_exist_and_match_the_suite(self):
        for suite in SUITES:
            for task in suite_tasks(suite):
                rubric = tomllib.loads((task / "rubric.toml").read_text())
                guidance = rubric["guidance"]
                targets = guidance["targets"]
                other = GENERAL.union(guidance["related"])
                self.assertTrue(targets)
                self.assertFalse(targets.keys() & other)
                for path in targets.keys() | other:
                    self.assertTrue((SKILL / path).is_file(), path)
                for target in targets.values():
                    kind, name = target.split("/")
                    if kind == "mutation":
                        self.assertTrue((task / "mutations" / (name + ".rs")).is_file())
                    elif kind == "diagnostic":
                        self.assertTrue((task / (name + ".rs")).is_file())
                    elif kind == "contract":
                        self.assertIn(name, rubric["contracts"])
                    else:
                        self.assertIn(kind, ("time", "heap"))
                        self.assertIn(name, rubric["cases"])

    def test_task_boundary_and_reuse(self):
        def view(path, task="ledger"):
            return dict(kind="read", task=task, resource=path, ms=10)

        events = [view("a"), view("a"), view("b", "cache"), view("c", "relay"),
                  dict(kind="edit", task="ledger", ms=10), view("d"), view("a"),
                  view("e"), view("f"), view("g", "relay")]
        guidance = dict(targets=dict.fromkeys("abcdg"), related=["e"])
        self.assertEqual(reference_usage(events, "ledger", guidance), {
            "before": ["a"], "carried": ["b", "c"], "late": ["d"], "missed": ["g"],
            "related": ["e"], "unplanned": ["f"],
        })
        self.assertIsNone(reference_usage(events, "relay", guidance))

    def test_outcomes_and_missing_measurements(self):
        grade = dict(valid=True, metrics={"x": dict(ns=[12, 90, 8], within_budget=False)},
                     mutations={"y": {"status": "survived"}},
                     contracts={p: {"tests": {"z": "ok"}} for p in ("debug", "release")})
        self.assertEqual(observed_outcome(grade, "time/x"), 12)
        self.assertIs(observed_outcome(grade, "heap/x"), False)
        self.assertIs(observed_outcome(grade, "contract/z"), True)
        self.assertIs(observed_outcome(grade, "mutation/y"), False)
        self.assertIsNone(observed_outcome(grade, "mutation/missing"))
        self.assertIsNone(observed_outcome(grade, "diagnostic/read-ahead"))
        for status, expected in [("not_exercised", None), ("inconclusive", None),
                                 ("survived", False), ("killed", True)]:
            grade["diagnostics"] = {"read-ahead": {"status": status}}
            self.assertIs(observed_outcome(grade, "diagnostic/read-ahead"), expected)
        self.assertIsNone(observed_outcome(dict(grade, valid=False), "heap/x"))

        def row(status, value):
            return dict(references={k: ["doc"] if k == status else []
                                    for k in ("before", "carried", "late", "missed")},
                        targets={"doc": "mutation/y"}, outcomes={"mutation/y": value})

        base = row("missed", False)
        new = row("before", True)
        self.assertEqual(compare_references(base, new)["doc"]["delta"], 1)
        self.assertIsNone(compare_references(row("late", None), new)["doc"]["delta"])
        self.assertIsNone(compare_references(dict(base, references=None), new))

    def test_unnecessary_requires_evidence(self):
        run = dict(run="test", order=["ledger"], skill_sha256="x")
        bad = dict(kind="read", ms=1, key="foo", unnecessary_reason="irrelevant")
        trace = dict(run="test", complete=True, trace="trace", environment="host",
                     elapsed_ms=2, tokens=None, events=[bad])
        with self.assertRaisesRegex(ValueError, "resource and reason"):
            audit(run, trace)
