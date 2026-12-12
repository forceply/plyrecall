"""Independent arithmetic, artifact integrity, and exact-oracle tests; no participant exports."""
import hashlib, itertools, json, math, pathlib, random, subprocess, sys, tempfile
from collections import defaultdict
from statistics import fmean
P = pathlib.Path(__file__).resolve().parent
SHAS = json.loads((P / "checkpoints.json").read_text())
def git(agent, path):
    return subprocess.check_output(["git", "show", SHAS[agent]+":"+path])
def read(agent,path):
    return json.loads(git(agent,path))
def checksums(agent, manifest):
    count=0
    for line in git(agent,manifest).decode().splitlines():
        expected,name=line.split(maxsplit=1)
        path=str(pathlib.PurePosixPath(manifest).parent / name.strip())
        assert hashlib.sha256(git(agent,path)).hexdigest()==expected, path
        count+=1
    return count
def independent_frontier(case):
    # State-space dynamic enumeration using frozensets, not the implementation's ordered recursion.
    actions=case["actions"]; goals=case["goals"]
    def bits(n): return frozenset(i for i in range(64) if n & (1<<i))
    states={(frozenset(), bits(case["initial_credit"]),0)}
    all_states=set(states)
    while states:
        nxt=set()
        for used,credit,cost in states:
            for i,a in enumerate(actions):
                end=cost+a["cost"]
                if i not in used and bits(a["prerequisites"])<=credit and end<=case["budget"] and (a["deadline"] is None or end<=a["deadline"]):
                    nxt.add((used|{i},credit|bits(a["credit"]),end))
        states=nxt-all_states; all_states.update(states)
    points=set()
    for _,credit,cost in all_states:
        values=tuple(sum(g["value"][j] for g in goals if bits(g["requires"])<=credit) for j in range(len(goals[0]["value"])))
        points.add((cost,values))
    return {p for p in points if not any(q!=p and q[0]<=p[0] and all(a>=b for a,b in zip(q[1],p[1])) for q in points)}
def oracle(binary):
    rng=random.Random(20261212)
    cases=[]
    for _ in range(96):
        cases.append(dict(budget=rng.randrange(1,15),initial_credit=rng.randrange(8),
            actions=[dict(cost=rng.randrange(1,7),prerequisites=rng.randrange(16),credit=rng.randrange(16),deadline=rng.choice([None,2,5,9,14])) for i in range(rng.randrange(1,8))],
            goals=[dict(requires=rng.randrange(16),value=[rng.randrange(10),rng.randrange(10)]) for i in range(5)]))
    # Duplicate credit, complementary goals and order-sensitive deadline.
    cases.append(dict(budget=3,initial_credit=0,actions=[dict(cost=2,prerequisites=0,credit=1,deadline=None),dict(cost=1,prerequisites=0,credit=2,deadline=1),dict(cost=1,prerequisites=0,credit=2,deadline=None)],goals=[dict(requires=3,value=[8,2]),dict(requires=2,value=[1,0])]))
    with tempfile.TemporaryDirectory() as d:
        p=pathlib.Path(d)/"instance.json"
        for c in cases:
            p.write_text(json.dumps(c))
            result=json.loads(subprocess.check_output([binary,"oracle",str(p)]))
            got={(r["cost"],tuple(r["value"])) for r in result["outcomes"]}
            assert got==independent_frontier(c), (c,got)
            for r in result["outcomes"]:
                assert len(r["order"])==len(set(r["order"]))
                credit=c["initial_credit"]; cost=0
                for i in r["order"]:
                    a=c["actions"][i]; assert credit&a["prerequisites"]==a["prerequisites"]
                    cost+=a["cost"]; assert cost<=c["budget"] and (a["deadline"] is None or cost<=a["deadline"])
                    credit|=a["credit"]
                assert cost==r["cost"] and credit==r["credit"]
                assert r["value"]==[sum(g["value"][j] for g in c["goals"] if credit&g["requires"]==g["requires"]) for j in range(len(c["goals"][0]["value"]))]
    return len(cases)
def main():
    count={"A":checksums("A","research/source-audit/evidence/run-48721078239/SHA256SUMS"),"B":sum(checksums("B","research/memory-proxies/evidence/"+p+"/SHA256SUMS") for p in ["phase10","phase11","phase12","phase13","phase14"]),"C":checksums("C","research/chess-proxies/evidence-SHA256SUMS")}
    b=read("B","research/memory-proxies/evidence/phase14/measured-spacing.json")
    c=b["experiment2"]["timing"]
    relative=c["spaced"]["card_seconds_mean_per_learner"]/c["massed"]["card_seconds_mean_per_learner"]-1
    assert abs(relative-.2909)<.0001
    x=next(x for x in b["results"] if x["model"]=="latent_spacing_gain_7d")["spacing_contrast"]
    assert abs(x["observed"]-.222713)<.00001 and abs(x["predicted"]-.1823)<.0001
    assert abs(x["residual"]-(x["predicted"]-x["observed"]))<1e-12
    assert x["residual_ci95"][0]<-.05
    rows=[json.loads(l) for l in git("C","research/chess-proxies/evidence/disjoint-rows.jsonl").splitlines()]
    assert len(rows)==6753
    assert len({(r["game"],r["ply"]) for r in rows})==len(rows)
    metrics={m:{k:fmean(r["metrics"][m][k] for r in rows) for k in ["nll","brier","top1","top5"]} for m in rows[0]["metrics"]}
    assert abs(metrics["full"]["nll"]-3.20368)<.00001
    assert abs(metrics["maia3"]["nll"]-1.40447)<.00001
    # A valid predictor at every logged action can disagree arbitrarily on an unseen action.
    worlds=[{"logged":.8,"unlogged":p} for p in [.1,.95]]
    assert worlds[0]["logged"]==worlds[1]["logged"] and worlds[0]["unlogged"]<.8<worlds[1]["unlogged"]
    output=dict(checksum_entries=count,phase14_relative_card_time=relative,phase14_spacing=x,disjoint_metrics=metrics,exact_oracle_cases=oracle(sys.argv[1]),scope="aggregate reanalysis and synthetic C0 only")
    print(json.dumps(output,indent=2,allow_nan=False))
if __name__=="__main__": main()

