"""Original Maia-1 policy through official LCZero bindings, matched opening-v2 rows."""
import collections as C
import hashlib
import json
import math
import os
import pathlib
import random
import resource
import statistics as S
import time
import urllib.request
from lczero import backends
from pilot import CFG,OUT,source,events,measures

ROOT=pathlib.Path("research/chess-proxies")
E=ROOT/"evidence"
REV="749204cf5979ce7f8b0412e804a4ee7c83c49ff8"
LC="33195d50e90e78d1cf8e4e6587d9bf39d1a1a5d0"
BLOBS=dict(zip(range(1100,2000,100),(
"10838269d236a981a3139d8377c28ce67fa19e99","64706a23a3e105d1a0e02e63e6ee9bee40bfdfe8",
"97181c6cc59de5a2d0c2d6a0fe1eb440cf76d7f2","4c2c9cccd28b362d40b35697dcd4062f12ed97c3",
"651551e2603c3efba9c6ded3b87da302c40722fb","a5fcec728608025a35d5c06c1db3559fc2b39562",
"ab4208a76eaf4ddca63df71664a2c38cd46c350e","431bb24159a55bf32fe46e724353d3556b8b3862",
"52d22a8213ac82ffd4f9258c41f8dff8a4a00282")))
M=json.loads((ROOT/"opening-v2.json").read_text())
CFG.update(max_plies=40,compressed_cap=M["compressed_cap"])
def read_rows(name): return [json.loads(l) for l in (E/f"opening-v2-{name}-rows.jsonl").open()]
def metrics(rs,name):
    ms=[r["metrics"][name] for r in rs]; bins=C.defaultdict(list)
    for m in ms: bins[min(9,int(m["confidence"]*10))].append(m)
    return {"n":len(ms),**{k:S.mean(m[k] for m in ms) for k in ("top1","top5","nll","brier")},
            "ece10":sum(abs(sum(m["confidence"]-m["top1"] for m in b))/len(ms) for b in bins.values())}
def interval(rs,name):
    by=C.defaultdict(list)
    for r in rs: by[r["game"]].append(r["metrics"]["maia1"]["nll"]-r["metrics"][name]["nll"])
    chunks=[(sum(v),len(v)) for v in by.values()]
    rng=random.Random(20261219); draws=[]
    for _ in range(2000):
        sample=rng.choices(chunks,k=len(chunks)); draws.append(sum(a for a,b in sample)/sum(b for a,b in sample))
    draws.sort(); return [draws[50],draws[1949]]
def main():
    start=time.perf_counter()
    controls={n:read_rows(n) for n in ("frequency","maia2","maia3","stockfish")}
    prior=json.loads((E/"opening-v2-maia3.json").read_text())
    month,n=next(iter(M["test"].items()))
    games,prov=source(month,M["pool_games"]); assert prov==prior["provenance"][month]
    ids=[i for i,g in enumerate(games) if 180<=g[2]+40*g[3]<480 and not any(g[0].headers.get(c+"Title")=="BOT" for c in ("White","Black"))]
    random.Random(M["seed"]).shuffle(ids); assert len(ids)>=n
    import tempfile
    networks={}; checks={}; times=[]; rows=[]; dig=hashlib.sha256(); acquire=0; init=0
    with tempfile.TemporaryDirectory() as d:
        for rating,blob in BLOBS.items():
            url=f"https://raw.githubusercontent.com/CSSLab/maia-chess/{REV}/maia_weights/maia-{rating}.pb.gz"
            t=time.perf_counter()
            with urllib.request.urlopen(url,timeout=30) as r: data=r.read(2*1024*1024)
            assert hashlib.sha1(f"blob {len(data)}\0".encode()+data).hexdigest()==blob
            p=pathlib.Path(d)/f"maia-{rating}.pb.gz"; p.write_bytes(data)
            checks[str(rating)]={"blob":blob,"sha256":hashlib.sha256(data).hexdigest(),"bytes":len(data),"url":url}
            acquire+=time.perf_counter()-t
            t=time.perf_counter()
            w=backends.Weights(str(p)); networks[rating]=(w,backends.Backend(w,"blas"))
            init+=time.perf_counter()-t
        for i in ids[:n]:
            g=games[i]; b=g[0].board()
            for e in events(g):
                ply=e["ply"]+1
                if ply not in M["plies"]:
                    b.push_uci(e["move"]); continue
                legal=e["legal"]; m=e["move"]; rating=g[1][0 if b.turn else 1]
                band=min(1900,max(1100,rating//100*100)); be=networks[band][1]
                t=time.perf_counter_ns()
                state=backends.GameState(b)
                moves=state.moves(); ix=state.policy_indices()
                assert len(moves)==len(set(moves))==len(ix)==len(set(ix))==len(legal)
                assert set(moves)==set(legal),(b.fen(),moves,legal)
                out=be.evaluate([state.as_input(be)])[0]
                logits=out.p_raw(ix)
                assert len(logits)==len(legal) and all(math.isfinite(x) for x in logits)
                best=max(logits); q=[math.exp(max(-690,x-best)) for x in logits]; total=sum(q)
                p=dict(zip(moves,(x/total for x in q))); v=[p[x] for x in legal]
                times.append(time.perf_counter_ns()-t)
                j=len(rows); base=controls["frequency"][j]
                assert (base["game"],base["ply"])==(i,ply)
                ms={"maia1":measures(v,legal,m),"population":base["metrics"]["population"]}
                for name in ("maia2","maia3","stockfish"):
                    r=controls[name][j]; assert (r["game"],r["ply"],r["groups"])==(i,ply,base["groups"])
                    ms[name]=r["metrics"][name]
                rows.append({"game":i,"ply":ply,"groups":[*base["groups"],"rating_in_band" if 1100<=rating<2000 else "rating_clipped"],"metrics":ms})
                dig.update(json.dumps([i,ply,e["key"],m],separators=(",",":")).encode())
                b.push_uci(m)
    assert all(len(rs)==len(rows) for rs in controls.values())
    assert dig.hexdigest()==prior["sample_sha256"]
    cohorts=C.defaultdict(list)
    for r in rows:
        for g in ("all",*r["groups"]): cohorts[g].append(r)
    report={"model":"maia1","weights_revision":REV,"lc0_revision":LC,"weights":checks,"sample_sha256":dig.hexdigest(),
            "test_provenance":prov,"acquire_s":acquire,"init_s":init,"median_inference_ms":S.median(times)/1e6,
            "elapsed_s":time.perf_counter()-start,"peak_rss_kib":resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
            "metrics":{g:{n:metrics(rs,n) for n in rows[0]["metrics"]} for g,rs in cohorts.items()},
            "paired_nll_delta95":{g:{n:interval(rs,n) for n in ("maia3","maia2","population")} for g,rs in cohorts.items() if g in ("all","first_ten","11_20","21_40","common_position","rare_position","unseen_position","rating_in_band","rating_clipped")}}
    (OUT/"maia1-matched.json").write_text(json.dumps(report,indent=2)+"\n")
    (OUT/"maia1-matched-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
    print(json.dumps({k:report[k] for k in ("sample_sha256","median_inference_ms","paired_nll_delta95")},indent=2))
if __name__=="__main__": main()
