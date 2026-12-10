import unittest
import numpy as np
import phase6
class ReplayTests(unittest.TestCase):
    def test_bins_integral_after_simulated_feedback(self):
        c,g,l=phase6.bins(np.array([0,1,5]),np.array([0.,.5,5.]),np.array([-1.,0.,1.]))
        np.testing.assert_array_equal(c,[0,1,3])
        np.testing.assert_array_equal(g,[0,2,4])
        np.testing.assert_array_equal(l,[0,1,2])
        self.assertTrue(np.issubdtype(l.dtype,np.integer))
    def test_probability_fit(self):
        rows=[]
        for j in range(40):
            n=j%4; y=int(j%3!=0); last=-1 if n==0 else j%2
            rows.append({"y":y,"n":n,"delta":.1,"last":last,"hist":[np.log1p(n),np.log1p(2.4),np.log1p(n),0.,float(last==1),float(last==0),np.log1p(n)]})
        p,_=phase6.fit_models(rows,np.ones(len(rows),dtype=bool))
        for name in ("logistic","grid","null","reverse"):
            q=p(name,np.array([2,3]),.1,np.array([1.,2.]),np.array([1.,0.]),np.array([1.,0.]))
            self.assertTrue(np.all((q>=0)&(q<=1)))
