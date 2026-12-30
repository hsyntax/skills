"""Check private snapshot capture and replay, including real debug and release tests."""

import os
from pathlib import Path
import shutil
import tempfile
import unittest
from unittest.mock import patch

from checkpoint import capture, verify
from pilot import TASKS, fingerprint
from prepare import prepare


class Checkpoints(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.trial = Path(temp.name) / "trial"
        self.dest = Path(temp.name) / "private"
        prepare(self.trial, ["probe"], seed=42)
        self.task = TASKS / "feed"
        self.source = self.trial / "run-01/feed"

    def freeze(self):
        digest = capture(self.trial, "run-01", "feed", self.dest)
        self.assertEqual(digest, fingerprint(self.source))
        return self.dest / "run-01/feed" / digest, digest

    def test_replay(self):
        (self.source / "target").mkdir()
        starter = self.freeze()
        self.assertEqual(starter, self.freeze())
        self.assertFalse((starter[0] / "target").exists())
        path = self.source / "src/lib.rs"
        shutil.copyfile(self.task / "reference/src/lib.rs", path)
        reference = self.freeze()
        path.write_text('#[cfg(not(debug_assertions))] compile_error!("release");\n' + path.read_text())
        broken = self.freeze()
        shared = self.dest / "shared"
        with patch.dict(os.environ, CARGO_TARGET_DIR=str(shared), CARGO_NET_OFFLINE="true"):
            self.assertFalse(verify(self.task, *starter))
            self.assertTrue(verify(self.task, *reference))
            self.assertFalse(verify(self.task, *broken))
            self.assertEqual(os.environ["CARGO_TARGET_DIR"], str(shared))
        self.assertFalse(shared.exists())
        self.assertFalse(list(self.dest.rglob("external.rs")))
        self.assertFalse((self.source / "tests").exists())

    def test_reject_modified_or_missing_evidence(self):
        (self.source / "tests").mkdir()
        (self.source / "tests/check.rs").touch()
        snapshot, digest = self.freeze()
        (snapshot / "tests/check.rs").write_text("// changed")
        with self.assertRaisesRegex(ValueError, "source mismatch"):
            verify(self.task, snapshot, digest)
        with self.assertRaisesRegex(ValueError, "source mismatch"):
            self.freeze()
        (snapshot / "Cargo.lock").write_text("")
        with self.assertRaisesRegex(ValueError, "changed Cargo.lock"):
            verify(self.task, snapshot, digest)
        with self.assertRaises(OSError):
            verify(self.task, snapshot / "absent", digest)
        with self.assertRaisesRegex(ValueError, "outside"):
            capture(self.trial, "run-01", "feed", self.trial / "run-02")
        with self.assertRaisesRegex(ValueError, "unknown"):
            capture(self.trial, "run-99", "feed", self.dest)

    def test_incomplete_replay_is_not_a_wrong_answer(self):
        checkpoint = self.freeze()
        for status in [0, 101, 124, -9]:
            with self.subTest(status=status), patch("checkpoint.contracts") as replay:
                replay.return_value = {"debug": {"exit": 101, "tests": {"grammar": "FAILED"}},
                                       "release": {"exit": status, "tests": {}}}
                with self.assertRaises(ValueError):
                    verify(self.task, *checkpoint)
