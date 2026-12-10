import unittest
from adapter import Adapter
def request(op,p):
    return {"schema_version":1,"request_id":"test","operation":op,"payload":p}
class AdapterTests(unittest.TestCase):
    def reset(self,a): return a.handle(request("reset",{"family":"dual_trace"}))
    def observe(self,a): return a.handle(request("observe",{"item_id":"a","now_seconds":0,"event_kind":"retrieve","uniform":.02}))
    def test_determinism(self):
        a,b=Adapter(),Adapter()
        self.assertEqual(self.reset(a),self.reset(b))
        self.assertEqual(self.observe(a),self.observe(b))
    def test_probe_pure(self):
        a=Adapter(); self.reset(a); self.observe(a); before=a.learner.time
        p=request("probe",{"item_id":"a","now_seconds":86400})
        self.assertEqual(a.handle(p),a.handle(p)); self.assertEqual(a.learner.time,before)
    def test_reject_without_mutation(self):
        a=Adapter(); self.reset(a)
        for payload in ({"item_id":"a","now_seconds":0,"event_kind":"retrieve"},{"item_id":"a","now_seconds":0,"event_kind":"retrieve","uniform":1.2},{"item_id":"a","now_seconds":0,"event_kind":"expose","uniform":.5}):
            with self.assertRaises(ValueError): a.handle(request("observe",payload))
            self.assertEqual(a.learner.study_seconds,0)
        self.observe(a)
        with self.assertRaises(ValueError): a.handle(request("predict",{"item_id":"a","now_seconds":0}))
    def test_reset(self):
        a=Adapter(); original=self.reset(a); self.observe(a)
        self.assertEqual(self.reset(a),original); self.assertFalse(a.learner.items)
