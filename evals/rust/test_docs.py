"""Check guide regressions without needing a Rust installation."""

from pathlib import Path
import runpy
from subprocess import CompletedProcess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

checker = runpy.run_path(str(Path(__file__).resolve().parents[2] / "scripts/check-rust-skill.py"))
check_guide = checker["check_guide"]
GUIDE = (checker["SKILL"] / "SKILL.md").read_text()


class Guide(unittest.TestCase):
    def test_context_limits(self):
        for addition in ("\nx" * (checker["MAX_CHARS"] // 2), "x" * (checker["MAX_LINE"] + 1)):
            with self.assertRaisesRegex(ValueError, "SKILL.md"):
                check_guide(GUIDE + "\n" + addition)

    def test_command_drift(self):
        for change in (
            GUIDE.replace("--timings", "--timing"),
            GUIDE.replace("cargo fmt --all -- --check", ""),
            GUIDE + "\n`cargo install tool`",
        ):
            with self.assertRaisesRegex(ValueError, "Cargo smoke test"):
                check_guide(change)

    def test_rustc_explanation_required(self):
        def explain(args, **kwargs):
            if args[-1] == "E9999":
                return CompletedProcess(args, 1, b"")
            return CompletedProcess(args, 0, b"ok")

        with patch("subprocess.run", side_effect=explain) as rustc:
            check_guide(GUIDE)
            rustc.assert_any_call(["rustc", "--explain", "E0382"], capture_output=True)
            with self.assertRaisesRegex(ValueError, "E9999"):
                check_guide(GUIDE + "\nE9999")
            with self.assertRaisesRegex(ValueError, "four digits"):
                check_guide(GUIDE + "\nE382")

    def test_successful_cargo_exit_with_zero_tests(self):
        with TemporaryDirectory() as tmp, patch("subprocess.run") as run:
            root = Path(tmp)
            (root / "tour").mkdir()
            run.return_value = CompletedProcess([], 0, "running 0 tests")
            with self.assertRaisesRegex(ValueError, "missed the integration test"):
                checker["check_commands"](root)
