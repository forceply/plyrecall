import unittest
from paired_clusters import compare


def row(c, u, g, a, b):
    return dict(cluster=c, unit=u, subgroup=g, baseline=a, candidate=b)


class Tests(unittest.TestCase):
    def test_unequal_cluster_sizes_and_subgroup(self):
        rows = [row("a", str(i), "early", 0, 1) for i in range(9)]
        rows += [row("b", "x", "late", 1, 0)]
        r = compare(rows, subgroups=["early", "late"], margin=.1)
        self.assertEqual(r["groups"]["overall"]["mean_effect"], 0)
        self.assertEqual(r["groups"]["overall"]["clusters"], 2)
        self.assertEqual(r["groups"]["overall"]["paired_rows"], 10)
        self.assertEqual(r["groups"]["early"]["status"], "insufficient-independent-clusters")
        self.assertEqual(r["multiplicity"], 3)
        self.assertFalse(r["groups"]["overall"]["interval_inside_margin"])

    def test_null_and_empty_subgroup(self):
        rows = [row(c, "x", "one", .25, .25) for c in ["a", "b", "c"]]
        r = compare(rows, subgroups=["one", "missing"], margin=.01)
        self.assertEqual(r["groups"]["one"]["interval"], [0, 0])
        self.assertTrue(r["groups"]["overall"]["interval_inside_margin"])
        self.assertEqual(r["groups"]["missing"]["clusters"], 0)

    def test_reject_duplicate_unknown_missing_and_nonfinite(self):
        r = row("a", "1", "one", 0, 1)
        for rows in ([r, r], [{**r, "subgroup": "unknown"}], [{**r, "candidate": None}],
                     [{**r, "baseline": float("nan")}], []):
            with self.assertRaises(ValueError):
                compare(rows, subgroups=["one"])
        with self.assertRaises(ValueError):
            compare([r], subgroups=["one"], other_comparisons=1000)


if __name__ == "__main__":
    unittest.main()
