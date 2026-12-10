import unittest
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

    def test_frozen(self):
        self.assertEqual(lab.check_frozen()["protocol"], lab.PROTOCOL)


if __name__ == "__main__":
    unittest.main()
