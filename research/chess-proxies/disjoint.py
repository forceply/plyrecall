"""Matched evaluation with explicit training exclusions; not a recall experiment."""
import collections as C
import hashlib
import json
import math
import random
import resource
import statistics as S
import time
from pilot import CFG, OUT, source, events, distribution, measures
from compare import prepare

SEED=20261216
CFG.update(max_plies=40,compressed_cap=32*1024*1024)
ARMS=("full","player_disjoint","family_disjoint","both_disjoint")
def eligible(g):
    return not any(g[0].headers.get(c+"Title")=="BOT" for c in ("White","Black"))
def players(g):
    return {g[0].headers[c].lower() for c in ("White","Black")}
def family(g):
    b=g[0].board()
    for i,m in enumerate(g[0].mainline_moves()):
        b.push(m)
        if i==3: return " ".join(b.fen(en_passant="legal").split()[:4])
    raise ValueError("missing family signature")
def held(f): return hashlib.sha256(f.encode()).digest()[0]<64
def speed(g):
    duration=g[2]+40*g[3]
    return "blitz" if 180<=duration<480 else "rapid" if 480<=duration<1500 else "other"
def summary(rs,name):
    ms=[r["metrics"][name] for r in rs]; bins=C.defaultdict(list)
    for m in ms: bins[min(9,int(m["confidence"]*10))].append(m)
    return {"n":len(ms),**{k:S.mean(m[k] for m in ms) for k in ("top1","top5","nll","brier")},
            "ece10":sum(abs(sum(m["confidence"]-m["top1"] for m in b))/len(ms) for b in bins.values())}
def interval(rs,name):
    by=C.defaultdict(list)
    for r in rs: by[r["game"]].append(r["metrics"][name]["nll"]-r["metrics"]["full"]["nll"])
    chunks=[(sum(v),len(v)) for v in by.values()]
    rng=random.Random(SEED); draws=[]
    for _ in range(2000):
        sample=rng.choices(chunks,k=len(chunks)); draws.append(sum(a for a,b in sample)/sum(b for a,b in sample))
    draws.sort(); return [draws[50],draws[1949]]
def main():
    start=time.perf_counter()
    test,pt=source("2026-09",6000)
    selected=[]
    for sp in ("blitz","rapid"):
        ids=[i for i,g in enumerate(test) if eligible(g) and speed(g)==sp and held(family(g))]
        random.Random(SEED).shuffle(ids)
        assert len(ids)>=50,(sp,len(ids))
        selected.extend(ids[:100])
    test_players=set().union(*(players(test[i]) for i in selected))
    test_families={family(test[i]) for i in selected}
    train,pr=source("2026-08",20000)
    tables={a:C.defaultdict(C.Counter) for a in ARMS}; strata=C.defaultdict(C.Counter)
    counts=C.Counter()
    for g in train:
        if not eligible(g): continue
        pl=not bool(players(g)&test_players); fam=not held(family(g))
        use=["full"]+["player_disjoint"]*pl+["family_disjoint"]*fam+["both_disjoint"]*(pl and fam)
        for a in use: counts[a]+=1
        if pl: assert not players(g)&test_players
        if fam: assert family(g) not in test_families
        for e in events(g):
            k=e["key"]; m=e["move"]
            for a in use: tables[a][k][m]+=1
            if pl and fam: strata[k,e["rating"],e["speed"]][m]+=1
    del train
    build=time.perf_counter()-start
    st=time.perf_counter(); predict,close,meta=prepare("maia3"); init=time.perf_counter()-st
    rows=[]; digest=hashlib.sha256(); times=C.defaultdict(list)
    try:
        for i in selected:
            g=test[i]; b=g[0].board()
            for e in events(g):
                if e["ply"]<4:
                    b.push_uci(e["move"]); continue
                k=e["key"]; legal=e["legal"]; m=e["move"]; u=[1/len(legal)]*len(legal)
                assert set(legal)=={x.uci() for x in b.legal_moves}
                assert " ".join(b.fen(en_passant="legal").split()[:4])==k
                vectors={"uniform":u}; seen={}
                for a in ARMS:
                    st=time.perf_counter_ns()
                    cs=tables[a].get(k,{})
                    vectors[a]=distribution(cs,legal,u,1)
                    times[a].append(time.perf_counter_ns()-st)
                    seen[a]=sum(cs.values())
                vectors["both_conditioned"]=distribution(strata.get((k,e["rating"],e["speed"]),{}),legal,vectors["both_disjoint"],5)
                st=time.perf_counter_ns(); q=predict(b,g[1],legal); times["maia3"].append(time.perf_counter_ns()-st)
                assert len(q)==len(legal) and abs(sum(q)-1)<1e-6 and all(math.isfinite(x) and x>=0 for x in q)
                q=[max(x,1e-300) for x in q]; total=sum(q); vectors["maia3"]=[x/total for x in q]
                groups=["5_10" if e["ply"]<10 else "11_20" if e["ply"]<20 else "21_40",speed(g),f"rating_{e['rating']}"]
                for a,n in seen.items(): groups.append(a+"_"+("unseen" if n==0 else "rare" if n<10 else "common"))
                rows.append({"game":i,"ply":e["ply"]+1,"groups":groups,"counts":seen,"metrics":{a:measures(v,legal,m) for a,v in vectors.items()}})
                digest.update(json.dumps([i,e["ply"],k,m],separators=(",",":")).encode())
                b.push_uci(m)
    finally: close()
    cohorts=C.defaultdict(list)
    for r in rows:
        for g in ("all",*r["groups"]): cohorts[g].append(r)
    names=tuple(rows[0]["metrics"])
    report={"seed":SEED,"provenance":{"training":pr,"test":pt},"test_games":len(selected),
            "test_players":len(test_players),"test_families":len(test_families),"train_games":dict(counts),
            "sample_sha256":digest.hexdigest(),"meta":meta,"build_s":build,"init_s":init,
            "median_inference_ms":{k:S.median(v)/1e6 for k,v in times.items()},
            "peak_rss_kib":resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,"elapsed_s":time.perf_counter()-start,
            "coverage":{g:{a:S.mean(r["counts"][a]>0 for r in rs) for a in ARMS} for g,rs in cohorts.items()},
            "metrics":{g:{n:summary(rs,n) for n in names} for g,rs in cohorts.items()},
            "paired_nll_delta95":{g:{n:interval(rs,n) for n in names if n!="full"} for g,rs in cohorts.items() if g in ("all","5_10","11_20","21_40","blitz","rapid")}}
    (OUT/"disjoint.json").write_text(json.dumps(report,indent=2)+"\n")
    (OUT/"disjoint-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
    print(json.dumps({k:report[k] for k in ("test_games","train_games","sample_sha256","paired_nll_delta95")},indent=2))
if __name__=="__main__": main()
