"""Bounded chronological Lichess pilot. No training on test games."""
import collections as C
import datetime as dt
import hashlib
import io
import json
import math
import pathlib
import random
import resource
import time
import urllib.request
import chess
import chess.pgn
import zstandard as zstd

ROOT = pathlib.Path("research/chess-proxies")
CFG = json.loads((ROOT / "pilot-manifest.json").read_text())
OUT = pathlib.Path("chess-proxy-output")
OUT.mkdir(exist_ok=True)

def source(month, count):
    url = f"https://database.lichess.org/standard/lichess_db_standard_rated_{month}.pgn.zst"
    cap = CFG["compressed_cap"]
    req = urllib.request.Request(url, headers={"Range": f"bytes=0-{cap-1}", "User-Agent": "PlyRecall-research/0.1 (github.com/forceply/plyrecall)"})
    with urllib.request.urlopen(req, timeout=60) as response:
        data = response.read(cap)
    stream = zstd.ZstdDecompressor().stream_reader(io.BytesIO(data))
    pgn = io.TextIOWrapper(stream, encoding="utf-8")
    games = []
    while len(games) < count:
        g = chess.pgn.read_game(pgn)
        if g is None:
            break
        h = g.headers
        if g.errors or h.get("Termination") != "Normal" or not h.get("UTCDate","").startswith(month.replace("-", ".")):
            continue
        try:
            ratings = (int(h["WhiteElo"]), int(h["BlackElo"]))
            base, inc = map(int, h["TimeControl"].split("+"))
            stamp = dt.datetime.strptime(h["UTCDate"]+" "+h["UTCTime"], "%Y.%m.%d %H:%M:%S").replace(tzinfo=dt.timezone.utc).timestamp()
        except (KeyError, ValueError):
            continue
        nodes = list(g.mainline())
        if len(nodes) < 12 or min(ratings) < 600 or max(ratings) > 3000:
            continue
        games.append((g, ratings, base, inc, stamp))
    if len(games) != count:
        raise RuntimeError(f"{month}: expected {count}, got {len(games)}")
    return games, {"url":url,"prefix_sha256":hashlib.sha256(data).hexdigest(),"prefix_bytes":len(data),"games":len(games)}

def events(game):
    g, ratings, base, inc, stamp = game
    board = g.board()
    if board.chess960 or board.fen() != chess.STARTING_FEN:
        return
    speed = "bullet" if base+40*inc < 180 else "blitz" if base+40*inc < 480 else "rapid" if base+40*inc < 1500 else "classical"
    prior_clock = [float(base), float(base)]
    prefix = []
    for ply, node in enumerate(g.mainline()):
        if ply >= CFG["max_plies"]:
            break
        side = int(not board.turn)
        clock = node.clock()
        latency = None if clock is None or prior_clock[side] is None else prior_clock[side]+inc-clock
        prior_clock[side] = clock
        if latency is not None and not 0 <= latency <= base+inc*100:
            latency = None
        key = " ".join(board.fen(en_passant="legal").split()[:4])
        move = node.move.uci()
        legal = tuple(sorted(m.uci() for m in board.legal_moves))
        assert move in legal
        player = g.headers["White" if side == 0 else "Black"].lower()
        yield {"key":key,"move":move,"legal":legal,"ply":ply,"rating":ratings[side]//200*200,"speed":speed,"player":player,"stamp":stamp,"latency":latency,"prefix":tuple(prefix),"eco":g.headers.get("ECO","?")[:1]}
        prefix.append(move)
        board.push(node.move)

def distribution(counts, legal, prior, strength):
    total = sum(counts.get(m,0) for m in legal)
    return [(counts.get(m,0)+strength*p)/(total+strength) for m,p in zip(legal,prior)]

def measures(p, legal, move):
    assert abs(sum(p)-1)<1e-9 and min(p)>0
    i = legal.index(move); v = p[i]
    above = sum(x>v+1e-12 for x in p); tied = sum(abs(x-v)<=1e-12 for x in p)
    confidence=max(p)
    return {"top1":max(0,min(1,(1-above)/tied)),"top5":max(0,min(1,(5-above)/tied)),"nll":-math.log(v),"brier":sum((x-(j==i))**2 for j,x in enumerate(p)),"confidence":confidence}

def run():
    t=time.perf_counter()
    sets={}; provenance={}
    for month,count in CFG["months"].items():
        sets[month],provenance[month]=source(month,count)
    init_start=time.perf_counter()
    pop=C.defaultdict(C.Counter); recent=C.defaultdict(C.Counter); strata=C.defaultdict(C.Counter); personal=C.defaultdict(C.Counter)
    history={}; prefixes=C.defaultdict(set)
    months=list(CFG["months"])
    for month in months[:-1]:
        for game in sorted(sets[month],key=lambda g:g[-1]):
            for e in events(game):
                k=e["key"]; m=e["move"]; pk=(e["player"],k)
                pop[k][m]+=1; strata[k,e["rating"],e["speed"]][m]+=1; personal[pk][m]+=1
                if month==months[-2]: recent[k][m]+=1
                if pk not in history or e["stamp"]>history[pk]["stamp"]: history[pk]=e
                prefixes[k].add(e["prefix"])
    init_seconds=time.perf_counter()-init_start
    metrics=C.defaultdict(lambda:C.defaultdict(list)); pairs=C.defaultdict(dict)
    familiarity=C.defaultdict(list)
    cost=C.Counter()
    with (OUT/"observations.jsonl").open("w") as raw:
        for gi,game in enumerate(sets[months[-1]]):
            for e in events(game):
                k=e["key"]; legal=e["legal"]; m=e["move"]; pk=(e["player"],k)
                u=[1/len(legal)]*len(legal)
                n=sum(pop[k].values()); p=distribution(pop[k],legal,u,1)
                models={"uniform":lambda:u,"population":lambda:distribution(pop[k],legal,u,1),
                    "recent":lambda:distribution(recent[k],legal,u,1),
                    "rating_speed":lambda:distribution(strata[k,e["rating"],e["speed"]],legal,p,5),
                    "personal_uniform":lambda:distribution(personal[pk],legal,u,1),
                    "personal_bayes":lambda:distribution(personal[pk],legal,p,5)}
                groups=["all", "ply_1_10" if e["ply"]<10 else "ply_11_20" if e["ply"]<20 else "ply_21_30",
                        "unseen_position" if n==0 else "rare_position" if n<10 else "common_position",
                        f"rating_{e['rating']}",e["speed"],f"eco_{e['eco']}",
                        "prior_player_position" if pk in history else "no_prior_player_position"]
                if prefixes[k] and e["prefix"] not in prefixes[k]: groups.append("new_path_known_position")
                record={"game":gi,"ply":e["ply"]+1,"groups":groups,"metrics":{}}
                for name,fn in models.items():
                    start=time.perf_counter_ns(); probs=fn(); cost[name]+=time.perf_counter_ns()-start
                    row=measures(probs,legal,m); record["metrics"][name]=row
                    for group in groups: metrics[group][name].append(row)
                    pairs[(gi,name)].setdefault("nll",[]).append(row["nll"])
                if pk in history:
                    prev=history[pk]; gap=(e["stamp"]-prev["stamp"])/86400
                    assert gap>0
                    bucket="under_45d" if gap<45 else "45d_plus"
                    familiarity[bucket].append({"same_move":int(m==prev["move"]),"latency":e["latency"],"prior_latency":prev["latency"],"gap_days":gap,"count":sum(personal[pk].values()),"new_path":e["prefix"]!=prev["prefix"]})
                raw.write(json.dumps(record,separators=(",",":"))+"\n")
    def summarize(rows):
        n=len(rows); bins=C.defaultdict(list)
        for x in rows: bins[min(9,int(x["confidence"]*10))].append(x)
        ece=sum(abs(sum(r["confidence"]-r["top1"] for r in b)/len(b))*len(b)/n for b in bins.values())
        return {"n":n,**{k:sum(r[k] for r in rows)/n for k in ["top1","top5","nll","brier"]},"ece10":ece,"coverage":1}
    summary={group:{name:summarize(rows) for name,rows in ms.items()} for group,ms in metrics.items()}
    rng=random.Random(CFG["seed"]); ids=list(range(len(sets[months[-1]])))
    intervals={}
    for name in models:
        diffs=[(sum(pairs[i,name]["nll"])-sum(pairs[i,"population"]["nll"]),len(pairs[i,name]["nll"])) for i in ids]
        draws=[]
        for _ in range(500):
            sample=rng.choices(diffs,k=len(diffs)); draws.append(sum(x[0] for x in sample)/sum(x[1] for x in sample))
        draws.sort(); intervals[name]=[draws[12],draws[487]]
    fam={}
    for bucket,rows in familiarity.items():
        clocks=[r for r in rows if r["latency"] is not None]
        fam[bucket]={"n":len(rows),"same_move":sum(r["same_move"] for r in rows)/len(rows),"clock_n":len(clocks),"mean_latency_s":sum(r["latency"] for r in clocks)/len(clocks) if clocks else None,"new_path_n":sum(r["new_path"] for r in rows)}
    (OUT/"familiarity.jsonl").write_text("".join(json.dumps({"gap_bucket":k,**r})+"\n" for k,rows in familiarity.items() for r in rows))
    report={"provenance":provenance,"metrics":summary,"paired_game_bootstrap_nll_delta_vs_population_95":intervals,"familiarity":fam,"init_seconds":init_seconds,"elapsed_seconds":time.perf_counter()-t,"peak_rss_kib":resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,"distribution_ns_total":dict(cost)}
    (OUT/"results.json").write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps({k:report[k] for k in ["provenance","familiarity","elapsed_seconds","peak_rss_kib"]},indent=2))
    print(json.dumps(summary["all"],indent=2))

if __name__=="__main__":
    run()
