"""Strict full-grid validation; per-cell means and paired descriptive intervals."""
import collections
import json
import math
import pathlib
import statistics
import sys

manifest = json.loads(pathlib.Path("research/adaptive/manifest-v1.json").read_text())
policies = manifest["policies"]
rows = collections.defaultdict(dict)
static = {}
seeds = set()
for path in sys.argv[1:]:
    for line in pathlib.Path(path).read_text().splitlines():
        r = json.loads(line)
        if r["kind"] == "static":
            key = (r["budget"], r["lookahead"])
            assert key not in static and r["actual"] <= r["optimum"] and r["cost"] <= r["budget"]
            static[key] = r
            continue
        assert r["kind"] == "dynamic"
        assert r["family"] in policies
        assert 0 <= r["cell"] < manifest["cells"] and 0 <= r["rep"] < manifest["seeds_per_cell"]
        assert r["allocated"] == r["spent"] + r["unused"]
        assert r["elapsed"] == r["spent"] + r["wait"] + r["interruption"] <= r["horizon"]
        assert 0 <= r["weighted_complete"] <= r["weight_total"]
        assert 0 <= r["recalled"] <= r["credits"]
        key = (r["cell"], r["rep"])
        assert r["family"] not in rows[key]
        rows[key][r["family"]] = r
assert len(rows) == manifest["cells"] * manifest["seeds_per_cell"]
assert len(static) == 48
def score(r):
    return r["weighted_complete"] / r["weight_total"]
for key, group in rows.items():
    assert set(group) == set(policies)
    assert len({r["seed"] for r in group.values()}) == 1
    seed = next(iter(group.values()))["seed"]
    assert seed not in seeds
    seeds.add(seed)
    for field in ("memory", "transfer", "shape", "profile", "allocated", "horizon", "weight_total", "credits"):
        assert len({r[field] for r in group.values()}) == 1
    if next(iter(group.values()))["memory"] == 3:
        # Null learner has same final p and paired probe regardless of policy.
        assert len({score(r) for r in group.values()}) == 1
        assert len({r["recalled"] for r in group.values()}) == 1
matrix = []
for cell in range(manifest["cells"]):
    groups = [rows[cell, rep] for rep in range(manifest["seeds_per_cell"])]
    ref = groups[0][policies[0]]
    means = {p: statistics.mean(score(g[p]) for g in groups) for p in policies}
    best = max(means.values())
    for p in policies:
        rs = [g[p] for g in groups]
        diffs = [score(g[p])-score(g["h-opponent-v1"]) for g in groups]
        m = statistics.mean(diffs)
        se = statistics.stdev(diffs)/math.sqrt(len(diffs))
        matrix.append({"cell":cell, **{f:ref[f] for f in ("memory","transfer","shape","profile","horizon","experienced","expensive","interrupted","shift")},
                       "policy":p,"mean":means[p],"regret":best-means[p],
                       "delta_vs_opponent":m,"nominal_normal_95":[m-1.96*se,m+1.96*se],
                       "recall":statistics.mean(r["recalled"]/r["credits"] for r in rs),
                       "coverage":statistics.mean(r["complete_goals"]/r["goals"] for r in rs),
                       **{f:statistics.mean(r[f] for r in rs) for f in ("allocated","spent","unused","wait","interruption","runtime_ns","reviews")}})
summary={}
for p in policies:
    a=[r for r in matrix if r["policy"]==p]
    summary[p]={"mean":statistics.mean(r["mean"] for r in a),"mean_regret":statistics.mean(r["regret"] for r in a),
                "worst_cell_regret":max(r["regret"] for r in a),
                "negative_cells_vs_opponent":sum(r["delta_vs_opponent"] < -1e-12 for r in a),
                "positive_cells_vs_opponent":sum(r["delta_vs_opponent"] > 1e-12 for r in a),
                "mean_runtime_ns":statistics.mean(r["runtime_ns"] for r in a),
                "mean_unused":statistics.mean(r["unused"] for r in a),
                "subgroups":{f:{str(x):statistics.mean(r["mean"] for r in a if r[f]==x) for x in sorted({r[f] for r in a})} for f in ("memory","transfer","shape","profile")}}
result={"scope":"descriptive public exploratory; no multiplicity correction or human claim",
        "rows":len(rows)*len(policies),"null_pairs":sum(next(iter(g.values()))["memory"]==3 for g in rows.values()),
        "matrix":matrix,"summary":summary,"static":list(static.values())}
print(json.dumps(result,sort_keys=True,indent=2))
