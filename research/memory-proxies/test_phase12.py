import unittest
import numpy as np
from phase12 import Distribution,fit,get,score
class Tests(unittest.TestCase):
    def test_weighted_crps_matches_bruteforce(self):
        x=np.array([1.,2.,9.]);w=np.array([.1,.5,.4]);d=Distribution(x,w)
        for y in (0.,1.,3.,9.,15.):
            want=np.sum(w*np.abs(x-y))-.5*np.sum(w[:,None]*w[None,:]*np.abs(x[:,None]-x[None,:]))
            self.assertAlmostEqual(float(d.crps(y)),float(want))
    def test_degenerate_distribution(self):
        d=Distribution([3.]);self.assertEqual(d.quantile(.9),3);self.assertAlmostEqual(float(d.crps(7)),4)
    def test_prefix_personalization_ignores_suffix(self):
        train=[("train",2.,True,False,"typing",1,1,.1,1,False)]
        d=fit(train,False)
        held=[("held",4.,True,False,"typing",1,1,.1,1,True),("held",3.,False,False,"typing",1,1,.1,1,True)]
        p=score(held,d,False,True)[0][2];held[1]=("held",100.,False,False,"typing",1,1,.1,1,True)
        np.testing.assert_allclose(p,score(held,d,False,True)[0][2])
