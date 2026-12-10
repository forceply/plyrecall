import unittest
import torch
from phase8 import Memory
class RecurrentTests(unittest.TestCase):
    def test_causality(self):
        for name in ("gru","lstm"):
            torch.manual_seed(42)
            m=Memory(name);e=torch.randn(2,6,2);c=torch.randn(2,6,2)
            a=m(e,c);b=e.clone();b[:,3:,:]+=10
            torch.testing.assert_close(a[:,:4],m(b,c)[:,:4])
    def test_padding(self):
        for name in ("gru","lstm"):
            torch.manual_seed(42)
            m=Memory(name);e=torch.randn(2,4,2);c=torch.randn(2,4,2)
            a=m(e,c);b=m(torch.cat([e,torch.zeros(2,3,2)],1),torch.cat([c,torch.zeros(2,3,2)],1))
            torch.testing.assert_close(a,b[:,:4])
