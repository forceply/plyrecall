"""Validation-only count-conditioned mixture; no tuning on test."""
import collections as C
import hashlib
import json
import math
import random
import resource
import statistics
import time
from pilot import CFG, OUT, source, events, distribution, measures
from compare import prepare

SEED=20261214
GRID=(0.,.25,.5,.75,1.)
CFG.update(max_plies=40,compressed_cap=32*1024*1024)

def bucket(n):
    return "zero" if n==0 else "rare" if n<10 else "medium" if n<100 else "common"
def mix(p,q,w):
    return [w*a+(1-w)*b for a,b in zip(p,q)]
def select(month,n):
    games,prov=source(month,3000)
    ids=[i for i,g in enumerate(games) if 180<=g[2]+40*g[3]<480 and not any(g[0].headers.get(c+"Title")=="BOT" for c in ("White","Black"))]
    random.Random(SEED).shuffle(ids)
    assert len(ids)>=n
    return [(i,games[i]) for i in ids[:n]],prov
def summarize(rs,n):
    ms=[r["metrics"][n] for r in rs]
    bins=C.defaultdict(list)
    for m in ms: bins[min(9,int(m["confidence"]*10))].append(m)
    return {"n":len(ms),**{k:statistics.mean(m[k] for m in ms) for k in ("top1","top5","nll","brier")},
            "ece10":sum(abs(sum(m["confidence"]-m["top1"] for m in b))/len(ms) for b in bins.values())}
def interval(rs,other):
    by=C.defaultdict(list)
    for r in rs: by[r["game"]].append(r["metrics"]["hybrid"]["nll"]-r["metrics"][other]["nll"])
    chunks=[(sum(v),len(v)) for v in by.values()]
    rng=random.Random(SEED); draws=[]
    for _ in range(2000):
        sample=rng.choices(chunks,k=len(chunks))
        draws.append(sum(x[0] for x in sample)/sum(x[1] for x in sample))
    draws.sort()
    return [draws[50],draws[1949]]
def main():
    start=time.perf_counter(); pop=C.defaultdict(C.Counter); paths=C.defaultdict(set); prov={}
    for month in ("2026-04","2026-05"):
        games,prov[month]=source(month,15000)
        for g in games:
            if any(g[0].headers.get(c+"Title")=="BOT" for c in ("White","Black")): continue
            for e in events(g):
                pop[e["key"]][e["move"]]+=1
                paths[e["key"]].add(e["prefix"])
        del games
    corpus_s=time.perf_counter()-start
    val,prov["2026-06"]=select("2026-06",100)
    test,prov["2026-07"]=select("2026-07",200)
    t=time.perf_counter(); predict,close,meta=prepare("maia3"); init=time.perf_counter()-t
    digest={}; timings=C.defaultdict(list)
    def vectors(cohort,label):
        h=hashlib.sha256()
        for i,g in cohort:
            board=g[0].board()
            for e in events(g):
                legal=e["legal"]; k=e["key"]; m=e["move"]
                assert set(legal)=={x.uci() for x in board.legal_moves}
                assert board.fen(en_passant="legal").split()[:4]==k.split()
                count=sum(pop.get(k,{}).values())
                u=[1/len(legal)]*len(legal)
                t=time.perf_counter_ns()
                p=distribution(pop.get(k,{}),legal,u,1)
                timings["population_"+label].append(time.perf_counter_ns()-t)
                t=time.perf_counter_ns()
                q=predict(board,g[1],legal)
                timings["maia3_"+label].append(time.perf_counter_ns()-t)
                assert len(q)==len(legal) and abs(sum(q)-1)<1e-6 and all(math.isfinite(x) and x>=0 for x in q)
                q=[max(x,1e-300) for x in q]; total=sum(q); q=[x/total for x in q]
                h.update(json.dumps([i,e["ply"],k,m],separators=(",",":")).encode())
                groups=[bucket(count),"first_ten" if e["ply"]<10 else "11_20" if e["ply"]<20 else "21_40",f"rating_{e['rating']}"]
                if count and e["prefix"] not in paths[k]: groups.append("new_path_known_position")
                yield i,e,groups,p,q,u
                board.push_uci(m)
        digest[label]=h.hexdigest()
    losses=C.defaultdict(C.Counter); counts=C.Counter()
    for _,e,groups,p,q,_ in vectors(val,"validation"):
        for g in ("all",groups[0]):
            counts[g]+=1
            for w in GRID: losses[g][w]+=measures(mix(p,q,w),e["legal"],e["move"])["nll"]
    best=lambda g:min(GRID,key=lambda w:(losses[g][w],w))
    weights={g:best(g) if counts[g]>=50 else best("all") for g in ("zero","rare","medium","common")}
    rows=[]; cohorts=C.defaultdict(list)
    for i,e,groups,p,q,u in vectors(test,"test"):
        t=time.perf_counter_ns(); h=mix(p,q,weights[groups[0]])
        timings["mixture_test"].append(time.perf_counter_ns()-t)
        row={"game":i,"ply":e["ply"]+1,"groups":groups,"metrics":{n:measures(v,e["legal"],e["move"]) for n,v in (("hybrid",h),("maia3",q),("population",p),("uniform",u))}}
        rows.append(row)
        for g in ("all",*groups): cohorts[g].append(row)
    close()
    report={"seed":SEED,"provenance":prov,"sample_sha256":digest,"meta":meta,"validation_counts":dict(counts),
            "validation_nll":{g:{str(w):v/counts[g] for w,v in loss.items()} for g,loss in losses.items()},
            "weights_population":weights,"global_weight":best("all"),"corpus_build_s":corpus_s,"model_init_s":init,
            "median_inference_ms":{k:statistics.median(v)/1e6 for k,v in timings.items()},"elapsed_s":time.perf_counter()-start,
            "peak_combined_rss_kib":resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
            "metrics":{g:{n:summarize(rs,n) for n in rows[0]["metrics"]} for g,rs in cohorts.items()},
            "paired_nll_delta95":{g:{n:interval(rs,n) for n in ("maia3","population")} for g,rs in cohorts.items() if not g.startswith("rating_")}}
    (OUT/"hybrid.json").write_text(json.dumps(report,indent=2)+"\n")
    (OUT/"hybrid-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
    print(json.dumps({k:report[k] for k in ("weights_population","validation_counts","paired_nll_delta95","elapsed_s")},indent=2))
if __name__=="__main__": main()
