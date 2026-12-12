"""Bounded C1-only development experiment, never Phase 2 scheduler scoring."""
import collections as C
import hashlib, json, math, os, pathlib, random, resource, statistics as S
import subprocess, sys, time, datetime as dt, io, logging, urllib.request
from site_identity import normalized_site
import chess, chess.pgn, zstandard as zstd

root=pathlib.Path.cwd()
binary=root/"target/release/examples/opponent_probe"
source_dir=pathlib.Path(sys.argv[1]).resolve()
os.chdir(source_dir)
sys.path.insert(0,str(source_dir/"research/chess-proxies"))
from pilot import CFG,events,measures
from compare import prepare

CFG.update(max_plies=40,compressed_cap=64*1024*1024)
TRAIN=("2026-08","2026-09")
VAL="2026-10"
TEST="2026-11"
NAMES=["population","rating","speed","rating_speed","family","personal","personal_rating","personal_joint","recent_population","recent_personal","recent_personal_joint"]
GRID=(0.,.25,.5,.75,1.)
SEED=2026121301
SELECTED_PLIES=set(range(10))|{11,15,19,23,29,39}
seen=set()
provenance={}
duplicates=C.Counter()
diagnostics={}
diagnostic_path=root/"evidence"/"eligibility.json"
diagnostic_path.parent.mkdir(exist_ok=True)
logging.getLogger("chess.pgn").setLevel(logging.CRITICAL)

def save_diagnostics():
    diagnostic_path.write_text(json.dumps({"protocol":"agent-i-development-1-site-correction",
        "sources":provenance,"monthly":diagnostics,"duplicate_exclusions":dict(duplicates)},
        indent=2,sort_keys=True)+"\n")

def source(month,count):
    # Same selection and byte cap as C's pinned pilot.source(), with
    # aggregate pre-label audit counters and explicit bounded exhaustion.
    cap=CFG["compressed_cap"]
    url=f"https://database.lichess.org/standard/lichess_db_standard_rated_{month}.pgn.zst"
    counters=C.Counter()
    diagnostics[month]=counters
    games=[]
    try:
        req=urllib.request.Request(url,headers={"Range":f"bytes=0-{cap-1}",
            "User-Agent":"PlyRecall-research/0.1 (github.com/forceply/plyrecall)"})
        with urllib.request.urlopen(req,timeout=60) as response:
            data=response.read(cap)
            provenance[month]={"url":url,"prefix_sha256":hashlib.sha256(data).hexdigest(),
                "prefix_bytes":len(data),"http_status":response.status,
                "content_range":response.headers.get("Content-Range"),"requested_games":count}
        counters["prefix_at_byte_cap"]=int(len(data)==cap)
        with io.TextIOWrapper(zstd.ZstdDecompressor().stream_reader(io.BytesIO(data)),encoding="utf-8") as pgn:
            while len(games)<count:
                g=chess.pgn.read_game(pgn)
                if g is None:
                    counters["prefix_exhausted"]+=1
                    break
                h=g.headers
                counters["parsed"]+=1
                counters["site_"+normalized_site(h.get("Site",""))[1]]+=1
                if not h.get("UTCDate","").startswith(month.replace("-",".")):
                    counters["outside_month"]+=1
                if g.errors:
                    counters["reject_parse"]+=1
                    continue
                if h.get("Termination")!="Normal":
                    counters["reject_termination"]+=1
                    continue
                if not h.get("UTCDate","").startswith(month.replace("-",".")):
                    counters["reject_month"]+=1
                    continue
                try:
                    ratings=(int(h["WhiteElo"]),int(h["BlackElo"]))
                    base,inc=map(int,h["TimeControl"].split("+"))
                    stamp=dt.datetime.strptime(h["UTCDate"]+" "+h["UTCTime"],"%Y.%m.%d %H:%M:%S").replace(tzinfo=dt.timezone.utc).timestamp()
                except (KeyError,ValueError):
                    counters["reject_metadata"]+=1
                    continue
                effective=base+40*inc
                speed="bullet" if effective<180 else "blitz" if effective<480 else "rapid" if effective<1500 else "classical"
                counters["parsed_speed_"+speed]+=1
                if len(list(g.mainline()))<12 or min(ratings)<600 or max(ratings)>3000:
                    counters["reject_length_or_rating"]+=1
                    continue
                games.append((g,ratings,base,inc,stamp))
        counters["base_eligible"]=len(games)
        provenance[month]["games"]=len(games)
        if len(games)!=count:
            raise RuntimeError(f"{month}: bounded prefix expected {count}, got {len(games)}")
        return games,provenance[month]
    finally:
        save_diagnostics()

def eligible(g,month):
    c=diagnostics[month]
    h=g[0].headers
    if any(h.get(color+"Title")=="BOT" or h.get(color,"?") in ("?","") for color in ("White","Black")):
        c["reject_player"]+=1
        return False
    game_id,shape=normalized_site(h.get("Site",""))
    if game_id is None:
        c["reject_site_"+shape]+=1
        return False
    if game_id in seen:
        duplicates["duplicate"]+=1
        c["reject_duplicate"]+=1
        return False
    seen.add(game_id)
    if g[2]<0 or g[3]<0:
        c["reject_negative_time"]+=1
        return False
    effective=g[2]+40*g[3]
    speed="bullet" if effective<180 else "blitz" if effective<480 else "rapid" if effective<1500 else "classical"
    c["eligible_"+speed]+=1
    if g[0].board().chess960 or g[0].board().fen()!=chess.STARTING_FEN:
        c["nonstandard_start"]+=1
    return True
def sample(month,each):
    games,pr=source(month,3000)
    provenance[month]=pr
    groups=C.defaultdict(list)
    for g in games:
        if not eligible(g,month):continue
        effective=g[2]+40*g[3]
        speed="blitz" if 180<=effective<480 else "rapid" if 480<=effective<1500 else None
        if speed:groups[speed].append(g)
    save_diagnostics()
    rng=random.Random(SEED)
    chosen=[]
    for speed in ("blitz","rapid"):
        rng.shuffle(groups[speed])
        assert len(groups[speed])>=each,(month,speed,len(groups[speed]))
        chosen.extend(groups[speed][:each])
    diagnostics[month]['selected']=len(chosen)
    save_diagnostics()
    return chosen

# Only keys and player membership are needed for targeted exact lookup. No
# target labels enter the statistical engine or model selection before validation.
val=sample(VAL,75)
test=sample(TEST,125)
positions={}
players={}
families={}
for games in (val,test):
    for g in games:
        for e in events(g):
            if e["ply"] not in SELECTED_PLIES:continue
            positions.setdefault(e["key"],len(positions))
            players.setdefault(e["player"].casefold(),len(players)+1)
proc=subprocess.Popen([str(binary)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
assert proc.stdin and proc.stdout
proc.stdin.write("I "+" ".join(map(str,players.values()))+"\n")
speed_id={"bullet":1,"blitz":2,"rapid":3,"classical":4}
def features(e):
    family=e["prefix"][:2]
    family_id=families.setdefault(family,len(families)+1) if family else 0
    return [positions[e["key"]],players.get(e["player"].casefold(),0),e["rating"],speed_id[e["speed"]],family_id,int(e["stamp"])//86400]
train_count=0;train_rows=0
t=time.perf_counter()
# Deduplication seen includes all selected-pool records. Distinct monthly game IDs
# should never overlap; collisions are counted and excluded rather than leaked.
for month in TRAIN:
    games,pr=source(month,30000)
    provenance[month]=pr
    for g in sorted(games,key=lambda g:g[-1]):
        if not eligible(g,month):continue
        train_count+=1
        for e in events(g):
            if e["key"] not in positions:continue
            fields=features(e)+[e["legal"].index(e["move"])]
            proc.stdin.write("O "+" ".join(map(str,fields))+"\n")
            train_rows+=1
    del games
    save_diagnostics()
proc.stdin.flush()
build_seconds=time.perf_counter()-t
t=time.perf_counter()
neural,close,model_meta=prepare("maia3")
cold_seconds=time.perf_counter()-t
stat_times=[]; neural_times=[]
digests={}
def rows(games,phase):
    dig=hashlib.sha256()
    for i,g in enumerate(games):
        for e in events(g):
            if e["ply"] not in SELECTED_PLIES:continue
            legal=e["legal"];move=e["move"]
            fields=features(e)+[len(legal)]
            t=time.perf_counter_ns()
            proc.stdin.write("P "+" ".join(map(str,fields))+"\n");proc.stdin.flush()
            response=proc.stdout.readline()
            assert response,"Rust predictor stopped"
            vals=response.split()
            stat_times.append(time.perf_counter_ns()-t)
            n,own=map(int,vals[:2]);numbers=list(map(float,vals[2:]));k=len(legal)
            assert len(numbers)==k*len(NAMES)
            ps={name:numbers[j*k:(j+1)*k] for j,name in enumerate(NAMES)}
            board=g[0].board()
            for m in e["prefix"]:board.push_uci(m)
            assert set(legal)=={m.uci() for m in board.legal_moves}
            t=time.perf_counter_ns()
            ps["neural"]=neural(board,g[1],legal)
            neural_times.append(time.perf_counter_ns()-t)
            for p in ps.values():
                assert len(p)==k and all(math.isfinite(x) and x>0 for x in p) and abs(sum(p)-1)<1e-10
            bucket="own3" if own>=3 else "own1" if own else "common" if n>=100 else "medium" if n>=10 else "rare" if n else "unseen"
            groups=[bucket,"first_ten" if e["ply"]<10 else "later",e["speed"],"prior" if own else "no_prior"]
            dig.update(json.dumps([i,e["ply"],e["key"],move],separators=(",",":")).encode())
            yield i,groups,ps,legal,move,n,own
    digests[phase]=dig.hexdigest()
def mixed(p,q,w):return [(1-w)*a+w*b for a,b in zip(p,q)]
def candidates(ps):
    for name in NAMES:
        for w in GRID:
            yield (name,w),mixed(ps[name],ps["neural"],w)
loss=C.defaultdict(C.Counter)
fixed=C.Counter()
counts=C.Counter()
for _,gs,ps,legal,move,*_ in rows(val,"validation"):
    y=legal.index(move)
    for g in ("all",gs[0]):
        counts[g]+=1
        for candidate,p in candidates(ps):loss[g][candidate]+=-math.log(p[y])
    for name,p in ps.items():fixed[name]+=-math.log(p[y])
def best(g):return min(loss[g],key=lambda key:(loss[g][key],key))
global_choice=best("all")
selection={g:best(g) if counts[g]>=50 else global_choice for g in ("own3","own1","common","medium","rare","unseen")}
strongest_fixed=min(fixed,key=lambda k:(fixed[k],k))
# No selection after reading test scores.
records=[]
for i,gs,ps,legal,move,n,own in rows(test,"test"):
    name,w=selection[gs[0]]
    ps["hybrid"]=mixed(ps[name],ps["neural"],w)
    records.append({"game":i,"groups":gs,"n":n,"own":own,"metrics":{name:measures(p,legal,move) for name,p in ps.items()}})
close()
proc.stdin.close()
assert proc.wait(timeout=30)==0
def summarize(rs,key):
    ms=[r["metrics"][key] for r in rs]
    bins=C.defaultdict(list)
    for m in ms:bins[min(9,int(m["confidence"]*10))].append(m["confidence"]-m["top1"])
    return {"n":len(ms),**{k:S.fmean(m[k] for m in ms) for k in ("top1","top5","nll","brier")},"ece10":sum(abs(sum(v))/len(ms) for v in bins.values())}
def interval(rs,a,b):
    by=C.defaultdict(list)
    for r in rs:by[r["game"]].append(r["metrics"][a]["nll"]-r["metrics"][b]["nll"])
    chunks=[(sum(v),len(v)) for v in by.values()]
    rng=random.Random(SEED)
    ds=[]
    for _ in range(2000):
        sample=rng.choices(chunks,k=len(chunks))
        ds.append(sum(v for v,_ in sample)/sum(n for _,n in sample))
    ds.sort()
    return [ds[50],ds[1949]]
groups=C.defaultdict(list)
for r in records:
    for g in ("all",*r["groups"]):groups[g].append(r)
report={"protocol":"agent-i-development-1-site-correction","training_games":train_count,"training_targeted_observations":train_rows,
    "validation_games":len(val),"test_games":len(test),"source":provenance,"duplicate_exclusions":dict(duplicates),
    "sample_sha256":digests,"model":model_meta,"validation_counts":dict(counts),
    "validation_fixed_mean_nll":{k:v/counts["all"] for k,v in fixed.items()},
    "global_choice":global_choice,"selected_mixtures":selection,"strongest_validation_fixed":strongest_fixed,
    "coverage":{g:{"decisions":len(rs),"games":len({r["game"] for r in rs}),"population_seen":S.fmean(r["n"]>0 for r in rs),"personal_seen":S.fmean(r["own"]>0 for r in rs)} for g,rs in groups.items()},
    "metrics":{g:{name:summarize(rs,name) for name in records[0]["metrics"]} for g,rs in groups.items()},
    "paired_game_cluster_nll95":{g:{k:interval(rs,"hybrid",k) for k in sorted(set([strongest_fixed,"neural","population","personal"]))} for g,rs in groups.items() if len({r["game"] for r in rs})>=20},
    "construction_seconds":build_seconds,"neural_cold_seconds":cold_seconds,
    "stat_ipc_p50_ms":S.median(stat_times)/1e6,"neural_warm_p50_ms":S.median(neural_times)/1e6,
    "neural_warm_p95_ms":sorted(neural_times)[int(.95*len(neural_times))]/1e6,
    "python_peak_rss_kib":resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
    "rust_child_peak_rss_kib":resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss,
    "scope":"bounded new development split, not confirmatory; player overlap across games, neural cutoff/overlap unresolved; no recall or scheduler outcome"}
print(json.dumps(report,indent=2,allow_nan=False))

