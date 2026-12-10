"""Preregistered fresh-month comparison, with held-out Stockfish calibration."""
import collections as C
import hashlib
import json
import math
import pathlib
import random
import resource
import statistics
import sys
import time
from pilot import CFG, OUT, source, events, distribution, measures
from compare import prepare

M=json.loads(pathlib.Path("research/chess-proxies/opening-v2.json").read_text())
CFG["max_plies"]=40
CFG["compressed_cap"]=M["compressed_cap"]
MODEL=sys.argv[1]
assert MODEL in ("frequency","maia2","maia3","stockfish")

def score(rows, name):
    ms=[r["metrics"][name] for r in rows]
    n=len(ms)
    bins=C.defaultdict(list)
    for m in ms: bins[min(9,int(10*m["confidence"]))].append(m)
    return {"n":n,**{k:statistics.mean(m[k] for m in ms) for k in ("top1","top5","nll","brier")},"ece10":sum(abs(sum(m["confidence"]-m["top1"] for m in b))/n for b in bins.values())}

def normalize(p, temp=100):
    assert all(math.isfinite(x) and x>=0 for x in p)
    logs=[math.log(max(x,1e-300))*100/temp for x in p]
    best=max(logs)
    p=[math.exp(max(-690,x-best)) for x in logs]
    s=sum(p)
    return [x/s for x in p]

def interval(rows,name):
    by=C.defaultdict(list)
    for r in rows: by[r["game"]].append(r["metrics"][name]["nll"]-r["metrics"]["population"]["nll"])
    chunks=[(sum(v),len(v)) for v in by.values()]
    rng=random.Random(M["seed"])
    draws=[]
    for _ in range(1000):
        sample=rng.choices(chunks,k=len(chunks))
        draws.append(sum(x[0] for x in sample)/sum(x[1] for x in sample))
    return [sorted(draws)[25],sorted(draws)[974]]

def main():
    t=time.perf_counter()
    pop=C.defaultdict(C.Counter); recent=C.defaultdict(C.Counter)
    strata=C.defaultdict(C.Counter); personal=C.defaultdict(C.Counter)
    paths=C.defaultdict(set); players=set(); prov={}
    for month,n in M["train"].items():
        games,prov[month]=source(month,n)
        for game in games:
            for e in events(game):
                k,m=e["key"],e["move"]
                pop[k][m]+=1
                if month==list(M["train"])[-1]: recent[k][m]+=1
                strata[k,e["rating"],e["speed"]][m]+=1
                personal[e["player"],k][m]+=1
                paths[k].add(e["prefix"])
                players.add(e["player"])
        del games
    def sample(mapping):
        month,n=next(iter(mapping.items()))
        games,prov[month]=source(month,M["pool_games"])
        ids=[i for i,g in enumerate(games) if 180<=g[2]+40*g[3]<480 and not any(g[0].headers.get(c+"Title")=="BOT" for c in ("White","Black"))]
        random.Random(M["seed"]).shuffle(ids)
        assert len(ids)>=n
        return [(i,games[i]) for i in ids[:n]]
    val=sample(M["validation"]); test=sample(M["test"])
    start=time.perf_counter()
    if MODEL!="frequency": predict,close,meta=prepare(MODEL)
    else: predict=None; close=lambda:None; meta={}
    init=time.perf_counter()-start
    def model_vector(g,e):
        board=g[0].board()
        for move in e["prefix"]: board.push_uci(move)
        assert set(e["legal"])=={m.uci() for m in board.legal_moves}
        p=predict(board,g[1],e["legal"])
        assert len(p)==len(e["legal"])
        if MODEL!="stockfish": assert abs(sum(p)-1)<1e-6
        return p
    temp=100; validation={}
    rows=[]; times=[]; digest=hashlib.sha256()
    try:
        if MODEL=="stockfish":
            ns=C.Counter(); counts=0
            for _,g in val:
                for e in events(g):
                    if e["ply"]+1 not in M["plies"]: continue
                    p=model_vector(g,e)
                    for x in M["stockfish_temperatures_cp"]:
                        ns[x]+=measures(normalize(p,x),e["legal"],e["move"])["nll"]
                    counts+=1
            assert counts
            validation={x:v/counts for x,v in ns.items()}
            temp=min(validation,key=validation.get)
        for i,g in test:
            for e in events(g):
                ply=e["ply"]+1
                if ply not in M["plies"]: continue
                k=e["key"]; pk=(e["player"],k); legal=e["legal"]; m=e["move"]
                u=[1/len(legal)]*len(legal)
                count=sum(pop.get(k,{}).values())
                p=distribution(pop.get(k,{}),legal,u,1)
                groups=[f"ply_{ply}", "first_ten" if ply<=10 else "11_20" if ply<=20 else "21_40",
                    "unseen_position" if not count else "rare_position" if count<10 else "common_position",
                    "seen_player" if e["player"] in players else "unseen_player",
                    "personal_history" if pk in personal else "no_personal_history",
                    f"rating_{e['rating']}",f"eco_{e['eco']}"]
                if count and e["prefix"] not in paths[k]: groups.append("new_path_known_position")
                vs={"uniform":u,"population":p,"recent":distribution(recent.get(k,{}),legal,u,1),
                    "rating_speed":distribution(strata.get((k,e["rating"],e["speed"]),{}),legal,p,5),
                    "personal_bayes":distribution(personal.get(pk,{}),legal,p,5)}
                if predict:
                    st=time.perf_counter_ns()
                    vs[MODEL]=normalize(model_vector(g,e),temp)
                    times.append(time.perf_counter_ns()-st)
                digest.update(json.dumps([i,ply,k,m],separators=(",",":")).encode())
                rows.append({"game":i,"ply":ply,"groups":groups,"metrics":{a:measures(v,legal,m) for a,v in vs.items()}})
    finally: close()
    assert rows
    cohorts=C.defaultdict(list)
    for row in rows:
        for group in ["all",*row["groups"]]: cohorts[group].append(row)
    names=list(rows[0]["metrics"])
    report={"model":MODEL,"manifest":M,"meta":meta,"provenance":prov,"sample_sha256":digest.hexdigest(),
            "metrics":{g:{n:score(rs,n) for n in names} for g,rs in cohorts.items()},
            "paired_game_nll_delta95":{g:{n:interval(rs,n) for n in names} for g,rs in cohorts.items() if g in ("all","first_ten","11_20","21_40","common_position","rare_position","unseen_position","new_path_known_position","personal_history","unseen_player")},
            "position_seen_fraction":sum("unseen_position" not in r["groups"] for r in rows)/len(rows),
            "stockfish_validation_nll":validation,"stockfish_temperature_cp":temp if MODEL=="stockfish" else None,
            "initialization_seconds":init,"median_inference_ms":statistics.median(times)/1e6 if times else None,
            "elapsed_seconds":time.perf_counter()-t,"peak_rss_kib":resource.getrusage(resource.RUSAGE_SELF).ru_maxrss}
    (OUT/f"opening-v2-{MODEL}.json").write_text(json.dumps(report,indent=2)+"\n")
    (OUT/f"opening-v2-{MODEL}-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
    print(json.dumps({"digest":report["sample_sha256"],"all":report["metrics"]["all"],"temperature":report["stockfish_temperature_cp"]},indent=2))
if __name__=="__main__": main()
