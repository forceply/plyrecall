"""Recompute scaled C baseline scores from retained count arrays and pinned test PGN.
No raw rows or identities exported. Does not regenerate the historical counts."""
import hashlib, io, json, math, pathlib, random, statistics, subprocess, sys, urllib.request
from collections import defaultdict
import chess, chess.pgn, zstandard
C="e76878430ecb22a25520b4700995acca31ef1f95"
def read(p):
    return subprocess.check_output(["git","show",C+":research/chess-proxies/"+p])
def main(directory):
    root=pathlib.Path(directory)
    summary=json.loads((root/"r-c1-scaled/r-c1-scaled.json").read_text())
    parts=[json.loads(p.read_text()) for p in sorted(root.glob("r-c1-count-*/*.json"))]
    assert len(parts)==4 and sum(p["accepted_blitz_games"] for p in parts)==275492
    manifest=json.loads(read("opening-v2.json"))
    source=json.loads(read("evidence/opening-v2-maia3.json"))["provenance"]["2025-12"]
    req=urllib.request.Request(source["url"],headers={"Range":"bytes=0-"+str(source["prefix_bytes"]-1),"User-Agent":"PlyRecall independent research audit"})
    with urllib.request.urlopen(req,timeout=60) as f: b=f.read(source["prefix_bytes"])
    assert hashlib.sha256(b).hexdigest()==source["prefix_sha256"]
    stream=io.TextIOWrapper(zstandard.ZstdDecompressor().stream_reader(io.BytesIO(b)),encoding="utf-8")
    games=[]
    while len(games)<manifest["pool_games"]:
        g=chess.pgn.read_game(stream)
        assert g is not None
        h=g.headers
        if g.errors or h.get("Termination")!="Normal" or not h.get("UTCDate","").startswith("2025.12"):continue
        try:
            ra=[int(h[x+"Elo"]) for x in ("White","Black")]
            base,inc=map(int,h["TimeControl"].split("+"))
            import datetime
            datetime.datetime.strptime(h["UTCDate"]+" "+h["UTCTime"],"%Y.%m.%d %H:%M:%S")
        except (KeyError,ValueError):continue
        if len(list(g.mainline_moves()))<12 or min(ra)<600 or max(ra)>3000:continue
        games.append((g,base,inc))
    ids=[i for i,(g,b,c) in enumerate(games) if 180<=b+40*c<480 and not any(g.headers.get(x+"Title")=="BOT" for x in ("White","Black"))]
    random.Random(manifest["seed"]).shuffle(ids)
    events=[]; digest=hashlib.sha256()
    for i in ids[:200]:
        g=games[i][0]; board=g.board()
        if board.chess960 or board.fen()!=chess.STARTING_FEN:continue
        for ply,m in enumerate(g.mainline_moves(),1):
            if ply>40:break
            if ply in manifest["plies"]:
                key=" ".join(board.fen(en_passant="legal").split()[:4])
                legal=sorted(x.uci() for x in board.legal_moves)
                events.append((i,ply,legal,legal.index(m.uci())))
                digest.update(json.dumps([i,ply,key,m.uci()],separators=(",",":")).encode())
            board.push(m)
    assert len(events)==3322 and digest.hexdigest()==summary["sample_sha256"]
    assert all(p["sample_sha256"]==digest.hexdigest() and len(p["counts"])==3322 for p in parts)
    def dist(counts,prior,alpha):
        z=sum(counts)+alpha
        return [(c+alpha*p)/z for c,p in zip(counts,prior)]
    def score(probs,y):
        assert abs(sum(probs)-1)<1e-9 and min(probs)>0
        v=probs[y]; a=sum(x>v+1e-12 for x in probs); t=sum(abs(x-v)<=1e-12 for x in probs)
        return dict(nll=-math.log(v),brier=sum((x-int(j==y))**2 for j,x in enumerate(probs)),top1=max(0,min(1,(1-a)/t)),top5=max(0,min(1,(5-a)/t)),confidence=max(probs))
    groups=defaultdict(list)
    for i,(game,ply,legal,y) in enumerate(events):
        c=[p["counts"][i] for p in parts]; k=len(legal)
        assert all(len(v)==4 and all(len(a)==k for a in v) for v in c)
        a,b,s,o=[[sum(v[j][l] for v in c) for l in range(k)] for j in range(4)]
        assert all(0<=y<=x and 0<=z<=x and 0<=w<=min(y,z) for x,y,z,w in zip(a,b,s,o))
        u=[1/k]*k
        pop=dist(a,u,1); leave=dist([x-y for x,y in zip(a,b)],u,1)
        ctx=dist([x-y for x,y in zip(s,o)],leave,5)
        scores={n:score(p,y) for n,p in {"scaled_population":pop,"leave_person_out":leave,"scaled_context":ctx,"scaled_personal":dist(b,leave,5),"scaled_personal_context":dist(b,ctx,5)}.items()}
        n=sum(a); own=sum(b)
        for g in ["all","first_ten" if ply<=10 else "later","unseen" if n==0 else "rare" if n<10 else "medium" if n<100 else "common","own_prior" if own else "own_unseen"]+(["own_multiple"] if own>=3 else []):
            groups[g].append(scores)
    checked=0; maxerr=0
    for g,rows in groups.items():
        for m in rows[0]:
            ms=[r[m] for r in rows]
            bins=defaultdict(list)
            for x in ms:bins[min(9,int(x["confidence"]*10))].append(x["confidence"]-x["top1"])
            metrics={k:statistics.fmean(x[k] for x in ms) for k in ["nll","brier","top1","top5"]}
            metrics["ece10"]=sum(abs(sum(v))/len(ms) for v in bins.values())
            for k,v in metrics.items():
                d=abs(v-summary["metrics"][g][m][k]);maxerr=max(d,maxerr)
                assert d<1e-10,(g,m,k,d)
                checked+=1
    print(json.dumps({"sample_sha256":digest.hexdigest(),"rows":len(events),"historical_games":275492,"groups":len(groups),"score_cells":checked,"max_absolute_difference":maxerr,"scope":"independent reconstruction of test cohort and rescore of retained historical count arrays, not independent regeneration of historical counts"},indent=2))
if __name__=="__main__":main(sys.argv[1])

