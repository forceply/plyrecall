import unittest
from argparse import Namespace
from unittest.mock import patch
import tempfile
from pathlib import Path
import research_lab as lab


class LabTests(unittest.TestCase):
    def test_interval_null_and_repeatable(self):
        self.assertEqual(lab.paired_interval([0, 0, 0]), [0, 0])
        self.assertEqual(lab.paired_interval([-0.5, 0, 0.5]), lab.paired_interval([-0.5, 0, 0.5]))
        with self.assertRaises(ValueError):
            lab.paired_interval([1])

    def test_missing_shard(self):
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaises(FileNotFoundError):
                lab.load_shard(Path(d))

    def test_failed_shard(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d)
            lab.write(p / "manifest.json", {})
            lab.write(p / "status.json", {"status":"failed"})
            with self.assertRaisesRegex(ValueError, "failed/corrupt"):
                lab.load_shard(p)

    def test_event_accounting(self):
        cfg = dict(items=2, horizon=30, budget=8, navigation=1, entry=1,
                   feedback=1, accessibility=1, interruption_every=1, interruption_duration=3)
        seed = next(s for s in range(100) if lab.draw(s,2,0,0)%3 == 1)
        row = dict(seed=seed, policy=lab.POLICIES[0], observations=[dict(item=0, at=0, recalled=True, duration=6)],
                   review_count=1, study_time=6, elapsed_time=9, unused_budget=2, wait_time=0,
                   interruption_time=3, stop_reason="policy_stop")
        lab.validate_events(row, cfg)
        for field, value in [("at", 1), ("item", 1), ("duration", 4), ("recalled", 1)]:
            bad = dict(row, observations=[dict(row["observations"][0], **{field:value})])
            with self.subTest(field=field), self.assertRaises(ValueError):
                lab.validate_events(bad, cfg)
        with self.assertRaisesRegex(ValueError, "interruption"):
            lab.validate_events(dict(row, elapsed_time=6), cfg)
        with self.assertRaisesRegex(ValueError, "stopped"):
            lab.validate_events(dict(row, unused_budget=14), dict(cfg, budget=20))

    def test_aggregate_rejects_self_declared_extent_and_missing_platform(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d)
            (path / "manifest.json").touch()
            args = Namespace(input=d, output=str(path / "summary.json"), expected_profile="smoke",
                             expected_shards=2, expected_count=8, expected_os="Linux,Windows,Darwin")
            manifest = dict(profile="smoke", shards=1, seed_count=8, runner=dict(os="Linux"))
            with patch.object(lab, "load_shard", return_value=(manifest, {}, {})):
                with self.assertRaisesRegex(ValueError, "experiment extent"):
                    lab.aggregate(args)
                manifest["shards"] = 2
                manifest["seed_count"] = 4
                with self.assertRaisesRegex(ValueError, "experiment extent"):
                    lab.aggregate(args)
                manifest["seed_count"] = 8
                with self.assertRaisesRegex(ValueError, "platform/profile missing"):
                    lab.aggregate(args)

    def test_failure_summary_cli(self):
        import subprocess
        import sys
        with tempfile.TemporaryDirectory() as d:
            output = Path(d) / "summary.json"
            result = subprocess.run([sys.executable, str(lab.ROOT / "scripts/research_lab.py"),
                "aggregate", "--input", d, "--output", str(output), "--expected-profile", "smoke",
                "--expected-shards", "2", "--expected-count", "8", "--expected-os", "Linux"],
                capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(lab.read(output)["status"], "failed")
            self.assertEqual(lab.read(output)["error"], "no shards")

    def test_frozen(self):
        self.assertEqual(lab.check_frozen()["protocol"], lab.PROTOCOL)
        self.assertEqual(lab.check_frozen(lab.sha(lab.LAB / "protocol.json"))["protocol"], lab.PROTOCOL)
        with self.assertRaisesRegex(ValueError, "independent protocol digest"):
            lab.check_frozen("0" * 64)


if __name__ == "__main__":
    unittest.main()
