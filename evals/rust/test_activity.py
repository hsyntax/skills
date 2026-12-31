"""Synthetic host observations exercise the comparison without running an agent."""

import json
from pathlib import Path
from tempfile import TemporaryDirectory
import tomllib
import unittest
from unittest.mock import patch

from activity import activity, audit, checkpoints, compare, templates
from pilot import HARD, fingerprint, suite_tasks
from prepare import RULES, SKILL, prepare
from score import blind, read, write


def trace(run):
    events = []
    if run["skill_sha256"]:
        events.append(dict(ms=1, kind="skill", sha256=run["skill_sha256"]))
    events.append(dict(ms=2, kind="read", key="REQUEST.md"))
    for i, name in enumerate(run["order"]):
        event = dict(ms=10 + i * 20, task=name, kind="read", key="src/lib.rs")
        if name == "ledger":
            event["owner"] = "account"
        events.extend([event, dict(ms=15 + i * 20, task=name, kind="edit")])
    return dict(run=run["run"], complete=True, environment="test host", trace=run["run"] + "-synthetic",
                elapsed_ms=100, tokens=None, events=events)


class Activity(unittest.TestCase):
    def test_repeated_tools_and_recovery(self):
        view = dict(kind="read", key="lib.rs", owner="account")
        search = dict(kind="search", key="account")
        failure = dict(kind="command", key="cargo test", result="compiler_error",
                       diagnostics=["E0382:row", "E0382:row"])
        events = [view, view, search, search, failure, failure, dict(kind="edit"),
                  view, dict(kind="command", key="cargo check", result="ok")]
        rows = [dict(e, ms=10 * i) for i, e in enumerate(events)]
        result = activity(rows, "account")
        self.assertEqual([result["repeat_" + k] for k in ("read", "search", "command")], [1, 1, 1])
        self.assertTrue(result["owner_seen_before_edit"])
        self.assertEqual(result["compiler_failures"], 2)
        self.assertEqual(result["repeated_diagnostics"], 1)
        self.assertEqual(result["unresolved"], 1)
        self.assertEqual(result["recovery_ms"], [])
        rows.append(dict(kind="command", key="cargo test", result="test_failure", ms=95))
        result = activity(rows, "account")
        self.assertEqual(result["recovery_ms"], [55])
        self.assertEqual(result["median_recovery_ms"], 55)
        self.assertEqual(result["unresolved"], 0)
        self.assertFalse(activity(rows[6:], "account")["owner_seen_before_edit"])
        self.assertIsNone(activity([], None)["owner_seen_before_edit"])

    def test_exposure_and_timeline(self):
        run = dict(run="test", order=["ledger"], skill_sha256="a" * 64)
        data = trace(run)
        self.assertEqual(audit(run, data), "verified")
        skill = data["events"].pop(0)
        data["events"].append(dict(skill, ms=20))
        self.assertEqual(audit(run, data), "missing or late guidance")
        self.assertEqual(audit(dict(run, skill_sha256=None), data), "unexpected guidance")
        self.assertEqual(audit(dict(run, skill_sha256="b" * 64), data), "unexpected guidance")
        self.assertEqual(audit(run, dict(data, complete=False)), "incomplete")
        self.assertEqual(audit(run, dict(data, events=[])), "empty trace")
        data["events"].append(dict(skill, ms=0))
        with self.assertRaisesRegex(ValueError, "ordered"):
            audit(run, data)

    def test_checkpoint_time_uses_independent_replay(self):
        events = [dict(ms=5, kind="command", result="ok")]
        events += [dict(ms=t, kind="edit", snapshot=d * 64)
                   for t, d in [(10, "a"), (20, "b"), (30, "b"), (40, "c")]]
        with patch("activity.verify", side_effect=[False, True, False]) as replay:
            result = checkpoints(HARD / "cache", events, Path("/private"))
        self.assertEqual(result["first_correct_ms"], 15)
        self.assertEqual(replay.call_count, 3)
        self.assertIsNone(checkpoints(None, events[:1], None)["first_correct_ms"])

    def test_single_rule_contrast(self):
        with TemporaryDirectory() as tmp:
            for rule, prefix in RULES.items():
                trial = Path(tmp) / rule
                prepare(trial, ["probe"], seed=19, suite="hard", omit=rule)
                runs = read(trial / "assignments.json")["runs"]
                self.assertEqual(runs[0]["prompt"], runs[1]["prompt"])
                self.assertNotEqual(runs[0]["skill_sha256"], runs[1]["skill_sha256"])
                for run in runs:
                    path = trial / run["run"] / "guidance/rust/SKILL.md"
                    lines = (SKILL / "SKILL.md").read_text().splitlines()
                    if run["condition"] == "omitted":
                        lines = [line for line in lines if not line.startswith(prefix)]
                    self.assertEqual(path.read_text().splitlines(), lines)

    def test_revision_pair_tracks_changes_to_supporting_files(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            trial, old = root / "trial", root / "old"
            old.mkdir()
            (old / "SKILL.md").write_bytes((SKILL / "SKILL.md").read_bytes())
            (old / "example.md").write_text("original example")
            prepare(trial, ["test"], seed=418, suite="hard", original=old)
            a, b = read(trial / "assignments.json")["runs"]
            self.assertEqual(a["order"], b["order"])
            self.assertEqual(a["prompt"], b["prompt"])
            self.assertEqual(a["skill_sha256"], b["skill_sha256"])
            self.assertNotEqual(a["guidance_sha256"], b["guidance_sha256"])
            pair = compare(trial, root / "logs", root)["pairs"][0]
            guide = trial / pair["original"]["run"] / "guidance/rust"
            self.assertEqual((guide / "example.md").read_text(), "original example")
            blind(trial, root / "clean")
            (guide / "example.md").write_text("edited during trial")
            with self.assertRaisesRegex(ValueError, "changed guidance"):
                blind(trial, root / "changed")

    def test_compare(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            trial, logs, reviews = root / "trial", root / "logs", root / "reviews"
            prepare(trial, ["test"], seed=19, suite="hard")
            blind(trial, reviews)
            runs = read(trial / "assignments.json")["runs"]
            self.assertIsNone(compare(trial, logs, root)["pairs"][0]["delta"])
            (logs / "run-01").mkdir(parents=True)
            templates(trial, logs)
            before = compare(trial, logs, root)["pairs"][0]
            self.assertEqual(before["control"]["status"], "missing grades")
            self.assertIsNone(before["delta"])
            for run in runs:
                key = run["run"]
                guided = run["condition"] == "skill"
                path = logs / f"{key}.json"
                data = dict(read(path), **trace(run))
                if guided:
                    data.update(tokens=300, elapsed_ms=120)
                path.write_text(json.dumps(data))
                code = read(reviews / "key.json")[key]["ledger"]
                decision = reviews / "work/ledger" / code / "reuse.json"
                decision.write_text(json.dumps(dict(read(decision), reused=guided, evidence="calls")))
                grades = {}
                for task in suite_tasks("hard"):
                    names = tomllib.loads((task / "rubric.toml").read_text())["contracts"]
                    success = dict(exit=0, tests=dict.fromkeys(names, "ok"))
                    grades[task.name] = dict(
                        source=fingerprint(trial / key / task.name), valid=True,
                        contracts=dict(debug=success, release=success),
                        points=dict(tests=20, heap=10), metrics={},
                        quality=dict(fmt=dict(exit=0), clippy=dict(exit=0)))
                write(root / path.name, grades)
            pair = compare(trial, logs, root, reviews)["pairs"][0]
            self.assertEqual(pair["delta"]["elapsed_ms"], 20)
            self.assertEqual(pair["delta"]["tasks"]["ledger"]["reused"], 1)
            self.assertNotIn("tokens_per_correct", pair["delta"])
            self.assertEqual(pair["skill"]["tokens_per_correct"], 100)
            self.assertIsNone(pair["control"]["tokens_per_correct"])
            self.assertIsNone(pair["reference_comparison"]["ledger"])
            self.assertIsNone(pair["skill"]["tasks"]["ledger"]["references"])
            path.write_text(json.dumps(dict(data, environment="changed")))
            self.assertIsNone(compare(trial, logs, root)["pairs"][0]["delta"])
            path.write_text(json.dumps(dict(data, complete=False)))
            self.assertIsNone(compare(trial, logs, root)["pairs"][0]["delta"])
            path.write_text(json.dumps(data))
            grade_file = root / path.name
            grade_file.write_text(json.dumps(dict(grades, ledger={"error": "invalid input"})))
            self.assertIsNone(compare(trial, logs, root)["pairs"][0]["delta"])
            grade_file.write_text(json.dumps(grades))
            data["sources"]["relay"] = "wrong"
            path.write_text(json.dumps(data))
            with self.assertRaisesRegex(ValueError, "unbound"):
                compare(trial, logs, root)
