import unittest
import numpy as np
import torch
from phase9 import Net,history,bias_fit,summarize,CATS
class Tests(unittest.TestCase):
    def test_step_matches_batched_readout(self):
        for family in ("gru","lstm"):
            for phase in (False,True):
                torch.manual_seed(1);m=Net(family,phase);e=torch.randn(3,5,2);c=torch.randn(3,5,4 if phase else 2)
                h=None;out=[]
                for i in range(5):
                    out.append(m.step_score(c[:,i],h));h=m.update(e[:,i],h)
                torch.testing.assert_close(torch.stack(out,1),m(e,c))
    def test_history_no_feedback(self):
        h=history(np.array([0,2]),np.array([0.,1.]),np.array([0,1]),np.array([-1,0]),np.array([0,0]))
        self.assertEqual(h.shape,(2,7));self.assertEqual(h[0].sum(),0.)
    def test_personalization_ignores_masked_outcomes(self):
        z=np.zeros((2,4));y=np.array([[1.,1.,0.,0.],[0.,0.,1.,1.]]);mask=np.array([[1,1,0,0],[1,1,0,0]],bool);u=np.array(["a","b"])
        a=bias_fit(z,y,mask,u);y[:,2:]=1-y[:,2:];np.testing.assert_allclose(a,bias_fit(z,y,mask,u))
    def test_decomposition(self):
        shape=(3,len(CATS));n=np.full(shape,10.);h=n*.8;t=n*.7;f=n*.6
        a=summarize(h,n,t,n,f,n)
        for r in a:self.assertAlmostEqual(r["residual"],r["teacher_minus_human"]+r["generated_minus_teacher"])
