import unittest
from learners import Learner, Params, DAY
class LearnerTests(unittest.TestCase):
    def test_clock_and_cost(self):
        l=Learner("dual_trace"); l.review("a","expose")
        self.assertEqual(l.study_seconds,3.)
        self.assertEqual(l.time,3.)
        l.advance(DAY)
        self.assertEqual(l.study_seconds,3.)
        with self.assertRaises(ValueError): l.advance(0.)
    def test_retrieval_outcome(self):
        for family in ("half_life_growth","dual_trace"):
            l=Learner(family); a=l.review("a","retrieve",uniform=0.)
            self.assertTrue(a["success"])
            b=l.review("b","retrieve",uniform=.9999)
            self.assertFalse(b["success"])
            self.assertGreater(b["duration_seconds"],a["duration_seconds"])
            self.assertGreater(l.predict("a"),l.predict("b")) if family=="dual_trace" else self.assertGreater(l.item("a").half_life,l.item("b").half_life)
    def test_monotonic_and_controls(self):
        for family in ("half_life_growth","dual_trace","null","reverse"):
            l=Learner(family); l.review("a","expose"); early=l.predict("a"); l.advance(DAY); late=l.predict("a")
            if family=="null": self.assertEqual(early,late)
            elif family=="reverse": self.assertLess(early,late)
            else: self.assertGreater(early,late)
    def test_assumptions(self):
        l=Learner("dual_trace",Params(transfer=.5,interference=.5,fatigue=.5))
        l.review("b","expose")
        self.assertGreater(l.predict("a",related=("b",)),l.predict("a"))
        self.assertLess(l.predict("a",distractors=1),l.predict("a"))
