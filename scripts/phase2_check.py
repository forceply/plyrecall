"""Public engineering fixture verification; not independent scientific admission."""
import argparse, hashlib, json, pathlib, statistics, random, sys
from collections import defaultdict
def digest(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def check(manifest, directory):
    m=json.loads(manifest.read_text()); profiles={p["id"]:p for p in m["profiles"]}
    assert len(profiles)==len(m["profiles"])
    rows=[json.loads(l) for l in (directory/"canonical.jsonl").read_text().splitlines()]
    timing=[json.loads(l) for l in (directory/"timing.jsonl").read_text().splitlines()]
    expected={(p["id"],s,policy) for p in profiles.values() for s in range(p["seed_start"],p["seed_start"]+p["count"]) for policy in ("fixture-first","fixture-cycle")}
    key=lambda r:(r["profile"],r["seed"],r["policy"])
    assert len(rows)==len(expected) and {key(r) for r in rows}==expected
    assert len(timing)==len(expected) and {key(r) for r in timing}==expected
    outcomes=defaultdict(dict)
    for r in rows:
        assert r["status"]=="ok",r
        p=profiles[r["profile"]]; costs=r["cost"]
        window=p.get("study_window_end",p["horizon"])
        assert r["study_window_end"]==window
        assert r["stop_reason"] in ("PolicyStop","AllocationExhausted","StudyWindowEnded")
        assert r["finished_at"]<=window and r["idle_after_study"]==window-r["finished_at"]
        if r["stop_reason"]=="AllocationExhausted": assert r["unused"]==0
        if r["stop_reason"]=="StudyWindowEnded": assert r["finished_at"]==window
        assert [a["horizon"] for a in r["secondary_assessments"]]==p.get("secondary_horizons",[])
        assert all(len(a["recall"])==p["size"] and all(type(x) is bool for x in a["recall"]) for a in r["secondary_assessments"])
        assert r["allocated"]==p["budget"] and r["horizon"]==p["horizon"]
        assert sum(costs)+r["unused"]==r["allocated"] and r["unused"]>=0
        assert sum(costs)+r["waited"]+r["interrupted"]==r["finished_at"]<=r["horizon"]
        assert len(r["final_recall"])==p["size"] and all(type(x) is bool for x in r["final_recall"])
        prev=0; sums=[0]*5
        for o in r["observations"]:
            assert o["start"]>=prev and o["end"]-o["start"]==sum(o["cost"])>0
            assert 2<=o["cost"][0]<=(4 if p["variable"] else 2) and o["cost"][1:]==[1,1,1,1]
            if p["sessions"]:
                for a,b in [(window//4,window//4+3),(window//2,window//2+5)]:
                    assert o["end"]<=a or o["start"]>=b
            ids=[x[0] for x in o["answers"]]; assert len(ids)==len(set(ids)) and all(0<=x<p["size"] for x in ids)
            for k,answer in o["answers"]:
                assert (answer is None) == (p["exposure"] and o["action"]%2==1)
            sums=[a+b for a,b in zip(sums,o["cost"])];prev=o["end"]
        assert sums==costs
        # Independently reconstruct expected path credit and score.
        if p["topology"]=="independent": goals=[[i] for i in range(p["size"])]
        elif p["topology"]=="linear": goals=[list(range(i+1)) for i in range(p["size"])]
        else: goals=[[0,i] for i in range(1,p["size"])]
        required=sorted({i for g in goals for i in g})
        assert r["required_knowledge"]==required and r["required_recalled"]==sum(r["final_recall"][i] for i in required)
        assert r["goal_sizes"]==list(map(len,goals))
        assert r["goal_recalled"]==[sum(r["final_recall"][i] for i in g) for g in goals]
        n=len(goals); weights=[1 if p["reach"]==0 else n-i if p["reach"]==1 else i+1 for i in range(n)]
        assert r["weights"]==weights and 0<=r["route"]<n
        # Independent implementation of corrected RNG and probe for null.
        import struct
        def draw(domain,item,attempt):
            return int.from_bytes(hashlib.sha256(b"plyrecall-rng-v3\0"+struct.pack("<QQII",r["seed"],domain,item,attempt)).digest()[:8],"little")
        x=draw(24,0,0)*sum(weights)>>64; expected_route=0
        for w in weights:
            if x<w: break
            x-=w; expected_route+=1
        assert expected_route==r["route"]
        if p["family"]==2:
            assert r["final_recall"]==[draw(23,i,0)<2**63 for i in range(p["size"])]
            for probe in r["secondary_assessments"]:
                assert probe["recall"]==[draw(25,i,probe["horizon"])<2**63 for i in range(p["size"])]
        outcomes[(r["profile"],r["seed"])][r["policy"]]=r
    summaries={}
    for name,p in profiles.items():
        diffs=[]; full=[]; used=[]
        for (profile,_),pair in outcomes.items():
            if profile!=name: continue
            a,b=pair["fixture-first"],pair["fixture-cycle"]
            diffs.append((b["required_recalled"]-a["required_recalled"])/len(a["required_knowledge"]))
            weighted=lambda r:sum(w for w,x,y in zip(r["weights"],r["goal_recalled"],r["goal_sizes"]) if x==y)/sum(r["weights"])
            full.append(weighted(b)-weighted(a));used.append(sum(b["cost"])-sum(a["cost"]))
        if p["family"]==2: assert all(x==0 for x in diffs+full)
        # Descriptive per-profile interval only; no universal ranking or margin.
        rng=random.Random(19601); boot=sorted(statistics.mean(rng.choices(diffs,k=len(diffs))) for _ in range(4000))
        summaries[name]={"clusters":len(diffs),"unique_recall_delta":statistics.mean(diffs),
                         "descriptive_95_interval":[boot[100],boot[3899]],"weighted_full_delta":statistics.mean(full),
                         "worst_seed_delta":min(diffs),"best_seed_delta":max(diffs),"mean_actual_time_delta":statistics.mean(used)}
    result={"status":"passed","scope":"synthetic engineering only; unadjusted descriptive intervals",
            "manifest_sha256":digest(manifest),"canonical_sha256":digest(directory/"canonical.jsonl"),
            "timing_sha256":digest(directory/"timing.jsonl"),"rows":len(rows),"profiles":summaries,
            "performance":{"max_decision_ns":max(r["max_decision_ns"] for r in timing),
                           "median_p95_decision_ns":statistics.median(r["p95_decision_ns"] for r in timing),
                           "median_full_ns":statistics.median(r["full_ns"] for r in timing),
                           "max_full_ns":max(r["full_ns"] for r in timing)}}
    return result
if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("manifest",type=pathlib.Path);p.add_argument("directory",type=pathlib.Path);a=p.parse_args()
    try:
        result=check(a.manifest,a.directory)
    except Exception as e:
        (a.directory/"summary.json").write_text(json.dumps({"status":"failed","error":repr(e)},indent=2))
        raise
    (a.directory/"summary.json").write_text(json.dumps(result,indent=2)+"\n")
    print(json.dumps(result,indent=2))
