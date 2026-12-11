import unittest
import numpy as np
from phase11 import probabilities,posterior_update,PRIOR,pack,Model,feat,replay
class Tests(unittest.TestCase):
    def test_posterior(self):
        p,_=probabilities(np.array([0.]),1.,0.,0.);w=PRIOR[None,:]
        a=posterior_update(w,p,np.array([1]),np.array([True]))
        b=posterior_update(w,p,np.array([0]),np.array([True]))
        self.assertAlmostEqual(float(a.sum()),1.);self.assertGreater(float((a*p).sum()),float((b*p).sum()))
        np.testing.assert_equal(w,posterior_update(w,p,np.array([1]),np.array([False])))
    def test_bounds(self):
        p,_=probabilities(np.array([-100.,100.]),2.,1/6,.1)
        self.assertTrue(np.all(p>=1/6));self.assertTrue(np.all(p<=.9+1e-12))
    def test_fit_ignores_held_suffix(self):
        groups=[(str(i),i==3,[(int((i+j)%3!=0),.1,j,0,j<2,j==3,True,False) for j in range(4)]) for i in range(4)]
        p=pack(groups,True);a=Model(p,True,True,False,"recognition")
        b=a.biases(p);p["y"][3,2:]=1-p["y"][3,2:]
        c=Model(p,True,True,False,"recognition")
        np.testing.assert_allclose(a.b,c.b);np.testing.assert_allclose(b,c.biases(p))
    def test_variable_length_replay(self):
        groups=[(str(i),i>=3,[(int((i+j)%3!=0),.1,j,0,j<1,j==m-1,True,False) for j in range(m)]) for i,m in enumerate([3,4,5,3,5])]
        p=pack(groups,True);a=Model(p,True,False,False,"recognition")
        out,scores,_=replay(a,p,np.zeros(2),"recognition")
        self.assertTrue(all(np.isfinite(x["generated"]) for x in out if "generated" in x))
        self.assertTrue(np.isfinite(scores["final"]["metrics"]["log_loss"]))
