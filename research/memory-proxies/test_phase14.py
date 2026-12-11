import unittest
import numpy as np
from phase14 import latent,features
class Tests(unittest.TestCase):
    def test_constant_gain_massed_dominates(self):
        a={"gap":np.array([0.,2.,2.,2.]),"back":np.ones(4)}
        b={"gap":np.array([0.,72.,72.,72.]),"back":np.ones(4)}
        v=np.array([-1.,0.,-3.,0.]);p=latent(v,[a,b],False)
        self.assertGreaterEqual(p[0],p[1])
        self.assertTrue(np.all(latent(v,[a,b],False,9)<=p))
    def test_spacing_gain_can_reverse(self):
        a={"gap":np.array([0.,2.,2.,2.]),"back":np.ones(4)}
        b={"gap":np.array([0.,72.,72.,72.]),"back":np.ones(4)}
        p=latent(np.array([-3.,0.,-3.,1.]),[a,b],True)
        self.assertGreater(p[1],p[0])
