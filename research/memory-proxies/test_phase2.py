import unittest
import numpy as np
import phase2

class Phase2Tests(unittest.TestCase):
    def test_scan(self):
        data=b"filename\tacq_time\neeg/a_task-VFFR_eeg.bdf\t2020-01-01T00:00:00Z\neeg/a_task-ltpFR_eeg.bdf\t2010-01-01T00:00:00Z\n"
        self.assertEqual(phase2.scan_start(data),1577836800)
    def test_parse(self):
        h="trial_type\tonset\titem_name\n"
        t=h+"FFR_START\t1\tn/a\nFFR_REC_WORD\t4\tW0\nFFR_REC_WORD\t6\tW0\nFFR_STOP\t601\tn/a\n"+"".join(f"WORD\t{700+i}\tW{i}\n" for i in range(576))
        words,ffr=phase2.parse_session(t.encode(),1000)
        self.assertEqual(len(words),576)
        self.assertEqual(ffr,(1001,{"W0":3.}))
        with self.assertRaises(ValueError): phase2.parse_session(t.replace("FFR_STOP\t601","FFR_STOP\t1000").encode(),1000)
    def test_forms(self):
        x=np.ones((2,1)); d=np.array([1.,2.]); w=np.array([0.])
        np.testing.assert_allclose(phase2.predict("hlr_form",x,d,w),[.5,.25])
        np.testing.assert_allclose(phase2.predict("power_form",x,d,w),[.5,1/3])
    def test_fit(self):
        x=np.ones((8,1)); d=np.ones(8); y=np.array([1,1,1,1,1,1,0,0])
        for model in ("hlr_form","power_form"):
            w=phase2.fit_model(model,x,d,y)
            self.assertAlmostEqual(float(phase2.predict(model,x,d,w).mean()),.75,places=4)
