"""Bounded same-player paired variant pilot; preserve insufficient-support results."""
import collections as C
import datetime as dt
import hashlib
import io
import json
import math
import random
import re
import resource
import statistics as S
import time
import urllib.request
import chess
import chess.engine
import chess.pgn
import zstandard as zstd
from pilot import OUT, measures
from compare import prepare

MONTH="2026-08"
SEED=20261215
MAX_PAIRS=100
MIN_PAIRS=30
HEADER=re.compile(r'^\[(\w+) "(.*)"\]$',re.M)

def blocks(variant,cap,max_records,prov):
    url=f"https://database.lichess.org/{variant}/lichess_db_{variant}_rated_{MONTH}.pgn.zst"
    req=urllib.request.Request(url,headers={"Range":f"bytes=0-{cap-1}","User-Agent":"PlyRecall-research/0.1 (github.com/forceply/plyrecall)"})
    with urllib.request.urlopen(req,timeout=90) as r: data=r.read(cap)
    prov.update(url=url,prefix_bytes=len(data),prefix_sha256=hashlib.sha256(data).hexdigest())
    stream=io.TextIOWrapper(zstd.ZstdDecompressor().stream_reader(io.BytesIO(data)),encoding="utf-8")
    lines=[]; index=0
    # Only yield complete PGN blocks with a following Event header; drop trailing prefix.
    try:
        for line in stream:
            if line.startswith('[Event "') and lines:
                if index>=max_records: break
                yield index,"".join(lines)
                index+=1; lines=[]
            lines.append(line)
    except (zstd.ZstdError,UnicodeDecodeError):
        # An incomplete final compressed frame/UTF8 sequence is expected for a bounded prefix.
        pass
    prov["records_scanned"]=index
    stream.close()
def header(raw):
    h=dict(HEADER.findall(raw))
    try:
        if h["Termination"]!="Normal" or not h["UTCDate"].startswith(MONTH.replace("-",".")): return
        if any(h.get(c+"Title")=="BOT" for c in ("White","Black")): return
        base,inc=map(int,h["TimeControl"].split("+"))
        if not 180<=base+40*inc<480: return
        ratings=(int(h["WhiteElo"]),int(h["BlackElo"]))
        if min(ratings)<600 or max(ratings)>3000: return
        day=dt.date.fromisoformat(h["UTCDate"].replace(".","-")).toordinal()
        names=(h["White"].lower(),h["Black"].lower())
        if names[0]==names[1] or "?" in names: return
        return names,ratings,base,inc,day
    except (KeyError,ValueError): return
def parse(raw,variant):
    g=chess.pgn.read_game(io.StringIO(raw))
    if g is None or g.errors or len(list(g.mainline_moves()))<20: return
    b=g.board()
    if b.chess960!=(variant=="chess960") or (variant=="standard" and b.fen()!=chess.STARTING_FEN): return
    return g
def snapshot(game):
    b=game.board(); out=[]
    for m in list(game.mainline_moves())[:20]:
        out.append((b.copy(stack=True),m)); b.push(m)
    return out
def uniform(legal): return [1/len(legal)]*len(legal)
def summarize(rows,variant,model):
    ms=[r[variant][model] for r in rows]
    bins=C.defaultdict(list)
    for m in ms: bins[min(9,int(m["confidence"]*10))].append(m)
    return {"n":len(ms),**{k:S.mean(m[k] for m in ms) for k in ("top1","top5","nll","brier")},
            "ece10":sum(abs(sum(m["confidence"]-m["top1"] for m in b))/len(ms) for b in bins.values())}
def primary(rows,model):
    by=C.defaultdict(list)
    for r in rows: by[r["pair"]].append(r["chess960"][model]["nll"]-r["standard"][model]["nll"])
    vals=[S.mean(v) for v in by.values()]
    rng=random.Random(SEED)
    draws=sorted(S.mean(rng.choices(vals,k=len(vals))) for _ in range(2000))
    delta=S.mean(vals)
    return {"players":len(vals),"nll_delta":delta,"delta95":[draws[50],draws[1949]],
            "perplexity_ratio":math.exp(delta),"ratio95":[math.exp(draws[50]),math.exp(draws[1949])]}
def main():
    start=time.perf_counter(); prov={"chess960":{},"standard":{}}; attr=C.Counter()
    idx=C.defaultdict(list)
    for i,raw in blocks("chess960",16*1024*1024,50000,prov["chess960"]):
        h=header(raw)
        if h is None: continue
        g=parse(raw,"chess960")
        if g is None: continue
        attr["eligible_960"]+=1
        names,ratings,base,inc,day=h
        for side,name in enumerate(names): idx[name,side,base,inc].append((i,day,ratings,g))
    # Store at most five closest edges per player; bounded matching candidate pool.
    # Ranking is based solely on time proximity/source order, never outcomes.
    edges=C.defaultdict(list)
    for i,raw in blocks("standard",64*1024*1024,250000,prov["standard"]):
        h=header(raw)
        if h is None: continue
        names,ratings,base,inc,day=h
        matches=[]
        for side,name in enumerate(names):
            for j,d,rr,g in idx.get((name,side,base,inc),()):
                if abs(day-d)<=14: matches.append((abs(day-d),i,j,name,side,ratings,rr,g))
        if not matches: continue
        sg=parse(raw,"standard")
        if sg is None: continue
        attr["eligible_matched_standard"]+=1
        for edge in matches:
            name=edge[3]; es=edges[name]
            es.append((*edge,sg)); es.sort(key=lambda x:x[:3]); del es[5:]
    attr["candidate_players"]=len(edges)
    all_edges=sorted((e for es in edges.values() for e in es),key=lambda x:(x[0],x[1],x[2],x[4],x[3]))
    pairs=[]; used_s=set(); used_v=set(); used_p=set()
    for gap,i,j,name,side,sr,vr,vg,sg in all_edges:
        if i in used_s or j in used_v or name in used_p: continue
        used_s.add(i); used_v.add(j); used_p.add(name)
        pairs.append((gap,i,j,side,sr,vr,vg,sg))
        if len(pairs)>=MAX_PAIRS: break
    report={"protocol":"matched-960-protocol.md","provenance":prov,"attrition":dict(attr),"pairs":len(pairs),
            "matching":"greedy over up to five closest candidate edges per player","minimum_pairs":MIN_PAIRS}
    if len(pairs)<MIN_PAIRS:
        report["status"]="insufficient_support"
        (OUT/"matched-960.json").write_text(json.dumps(report,indent=2)+"\n")
        print(json.dumps(report,indent=2)); return
    t=time.perf_counter(); predict,close,meta=prepare("maia3"); init=time.perf_counter()-t
    engine=chess.engine.SimpleEngine.popen_uci("/usr/games/stockfish")
    engine.configure({"Threads":1,"Hash":16})
    engine_id=dict(engine.id)
    rows=[]; timing=C.defaultdict(list); digest=hashlib.sha256()
    def score(b,m,ratings):
        legal=tuple(sorted(x.uci() for x in b.legal_moves))
        assert m.uci() in legal
        res={}
        for name,rr in (("fixed_1500",(1500,1500)),("actual_rating",ratings)):
            t=time.perf_counter_ns(); q=predict(b,rr,legal); timing[name].append(time.perf_counter_ns()-t)
            assert len(q)==len(legal) and abs(sum(q)-1)<1e-6 and all(math.isfinite(x) and x>=0 for x in q)
            q=[max(x,1e-300) for x in q]; total=sum(q)
            res[name]=measures([x/total for x in q],legal,m.uci())
        t=time.perf_counter_ns()
        scores=engine.analyse(b,chess.engine.Limit(depth=3),multipv=len(legal))
        cp={x["pv"][0].uci():x["score"].pov(b.turn).score(mate_score=10000) for x in scores}
        assert set(cp)==set(legal)
        best=max(cp.values()); q=[math.exp(max(-690,(cp[x]-best)/100)) for x in legal]; total=sum(q)
        timing["stockfish"].append(time.perf_counter_ns()-t)
        res["stockfish"]=measures([x/total for x in q],legal,m.uci())
        res["uniform"]=measures(uniform(legal),legal,m.uci())
        return res,len(legal)
    try:
        for p,(gap,i,j,side,sr,vr,vg,sg) in enumerate(pairs):
            a,b=snapshot(sg),snapshot(vg)
            for ply in range(side,20,2):
                sb,sm=a[ply]; vb,vm=b[ply]
                attr["selected_positions"]+=1
                if any(x.is_castling(m) for x in (sb,vb) for m in x.legal_moves):
                    attr["excluded_castling"]+=1; continue
                try:
                    ss,sl=score(sb,sm,sr); vs,vl=score(vb,vm,vr)
                except KeyError:
                    attr["unsupported_vocab"]+=1; continue
                digest.update(json.dumps([p,ply,sb.fen(),sm.uci(),vb.fen(),vm.uci()],separators=(",",":")).encode())
                rows.append({"pair":p,"ply":ply+1,"color":side,"gap_days":gap,"mover_rating_delta":vr[side]-sr[side],
                             "opponent_rating_delta":vr[1-side]-sr[1-side],"standard_legal":sl,"chess960_legal":vl,
                             "standard":ss,"chess960":vs})
    finally:
        close(); engine.quit()
    report.update(status="scored" if len({r["pair"] for r in rows})>=MIN_PAIRS else "insufficient_scored_support",
                  attrition=dict(attr),meta=meta,engine=engine_id,model_init_s=init,sample_sha256=digest.hexdigest(),
                  scored=len(rows),median_gap_days=S.median(p[0] for p in pairs),
                  median_inference_ms={k:S.median(v)/1e6 for k,v in timing.items()},
                  peak_rss_kib=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,elapsed_s=time.perf_counter()-start)
    cohorts={"all":rows,"first_ten":[r for r in rows if r["ply"]<=10],"11_20":[r for r in rows if r["ply"]>10]}
    models=("fixed_1500","actual_rating","stockfish","uniform")
    report["metrics"]={g:{v:{m:summarize(rs,v,m) for m in models} for v in ("standard","chess960")} for g,rs in cohorts.items() if rs}
    report["paired"]={g:{m:primary(rs,m) for m in models} for g,rs in cohorts.items() if rs}
    (OUT/"matched-960.json").write_text(json.dumps(report,indent=2)+"\n")
    (OUT/"matched-960-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
    print(json.dumps(report,indent=2))
if __name__=="__main__": main()
