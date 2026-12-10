"""Independent permutation oracle: explicit set union, no Rust solver code."""
import itertools
import json
import random
import subprocess
import sys
import tempfile
from pathlib import Path


def reference(x):
    candidates = set()
    for length in range(len(x["actions"]) + 1):
        for order in itertools.permutations(range(len(x["actions"])), length):
            credit = {j for j in range(64) if x["initial_credit"] >> j & 1}
            elapsed = 0
            for idx in order:
                a = x["actions"][idx]
                req = {j for j in range(64) if a["prerequisites"] >> j & 1}
                if not req <= credit:
                    break
                elapsed += a["cost"]
                if elapsed > x["budget"] or a["deadline"] is not None and elapsed > a["deadline"]:
                    break
                credit |= {j for j in range(64) if a["credit"] >> j & 1}
            else:
                vals = [0] * len(x["goals"][0]["value"])
                for g in x["goals"]:
                    if {j for j in range(64) if g["requires"] >> j & 1} <= credit:
                        vals = [a+b for a,b in zip(vals,g["value"])]
                candidates.add((elapsed,tuple(vals)))
    return {a for a in candidates if not any(b != a and b[0] <= a[0] and all(y >= x for x,y in zip(a[1],b[1])) for b in candidates)}


def main():
    rng = random.Random(42179)
    for i in range(32):
        x = {"budget":rng.randint(3,9),"initial_credit":rng.randrange(4),
             "actions":[{"cost":rng.randint(1,4),"prerequisites":rng.randrange(8),
                         "credit":1<<rng.randrange(5),"deadline":rng.choice([None,3,5,8])}
                        for _ in range(5)],
             "goals":[{"requires":rng.randrange(1,32),"value":[rng.randrange(5),rng.randrange(5)]} for _ in range(4)]}
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"instance.json"
            p.write_text(json.dumps(x),encoding="utf-8")
            r=json.loads(subprocess.check_output([sys.argv[1],"oracle",str(p)],text=True))
        got={(o["cost"],tuple(o["value"])) for o in r["outcomes"]}
        assert got==reference(x),(i,x,got,reference(x))
    print("32 independently enumerated exact oracle fixtures passed")


if __name__ == "__main__":
    main()
