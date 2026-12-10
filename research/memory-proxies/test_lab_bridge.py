import unittest
import subprocess
import json
import sys
from pathlib import Path
from lab_bridge import Bridge,FAMILIES
def req(op,p,i=1):
    return {"schema_version":1,"request_id":i,"operation":op,"payload":p}
class BridgeTests(unittest.TestCase):
    def test_pure_and_observed(self):
        for f in FAMILIES:
            b=Bridge(f); b.handle(req("reset",{"items":2})); p=req("predict",{"item":0,"now":10})
            old=b.handle(p)
            self.assertEqual(b.model.time,0.)
            self.assertEqual(b.handle(p),old)
            b.handle(req("observe",{"item":0,"now":12,"recalled":True}))
            self.assertEqual(b.model.items[0].attempts,1)
            self.assertEqual(b.model.time,12)
            self.assertEqual(b.model.study_seconds,0.)
            self.assertEqual(b.handle(req("predict",{"item":0,"now":100})),b.handle(req("predict",{"item":0,"now":100})))
            self.assertEqual(b.model.time,12)
    def test_invalid(self):
        b=Bridge("dual_trace"); b.handle(req("reset",{"items":2}))
        for p in ({"item":2,"now":1,"recalled":True},{"item":0,"now":1,"recalled":1},{"item":0,"now":-1,"recalled":False}):
            with self.assertRaises(ValueError): b.handle(req("observe",p))
        self.assertFalse(b.model.items)
        b.handle(req("observe",{"item":0,"now":12,"recalled":False}))
        with self.assertRaises(ValueError): b.handle(req("observe",{"item":0,"now":11,"recalled":False}))
        self.assertEqual(b.model.items[0].attempts,1)
    def test_host_outcome(self):
        for f in ("half_life_growth","dual_trace"):
            a,b=Bridge(f),Bridge(f)
            for x in (a,b): x.handle(req("reset",{"items":1}))
            a.handle(req("observe",{"item":0,"now":12,"recalled":True}))
            b.handle(req("observe",{"item":0,"now":12,"recalled":False}))
            p=req("predict",{"item":0,"now":3612})
            self.assertGreater(a.handle(p)["payload"],b.handle(p)["payload"])
    def test_wire(self):
        script=Path(__file__).with_name("lab_bridge.py")
        messages=[req("reset",{"items":1},1),req("predict",{"item":0,"now":0},2),req("observe",{"item":0,"now":4,"recalled":True},3),req("predict",{"item":0,"now":8},4)]
        for f in FAMILIES:
            r=subprocess.run([sys.executable,str(script),f],input="".join(json.dumps(m)+"\n" for m in messages),text=True,capture_output=True,check=True)
            out=[json.loads(x) for x in r.stdout.splitlines()]
            self.assertEqual([x["request_id"] for x in out],[1,2,3,4])
            self.assertIsNone(out[2]["payload"])
            self.assertTrue(0<=out[3]["payload"]<=1_000_000)
