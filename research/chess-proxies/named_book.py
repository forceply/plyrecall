"""Independent dated named-line graph, not a comprehensive theory oracle."""
import collections as C
import csv
import hashlib
import io
import json
import math
import random
import resource
import statistics as S
import time
import urllib.request
import chess
import chess.pgn
from pilot import CFG, OUT, source, events, distribution, measures
from compare import prepare

SEED=20261217
REV="51b886249b9e418498d25b6e39b926c3de99c29a"
SHA=dict(zip("abcde",(
"41722fa3d44f294357326fe2ca1b956d9e56490b30efcfa68db61114c9df7e10",
"28d5c2dfc3329d70e85be2a149d001a59e47c2176c9d2c6594eb3be88128a3fc",
"b2e64f32e42e6418b327d03a55af65f3a18e762f7cbc0efffc7e9d1ed3aa7343",
"58cad40b886bd499717eabcce281d4bfcf00eeadbdc00552f42042cf4aac50d2",
"f1f8494f488f660e284f23527d5acfbeccdbbc3acc76e74f05d125f39d2f8a74")))
CFG.update(max_plies=40,compressed_cap=32*1024*1024)
def key(b): return " ".join(b.fen(en_passant="legal").split()[:4])
def book():
    edges=C.defaultdict(set); paths=C.defaultdict(set); ends=set(); depths=[]; prov={}
    for f,h in SHA.items():
        url=f"https://raw.githubusercontent.com/lichess-org/chess-openings/{REV}/{f}.tsv"
        with urllib.request.urlopen(url,timeout=30) as r: raw=r.read(4*1024*1024)
        assert hashlib.sha256(raw).hexdigest()==h
        prov[f]={"url":url,"sha256":h,"bytes":len(raw)}
        for line in csv.DictReader(io.StringIO(raw.decode("utf-8")),delimiter="\t"):
            g=chess.pgn.read_game(io.StringIO(line["pgn"])); assert g and not g.errors
            b=g.board(); p=[]
            for m in g.mainline_moves():
                u=m.uci(); edges[key(b)].add(u); paths[tuple(p)].add(u); p.append(u); b.push(m)
            assert p
            ends.add(key(b)); depths.append(len(p))
    return edges,paths,ends,{"revision":REV,"files":prov,"lines":len(depths),"positions_with_edges":len(edges),"named_endpoints":len(ends),"max_depth":max(depths),"depth_histogram":dict(C.Counter(depths))}
def eligible(g): return not any(g[0].headers.get(c+"Title")=="BOT" for c in ("White","Black"))
def speed(g):
    n=g[2]+40*g[3]
    return "blitz" if 180<=n<480 else "rapid" if 480<=n<1500 else "other"
def summary(rs,name):
    ms=[r["metrics"][name] for r in rs]; bins=C.defaultdict(list)
    for m in ms: bins[min(9,int(m["confidence"]*10))].append(m)
    return {"n":len(ms),**{k:S.mean(m[k] for m in ms) for k in ("top1","top5","nll","brier")},
            "ece10":sum(abs(sum(m["confidence"]-m["top1"] for m in b))/len(ms) for b in bins.values())}
def interval(rs,name):
    by=C.defaultdict(list)
    for r in rs: by[r["game"]].append(r["metrics"][name]["nll"]-r["metrics"]["population"]["nll"])
    chunks=[(sum(v),len(v)) for v in by.values()]
    rng=random.Random(SEED); draws=[]
    for _ in range(2000):
        sample=rng.choices(chunks,k=len(chunks)); draws.append(sum(a for a,b in sample)/sum(b for a,b in sample))
    draws.sort(); return [draws[50],draws[1949]]
def main():
    start=time.perf_counter(); edges,paths,ends,ref=book()
    train,pr=source("2026-09",15000); pop=C.defaultdict(C.Counter)
    for g in train:
        if eligible(g):
            for e in events(g): pop[e["key"]][e["move"]]+=1
    del train
    test,pt=source("2026-10",4000); selected=[]
    for sp in ("blitz","rapid"):
        ids=[i for i,g in enumerate(test) if eligible(g) and speed(g)==sp]
        random.Random(SEED).shuffle(ids); assert len(ids)>=50
        selected.extend(ids[:100])
    st=time.perf_counter(); predict,close,meta=prepare("maia3"); init=time.perf_counter()-st
    rows=[]; digest=hashlib.sha256(); departures=[]; reentries=0
    try:
        for i in selected:
            g=test[i]; b=g[0].board(); departure=False; prev_covered=True
            for e in events(g):
                k=e["key"]; p=e["prefix"]; legal=e["legal"]; m=e["move"]; u=[1/len(legal)]*len(legal)
                assert key(b)==k and set(legal)=={x.uci() for x in b.legal_moves}
                es=edges.get(k,set()); ps=paths.get(p,set())
                assert es.issubset(legal) and ps.issubset(es)
                if es and not prev_covered: reentries+=1
                prev_covered=bool(es)
                if es and m not in es and not departure: departures.append(e["ply"]+1); departure=True
                n=sum(pop.get(k,{}).values())
                groups=[f"ply_{e['ply']+1}","first_ten" if e["ply"]<10 else "11_20" if e["ply"]<20 else "21_40",
                        speed(g),"reference_covered" if es else "reference_no_edge",
                        "population_common" if n>=100 else "population_rare" if n else "population_zero"]
                if k in ends: groups.append("named_endpoint")
                if k in ends and not es: groups.append("endpoint_no_continuation")
                if es: groups.extend(["exact_path" if ps else "transposed_only","played_edge_present" if m in es else "played_edge_absent"])
                q=predict(b,g[1],legal)
                assert len(q)==len(legal) and abs(sum(q)-1)<1e-6 and all(math.isfinite(x) and x>=0 for x in q)
                q=[max(x,1e-300) for x in q]; total=sum(q)
                vs={"maia3":[x/total for x in q],"population":distribution(pop.get(k,{}),legal,u,1),
                    "named_book":distribution(dict.fromkeys(es,1),legal,u,1),"uniform":u}
                rows.append({"game":i,"ply":e["ply"]+1,"groups":groups,"metrics":{a:measures(v,legal,m) for a,v in vs.items()}})
                digest.update(json.dumps([i,e["ply"],k,m],separators=(",",":")).encode())
                b.push_uci(m)
    finally: close()
    cohorts=C.defaultdict(list)
    for r in rows:
        for g in ("all",*r["groups"]): cohorts[g].append(r)
    names=tuple(rows[0]["metrics"])
    report={"reference":ref,"seed":SEED,"provenance":{"training":pr,"test":pt},"test_games":len(selected),
            "sample_sha256":digest.hexdigest(),"meta":meta,"init_s":init,"peak_rss_kib":resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
            "elapsed_s":time.perf_counter()-start,"first_departure_ply_histogram":dict(C.Counter(departures)),"reentries_after_uncovered":reentries,
            "reference_coverage_by_ply":{g:S.mean("reference_covered" in r["groups"] for r in rs) for g,rs in cohorts.items() if g.startswith("ply_")},
            "metrics":{g:{n:summary(rs,n) for n in names} for g,rs in cohorts.items()},
            "paired_nll_delta95":{g:{n:interval(rs,n) for n in ("maia3","named_book")} for g,rs in cohorts.items() if not g.startswith("ply_")}}
    (OUT/"named-book.json").write_text(json.dumps(report,indent=2)+"\n")
    (OUT/"named-book-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
    print(json.dumps({k:report[k] for k in ("reference","sample_sha256","reference_coverage_by_ply","paired_nll_delta95")},indent=2))
if __name__=="__main__": main()
