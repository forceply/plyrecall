import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from check_evaluation_split import verify, digest


def h(s):
    return hashlib.sha256(s.encode()).hexdigest()


class SplitTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.index = self.root / "index.jsonl"
        self.manifest = self.root / "manifest.json"
        self.rev = "1" * 40
        self.protocol = self.root / "protocol.json"
        self.dataset = self.root / "dataset.json"
        self.protocol.write_bytes(b"protocol")
        self.dataset.write_bytes(b"dataset")
        self.rows = [
            dict(record_sha256=h("record"+s), content_sha256=h("content"+s), split=s,
                 timestamp_utc=i, groups={"player":h("player"+s), "family":h("family"+s)})
            for i, s in enumerate(("train", "development", "holdout"))]
        self.m = dict(schema_version=1, evaluation_id="synthetic-split-test", protocol_version="test-v1",
                      evaluator_revision=self.rev, protocol_sha256=h("protocol"),
                      dataset=dict(id="synthetic", version="v1", sha256=h("dataset")),
                      candidates=[dict(id="fixture", algorithm_version="a1", model_version="m1",
                                       config_sha256=h("config"), weights_sha256=None)],
                      counts={s:1 for s in ("train", "development", "holdout")},
                      disjoint_groups=["player","family"], chronological=True)

    def prepare(self):
        self.index.write_text("".join(json.dumps(r)+"\n" for r in self.rows))
        self.m["split_index_sha256"] = digest(self.index)
        self.manifest.write_text(json.dumps(self.m))
        return digest(self.manifest)

    def check(self):
        return verify(self.manifest, self.prepare(), self.index, self.rev, self.protocol, self.dataset)

    def test_pass_and_digest(self):
        self.assertEqual(self.check()["status"], "passed")
        with self.assertRaisesRegex(ValueError, "manifest digest"):
            verify(self.manifest, "0"*64, self.index, self.rev, self.protocol, self.dataset)
        with self.assertRaisesRegex(ValueError, "revision"):
            verify(self.manifest, digest(self.manifest), self.index, "2"*40, self.protocol, self.dataset)
        self.index.write_text(self.index.read_text()+"\n")
        with self.assertRaises(ValueError):
            verify(self.manifest, digest(self.manifest), self.index, self.rev, self.protocol, self.dataset)

    def test_protocol_and_dataset_mutation(self):
        expected = self.prepare()
        self.protocol.write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "protocol checksum"):
            verify(self.manifest, expected, self.index, self.rev, self.protocol, self.dataset)
        self.protocol.write_bytes(b"protocol")
        self.dataset.write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "dataset descriptor"):
            verify(self.manifest, expected, self.index, self.rev, self.protocol, self.dataset)

    def test_duplicate_record(self):
        self.rows[2]["record_sha256"] = self.rows[0]["record_sha256"]
        with self.assertRaisesRegex(ValueError, "duplicate record"):
            self.check()

    def test_duplicate_content(self):
        self.rows[2]["content_sha256"] = self.rows[0]["content_sha256"]
        with self.assertRaisesRegex(ValueError, "duplicate content"):
            self.check()

    def test_group_overlap(self):
        self.rows[1]["groups"]["family"] = self.rows[0]["groups"]["family"]
        with self.assertRaisesRegex(ValueError, "group overlap"):
            self.check()

    def test_time_overlap(self):
        self.rows[2]["timestamp_utc"] = self.rows[1]["timestamp_utc"]
        with self.assertRaisesRegex(ValueError, "chronological"):
            self.check()

    def test_missing_extent(self):
        self.rows.pop()
        with self.assertRaisesRegex(ValueError, "missing frozen"):
            self.check()


if __name__ == "__main__":
    unittest.main()
