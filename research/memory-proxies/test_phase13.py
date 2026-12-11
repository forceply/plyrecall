import unittest
import numpy as np
from phase13 import pre_state,post_state,emission,observed,replay,spacing
from phase11 import pack
class Tests(unittest.TestCase):
    def test_mass_and_monotonic(self):
        v=np.zeros(11);a=np.array([.4,.6])
        b=pre_state(a,v,2.,0);self.assertAlmostEqual(b.sum(),1);self.assertLess(b[1],a[1])
        c=pre_state(a,v,0.,1);self.assertGreater(c[1],a[1])
        self.assertAlmostEqual(post_state(c,v,0.,1,"separate").sum(),1)
    def test_observed_prefix_and_exact_first_probe(self):
        v=np.zeros(11);p=pack([("a",True,[(1,0.,0,0,True,False,True,False),(0,.1,1,0,False,True,True,False)]),("b",True,[(0,0.,0,0,True,False,True,False),(1,.2,1,0,False,True,True,False)])],True)
        r,t=replay(v,p,"separate",0.,np.zeros(2))
        f=next(x for x in r if x["slice"]=="final")
        self.assertAlmostEqual(f["generated"],f["teacher_forced"])
    def test_exposure_spacing_negative_control(self):
        self.assertTrue(all(x["delta"]<=1e-12 for x in spacing(np.zeros(11),0.)))
    def test_prefix_loss_ignores_suffix(self):
        v=np.zeros(11);p=pack([("a",True,[(1,0.,0,0,True,False,True,False),(0,.1,1,0,False,True,True,False)])],True)
        a=observed(v,p,"shared",0.,np.zeros(1),p["prefix"]);p["y"][0,1]=1
        self.assertEqual(a,observed(v,p,"shared",0.,np.zeros(1),p["prefix"]))
