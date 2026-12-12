"""Targeted historical counting and aggregation on an exposed fixed cohort."""
import collections as C
import hashlib
import io
import json
import math
import pathlib
import random
import statistics as S
import sys
import time
import chess
import chess.pgn
import matched_960 as stream
from pilot import CFG,OUT,source,events,distribution,measures
ROOT=pathlib.Path("research/chess-proxies")
E=ROOT/"evidence"
M=json.loads((ROOT/"opening-v2.json").read_text())
CFG.update(max_plies=40,compressed_cap=M["compressed_cap"])
MONTHS=("2025-08","2025-09","2025-10","2025-11")
def cohort():
    prior=json.loads((E/"opening-v2-maia3.json").read_text())
    month,n=next(iter(M["test"].items()))
    games,prov=source(month,M["pool_games"]); assert prov==prior["provenance"][month]
    ids=[i for i,g in enumerate(games) if 180<=g[2]+40*g[3]<480 and not any(g[0].headers.get(c+"Title")=="BOT" for c in ("White","Black"))]
    random.Random(M["seed"]).shuffle(ids); assert len(ids)>=n
    rows=[]; dig=hashlib.sha256()
    for i in ids[:n]:
        for e in events(games[i]):
            ply=e["ply"]+1
            if ply not in M["plies"]: continue
            rows.append({**e,"game":i,"ply":ply})
            dig.update(json.dumps([i,ply,e["key"],e["move"]],separators=(",",":")).encode())
    assert dig.hexdigest()==prior["sample_sha256"]
    return rows,dig.hexdigest()
def count(month):
    t=time.perf_counter(); rows,digest=cohort()
    keys={e["key"] for e in rows}; players={e["player"] for e in rows}
    pops=C.defaultdict(C.Counter); own=C.defaultdict(C.Counter); strata=C.defaultdict(C.Counter); ownstr=C.defaultdict(C.Counter)
    stream.MONTH=month; prov={}; accepted=0
    for _,raw in stream.blocks("standard",64*1024*1024,200000,prov):
        h=stream.header(raw)
        if h is None: continue
        names,ratings,base,inc,day=h
        # header() validates date, normal termination, ratings, speed and bots.
        g=chess.pgn.read_game(io.StringIO(raw))
        if g is None or g.errors: continue
        b=g.board()
        if b.chess960 or b.fen()!=chess.STARTING_FEN: continue
        moves=list(g.mainline_moves())
        if len(moves)<12: continue
        accepted+=1
        for m in moves[:40]:
            k=" ".join(b.fen(en_passant="legal").split()[:4])
            if k in keys:
                side=int(not b.turn); name=names[side]; rating=ratings[side]//200*200; u=m.uci()
                pops[k][u]+=1; strata[k,rating][u]+=1
                if name in players:
                    own[name,k][u]+=1; ownstr[name,k,rating][u]+=1
            b.push(m)
    result=[]
    for e in rows:
        k=e["key"]; p=e["player"]; rating=e["rating"]; legal=e["legal"]
        vectors=[pops.get(k,{}),own.get((p,k),{}),strata.get((k,rating),{}),ownstr.get((p,k,rating),{})]
        result.append([[c.get(m,0) for m in legal] for c in vectors])
    report={"month":month,"provenance":prov,"accepted_blitz_games":accepted,"sample_sha256":digest,"counts":result,"elapsed_s":time.perf_counter()-t}
    (OUT/f"r-c1-{month}.json").write_text(json.dumps(report,separators=(",",":"))+"\n")
    print(month,accepted,prov)
def summary(rs,name):
    ms=[r["metrics"][name] for r in rs]; bins=C.defaultdict(list)
    for m in ms: bins[min(9,int(10*m["confidence"]))].append(m)
    return {"n":len(ms),**{k:S.mean(m[k] for m in ms) for k in ("top1","top5","nll","brier")},
            "ece10":sum(abs(sum(m["confidence"]-m["top1"] for m in b))/len(ms) for b in bins.values())}
def interval(rs,a,b):
    by=C.defaultdict(list)
    for r in rs: by[r["game"]].append(r["metrics"][a]["nll"]-r["metrics"][b]["nll"])
    chunks=[(sum(v),len(v)) for v in by.values()]
    rng=random.Random(20261220); draws=[]
    for _ in range(2000):
        sample=rng.choices(chunks,k=len(chunks)); draws.append(sum(x for x,y in sample)/sum(y for x,y in sample))
    draws.sort(); return [draws[50],draws[1949]]
def aggregate(directory):
    es,digest=cohort(); parts=[]
    for month in MONTHS:
        p=pathlib.Path(directory)/f"r-c1-{month}.json"
        a=json.loads(p.read_text()); assert a["month"]==month and a["sample_sha256"]==digest and len(a["counts"])==len(es)
        parts.append(a)
    old=[json.loads(l) for l in (E/"maia1-matched-rows.jsonl").open()]
    assert len(old)==len(es)
    rows=[]
    for i,e in enumerate(es):
        legal=e["legal"]; u=[1/len(legal)]*len(legal)
        arrays=[]
        for j in range(4):
            assert all(len(a["counts"][i][j])==len(legal) for a in parts)
            arrays.append([sum(a["counts"][i][j][l] for a in parts) for l in range(len(legal))])
        p,o,st,os=arrays
        assert all(0<=y<=x and 0<=z<=x and 0<=w<=min(y,z) for x,y,z,w in zip(p,o,st,os))
        n=sum(p); own_n=sum(o)
        d=lambda counts,prior,strength:distribution(dict(zip(legal,counts)),legal,prior,strength)
        full=d(p,u,1); leave=d([x-y for x,y in zip(p,o)],u,1)
        contextual=d([x-y for x,y in zip(st,os)],leave,5)
        vs={"scaled_population":full,"leave_person_out":leave,"scaled_context":contextual,
            "scaled_personal":d(o,leave,5),"scaled_personal_context":d(o,contextual,5)}
        assert (old[i]["game"],old[i]["ply"])==(e["game"],e["ply"])
        ms={**old[i]["metrics"],**{a:measures(v,legal,e["move"]) for a,v in vs.items()}}
        groups=["first_ten" if e["ply"]<=10 else "later","unseen" if n==0 else "rare" if n<10 else "medium" if n<100 else "common",
                "own_prior" if own_n else "own_unseen"]
        if own_n>=3: groups.append("own_multiple")
        rows.append({"game":e["game"],"ply":e["ply"],"groups":groups,"n":n,"own_n":own_n,"metrics":ms})
    cohorts=C.defaultdict(list)
    for r in rows:
        for g in ("all",*r["groups"]): cohorts[g].append(r)
    contrasts=(("maia1","scaled_population"),("maia2","scaled_population"),("maia3","scaled_population"),
               ("scaled_population","population"),("scaled_personal","leave_person_out"),
               ("scaled_context","leave_person_out"),("scaled_personal_context","scaled_context"))
    report={"sample_sha256":digest,"months":[{k:v for k,v in a.items() if k!="counts"} for a in parts],
        "accepted_blitz_games":sum(a["accepted_blitz_games"] for a in parts),
        "coverage":{g:{"n":len(rs),"games":len({r["game"] for r in rs}),"seen":S.mean(r["n"]>0 for r in rs),
             "own_seen":S.mean(r["own_n"]>0 for r in rs),"median_n":S.median(r["n"] for r in rs)} for g,rs in cohorts.items()},
        "metrics":{g:{n:summary(rs,n) for n in rows[0]["metrics"]} for g,rs in cohorts.items()},
        "paired_nll_delta95":{g:{a+"_minus_"+b:interval(rs,a,b) for a,b in contrasts} for g,rs in cohorts.items()},
        "adequacy":{"first_ten_coverage_ge_90pct":S.mean(r["n"]>0 for r in cohorts["first_ten"])>=.9,
           "own_prior_ge_50_games":len({r["game"] for r in cohorts["own_prior"]})>=50}}
    (OUT/"r-c1-scaled.json").write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps({k:report[k] for k in ("accepted_blitz_games","coverage","adequacy","paired_nll_delta95")},indent=2))
if __name__=="__main__":
    if sys.argv[1]=="count": count(sys.argv[2])
    else: aggregate(sys.argv[2])
