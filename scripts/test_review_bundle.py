import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from verify_review_bundle import verify_bundle
from check_evaluation_split import digest


class Tests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root=Path(self.tmp.name)
        self.rev="1"*40
        def write(name, text):
            path=self.root/name
            path.write_text(text)
            return {"path":name,"sha256":digest(path)}
        self.write=write
        def h(s):
            return hashlib.sha256(s.encode()).hexdigest()
        rights=write("rights.txt","invented public synthetic fixture")
        def licensed(name,text):
            return {"artifact":write(name,text),"rights":rights,"license":"synthetic","permission":"synthetic-fixture-only"}
        data=licensed("data.txt","invented observations")
        desc=write("data.json",json.dumps(dict(schema_version=1,position_identity="not-applicable",files=[data])))
        proto=write("protocol.txt","fixed synthetic test")
        idx=write("index.jsonl","".join(json.dumps(dict(record_sha256=h("r"+s),content_sha256=h("c"+s),split=s,
               timestamp_utc=i,groups={"player":h("p"+s)}))+"\n" for i,s in enumerate(("train","development","holdout"))))
        config=licensed("candidate.cfg","synthetic config")
        code=licensed("candidate.py","pass")
        split=write("split.json",json.dumps(dict(schema_version=1,evaluation_id="synthetic",protocol_version="v1",evaluator_revision=self.rev,
                protocol_sha256=proto["sha256"],dataset=dict(id="fixture",version="v1",sha256=desc["sha256"]),
                candidates=[dict(id="a",algorithm_version="v1",model_version="v1",config_sha256=config["artifact"]["sha256"],weights_sha256=None)],
                split_index_sha256=idx["sha256"],counts=dict(train=1,development=1,holdout=1),disjoint_groups=["player"],chronological=True)))
        self.m=dict(schema_version=1,scope="synthetic",split_manifest=split,split_index=idx,protocol=proto,dataset_descriptor=desc,
            review_receipt=write("receipt","synthetic no approval"),analysis_plan=write("plan","synthetic"),candidates=[dict(id="a",code=code,config=config,weights=None,training_cutoff_utc=None)])

    def check(self):
        path=self.root/"manifest.json"
        path.write_text(json.dumps(self.m))
        return verify_bundle(self.root,path,digest(path),self.rev)

    def test_pass(self):
        self.assertEqual(self.check()["status"],"passed")

    def test_tampered_dataset(self):
        (self.root/"data.txt").write_text("changed")
        with self.assertRaisesRegex(ValueError,"checksum"):
            self.check()

    def test_rights_and_candidate_config(self):
        self.m["candidates"][0]["code"]["permission"]="unknown"
        with self.assertRaisesRegex(ValueError,"rights"):
            self.check()
        self.m["candidates"][0]["code"]["permission"]="synthetic-fixture-only"
        self.m["candidates"][0]["config"]["artifact"]=self.write("changed.cfg","changed")
        with self.assertRaisesRegex(ValueError,"config"):
            self.check()

    def test_path_escape_and_no_fake_confirmatory(self):
        self.m["review_receipt"]["path"]="../outside"
        with self.assertRaisesRegex(ValueError,"escapes"):
            self.check()
        self.m["review_receipt"]=self.write("receipt","synthetic")
        self.m["scope"]="confirmatory"
        with self.assertRaisesRegex(ValueError,"rights"):
            self.check()

if __name__=="__main__":
    unittest.main()
