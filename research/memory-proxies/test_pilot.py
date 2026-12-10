import unittest
import numpy as np
import pilot

class PilotTests(unittest.TestCase):
    def test_parser(self):
        header="subject\tsession\tlist\ttrial_type\tonset\titem_name\n"
        events=[("WORD",1,"A"),("WORD",3,"A"),("WORD",4,"B"),("REC_START",5,"n/a"),("REC_WORD",6,"A"),("REC_WORD",7,"A"),("REC_WORD",8,"X"),("REC_END",10,"n/a")]
        rows,c=pilot.parse((header+"".join(f"u\t0\t1\t{e}\t{t}\t{w}\n" for e,t,w in events)).encode())
        self.assertEqual([(r[3],r[4],r[5],r[6]) for r in rows],[("A",(2.,4.),1,1.),("B",(1.,),0,None)])
        self.assertEqual(c["intrusion_distinct_words"],1)
        rows,c=pilot.parse((header+"".join(f"u\t0\t1\t{e}\t{t}\t{w}\n" for e,t,w in events[:-1])).encode())
        self.assertEqual(rows,[])
        self.assertEqual(c["invalid_lists"],1)
    def test_scores(self):
        self.assertAlmostEqual(pilot.auc(np.array([0,1]),np.array([.5,.5])),.5)
        self.assertAlmostEqual(pilot.auc(np.array([0,1]),np.array([.1,.9])),1.)
        self.assertAlmostEqual(pilot.metrics(np.array([0,1]),np.array([.5,.5]))["brier"],.25)
    def test_fit(self):
        x=np.array([[1.,-1],[1.,-1],[1.,1],[1.,1]])
        w=pilot.fit(x,np.array([0,0,1,1]))
        self.assertGreater(w[1],0)
        self.assertTrue(np.isfinite(w).all())
    def test_crossed_holdout(self):
        rows=[(f"u{u}","0",n,f"w{i}",(1.,),0,None) for u in range(20) for i in range(20) for n in (1,15)]
        train,test=pilot.masks(rows,"crossed")
        self.assertFalse((train&test).any())
        self.assertTrue(train.any() and test.any())
        for col in (0,3):
            self.assertFalse({r[col] for r,m in zip(rows,train) if m}&{r[col] for r,m in zip(rows,test) if m})
    def test_decay_and_extrapolation(self):
        self.assertGreater(pilot.feature([10],"power_trace")[1],pilot.feature([60],"power_trace")[1])
        self.assertTrue(np.isfinite(pilot.feature([86400],"exp_trace")).all())
        self.assertEqual(pilot.scenario("null",np.array([0.]))["forgetting_delta_60_minus_10"],0.)

if __name__=="__main__":
    unittest.main()
