import unittest
import numpy as np
import phase4
class UpdatingTests(unittest.TestCase):
    def test_category(self):
        e={"response_type":"target","response":"face","cate_c":"face","cate_b":"object","cate_o":"scene","trial_type":"remember","response_time":".4","onset":"1."}
        self.assertEqual(phase4.event(e),(0,.4,1.))
        e["response"]="object"
        with self.assertRaises(ValueError): phase4.event(e)
    def test_families(self):
        rows=[{"arm":"retprac","practice":[0,1,0],"final":0}]*20+[{"arm":"restudy","practice":[0,0,0],"final":1}]*20
        for f in phase4.FAMILIES:
            m=phase4.fit_family(rows,f); a,b=phase4.marginal(m)
            self.assertAlmostEqual(a.sum(),1.)
            self.assertAlmostEqual(b.sum(),1.)
            if f=="context_blind": np.testing.assert_allclose(a,b)
            if f=="reversed": self.assertLess(a[0],b[0])
            if f in ("markov","exchangeable"): self.assertGreater(a[0],b[0])
    def test_restudy_not_recall(self):
        a={"arm":"restudy","practice":[0,0,0]}; b={"arm":"restudy","practice":[1,2,3]}
        for m in ("active_history","combined"): self.assertEqual(phase4.feature(a,m),phase4.feature(b,m))
    def test_smoothing(self):
        np.testing.assert_allclose(phase4.probs([]),[.25]*4)
